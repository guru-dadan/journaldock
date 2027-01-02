use std::net::{Ipv4Addr, TcpListener};

use crate::{Context, Result, known};

pub fn is_free(port: u16) -> bool {
    TcpListener::bind((Ipv4Addr::LOCALHOST, port)).is_ok() && !system::is_used(port)
}

/// The first free port at or after `preferred`.
pub fn find_free(preferred: u16) -> Result<u16> {
    match (preferred..=preferred.saturating_add(200)).find(|port| is_free(*port)) {
        Some(port) => Ok(port),
        None => known(
            "There is no free port near {}. Choose another one in the settings.",
            [preferred.to_string()],
        ),
    }
}

/// A free port that changes every time.
pub(crate) fn any() -> Result<u16> {
    TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
        .and_then(|listener| listener.local_addr())
        .map(|address| address.port())
        .context("No port is free on this computer.")
}

pub fn ensure_free(port: u16) -> Result<()> {
    if is_free(port) {
        return Ok(());
    }

    let free = find_free(port)?.to_string();
    match system::owner(port) {
        Some(owner) => known(
            "Port {} is in use by {}. Close that program, or choose port {}, which is free.",
            [port.to_string(), owner, free],
        ),
        None => known(
            "Port {} is in use by another program. Close that program, or choose port {}, which is free.",
            [port.to_string(), free],
        ),
    }
}

#[cfg(windows)]
mod system {
    use std::ffi::c_void;
    use std::mem::{offset_of, size_of};
    use std::ptr::null_mut;

    use windows_sys::Win32::Foundation::{CloseHandle, NO_ERROR};
    use windows_sys::Win32::NetworkManagement::IpHelper::{
        GetExtendedTcpTable, MIB_TCP6ROW_OWNER_PID, MIB_TCP6TABLE_OWNER_PID, MIB_TCPROW_OWNER_PID,
        MIB_TCPTABLE_OWNER_PID, TCP_TABLE_OWNER_PID_LISTENER,
    };
    use windows_sys::Win32::Networking::WinSock::{AF_INET, AF_INET6};
    use windows_sys::Win32::System::Threading::{
        OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
    };

    /// Windows lets two programs share a port when one listens on every address, so binding isn't enough.
    pub fn is_used(port: u16) -> bool {
        process(port).is_some()
    }

    /// The file name of the program that listens on this port.
    pub fn owner(port: u16) -> Option<String> {
        let mut path = [0u16; 1024];
        let mut length = path.len() as u32;

        // SAFETY: the buffer and its length are valid for the call, and the handle is closed once.
        let found = unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, process(port)?);
            if handle.is_null() {
                return None;
            }
            let found = QueryFullProcessImageNameW(handle, 0, path.as_mut_ptr(), &mut length);
            CloseHandle(handle);
            found != 0
        };

        let path = String::from_utf16_lossy(&path[..length as usize]);
        found.then(|| path.rsplit('\\').next().unwrap_or(&path).to_string())
    }

    fn process(port: u16) -> Option<u32> {
        let v4 = table(AF_INET.into());
        let v6 = table(AF_INET6.into());

        rows::<MIB_TCPROW_OWNER_PID>(&v4, offset_of!(MIB_TCPTABLE_OWNER_PID, table))
            .iter()
            .map(|row| (row.dwLocalPort, row.dwOwningPid))
            .chain(
                rows::<MIB_TCP6ROW_OWNER_PID>(&v6, offset_of!(MIB_TCP6TABLE_OWNER_PID, table))
                    .iter()
                    .map(|row| (row.dwLocalPort, row.dwOwningPid)),
            )
            .find(|(local, _)| u16::from_be(*local as u16) == port)
            .map(|(_, process)| process)
    }

    fn table(family: u32) -> Vec<u32> {
        let mut size = 0;

        // The table can grow between asking for its size and reading it...
        for _ in 0..5 {
            let mut buffer = vec![0u32; (size as usize).div_ceil(size_of::<u32>())];
            let target = if buffer.is_empty() {
                null_mut()
            } else {
                buffer.as_mut_ptr().cast::<c_void>()
            };
            // SAFETY: the buffer holds at least `size` bytes.
            let result = unsafe { GetExtendedTcpTable(target, &mut size, 0, family, TCP_TABLE_OWNER_PID_LISTENER, 0) };
            if result == NO_ERROR && !buffer.is_empty() {
                return buffer;
            }
        }

        Vec::new()
    }

    /// Rows are plain integers that follow a count at the start of the table.
    fn rows<T>(table: &[u32], start: usize) -> &[T] {
        let Some(count) = table.first() else { return &[] };
        let room = (size_of_val(table) - start) / size_of::<T>();

        // SAFETY: the rows only hold integers aligned like u32, and the length stays inside the table.
        unsafe { std::slice::from_raw_parts(table.as_ptr().byte_add(start).cast(), (*count as usize).min(room)) }
    }
}

#[cfg(unix)]
mod system {
    use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr, TcpStream};
    use std::process::Command;
    use std::time::Duration;

    /// macOS lets two programs share a port when one listens on every address, so binding isn't enough.
    pub fn is_used(port: u16) -> bool {
        [
            SocketAddr::from((Ipv4Addr::LOCALHOST, port)),
            SocketAddr::from((Ipv6Addr::LOCALHOST, port)),
        ]
        .iter()
        .any(|address| TcpStream::connect_timeout(address, Duration::from_millis(300)).is_ok())
    }

    /// The name of the program that listens on this port, when it belongs to the same user.
    pub fn owner(port: u16) -> Option<String> {
        let (program, arguments, before, after) = if cfg!(target_os = "macos") {
            let filter = format!("-iTCP:{port}");
            let arguments = vec!["-nP".into(), filter, "-sTCP:LISTEN".into(), "-Fc".into()];
            ("/usr/sbin/lsof", arguments, "\nc", "\n")
        } else {
            ("ss", vec!["-ltnpH".into(), format!("sport = :{port}")], "((\"", "\"")
        };
        let output = Command::new(program).args(arguments).output().ok()?;
        let text = String::from_utf8_lossy(&output.stdout).into_owned();

        Some(text.split_once(before)?.1.split(after).next()?.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_used_port_is_reported_and_skipped() {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let used = listener.local_addr().unwrap().port();

        assert!(!is_free(used));
        assert_ne!(find_free(used).unwrap(), used);
        let message = ensure_free(used).unwrap_err().to_string();
        assert!(message.contains(&used.to_string()), "{message}");
        #[cfg(windows)]
        assert!(message.contains("journaldock_launcher"), "{message}");
    }

    #[test]
    fn a_port_used_on_every_address_is_not_free() {
        let listener = TcpListener::bind((Ipv4Addr::UNSPECIFIED, 0)).unwrap();

        assert!(!is_free(listener.local_addr().unwrap().port()));
    }
}

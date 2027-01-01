use std::net::{Ipv4Addr, TcpListener};

use crate::{Result, fail};

pub fn is_free(port: u16) -> bool {
    TcpListener::bind((Ipv4Addr::LOCALHOST, port)).is_ok()
}

/// The first free port at or after `preferred`.
pub fn find_free(preferred: u16) -> Result<u16> {
    match (preferred..=preferred.saturating_add(200)).find(|port| is_free(*port)) {
        Some(port) => Ok(port),
        None => fail(format!("Tidak ada port kosong di sekitar {preferred}.")),
    }
}

pub fn ensure_free(port: u16, purpose: &str) -> Result<()> {
    if is_free(port) {
        return Ok(());
    }

    let advice = match find_free(port) {
        Ok(free) => format!(" Port {free} kosong dan dapat dipakai."),
        Err(_) => String::new(),
    };

    fail(format!(
        "Port {port} untuk {purpose} sedang dipakai program lain.{advice}"
    ))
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
        assert!(
            ensure_free(used, "database")
                .unwrap_err()
                .to_string()
                .contains(&used.to_string())
        );
    }
}

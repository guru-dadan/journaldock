use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::Path;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::{Context, Result, config, known};

/// How another JournalDock program of the same user reaches a running one.
#[derive(Serialize, Deserialize)]
struct Control {
    port: u16,
    token: String,
}

/// Answer requests from programs that can read `file`. `handle` returns whether it knows the request.
pub fn listen(file: &Path, handle: impl Fn(&str) -> bool + Send + 'static) -> Result<()> {
    let context = "The programs of JournalDock cannot reach each other. A virus scanner or firewall may block them.";
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).context(context)?;
    let control = Control {
        port: listener.local_addr().context(context)?.port(),
        token: config::token()?,
    };
    let text = serde_json::to_string(&control)
        .map_err(std::io::Error::from)
        .context(context)?;
    config::write_new(file, &text)?;

    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let _ = answer(stream, &control.token, &handle);
        }
    });

    Ok(())
}

fn answer(mut stream: TcpStream, token: &str, handle: &impl Fn(&str) -> bool) -> std::io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(2)))?;
    let mut line = String::new();
    BufReader::new(std::io::Read::take(&stream, 200)).read_line(&mut line)?;

    match line.trim_end().split_once(' ') {
        Some((given, request)) if given == token && handle(request) => stream.write_all(b"ok\n"),
        _ => Ok(()),
    }
}

pub fn ask(file: &Path, request: &str) -> Result<()> {
    let control = fs::read_to_string(file)
        .ok()
        .and_then(|text| serde_json::from_str::<Control>(&text).ok());
    let connected = control.and_then(|control| {
        let address = (Ipv4Addr::LOCALHOST, control.port).into();
        let stream = TcpStream::connect_timeout(&address, Duration::from_secs(2)).ok()?;
        Some((control, stream))
    });
    let Some((control, mut stream)) = connected else {
        return known("JournalDock is not running.", []);
    };
    let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));

    let mut reply = String::new();
    let answered = writeln!(stream, "{} {request}", control.token)
        .and_then(|()| BufReader::new(stream).read_line(&mut reply))
        .is_ok();

    if answered && reply == "ok\n" {
        Ok(())
    } else {
        known("JournalDock did not respond. Wait a moment, then try again.", [])
    }
}

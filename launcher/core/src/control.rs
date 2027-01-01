use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::Path;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::{Context, Error, Result, config, fail};

/// How another JournalDock program of the same user reaches a running one.
#[derive(Serialize, Deserialize)]
struct Control {
    port: u16,
    token: String,
}

/// Answer requests from programs that can read `file`. `handle` returns whether it knows the request.
pub fn listen(file: &Path, handle: impl Fn(&str) -> bool + Send + 'static) -> Result<()> {
    let context = "The control channel cannot be opened";
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).context(context)?;
    let control = Control {
        port: listener.local_addr().context(context)?.port(),
        token: config::token()?,
    };
    let text = serde_json::to_string(&control).map_err(|error| Error::Message(error.to_string()))?;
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
    let text = fs::read_to_string(file).context("JournalDock is not running")?;
    let control: Control = serde_json::from_str(&text).map_err(|error| Error::Message(error.to_string()))?;
    let mut stream = TcpStream::connect_timeout(&(Ipv4Addr::LOCALHOST, control.port).into(), Duration::from_secs(2))
        .context("JournalDock is not running")?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));

    writeln!(stream, "{} {request}", control.token).context("JournalDock did not respond")?;
    let mut reply = String::new();
    BufReader::new(stream)
        .read_line(&mut reply)
        .context("JournalDock did not respond")?;

    if reply == "ok\n" {
        Ok(())
    } else {
        fail("JournalDock did not respond.")
    }
}

//! Development bridge: serves `api::dispatch` over HTTP on 127.0.0.1, so the
//! frontend can run in a normal browser (Vite + Playwright) against the real
//! backend. An example and not a binary, because Tauri puts every binary of the
//! crate into the app bundle.
//!
//! `cargo run --example devserver -- [port]` (default 5175)
//! POST /call {"cmd": "...", "args": {...}} -> {"ok": value} | {"err": "..."}

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;

use serde_json::{json, Value};
use themeloom_app_lib::api::{dispatch, AppState};

fn main() {
    let port: u16 = std::env::args()
        .nth(1)
        .and_then(|p| p.parse().ok())
        .unwrap_or(5175);
    let listener = TcpListener::bind(("127.0.0.1", port)).expect("bind");
    eprintln!("themeloom devserver on http://127.0.0.1:{port}");
    let state = Arc::new(AppState::default());
    for stream in listener.incoming().flatten() {
        let st = state.clone();
        std::thread::spawn(move || {
            if let Err(e) = handle(stream, &st) {
                eprintln!("request failed: {e}");
            }
        });
    }
}

fn handle(mut stream: TcpStream, state: &AppState) -> std::io::Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut request_line = String::new();
    reader.read_line(&mut request_line)?;
    let mut len = 0usize;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line)? == 0 || line == "\r\n" {
            break;
        }
        if let Some((k, v)) = line.split_once(':') {
            if k.eq_ignore_ascii_case("content-length") {
                len = v.trim().parse().unwrap_or(0);
            }
        }
    }
    let cors = "Access-Control-Allow-Origin: *\r\nAccess-Control-Allow-Headers: content-type\r\nAccess-Control-Allow-Methods: POST, OPTIONS\r\n";
    if request_line.starts_with("OPTIONS") {
        write!(
            stream,
            "HTTP/1.1 204 No Content\r\n{cors}Content-Length: 0\r\n\r\n"
        )?;
        return Ok(());
    }
    if len > 64 * 1024 * 1024 {
        write!(
            stream,
            "HTTP/1.1 413 Payload Too Large\r\nContent-Length: 0\r\n\r\n"
        )?;
        return Ok(());
    }
    let mut body = vec![0; len];
    reader.read_exact(&mut body)?;
    let reply = match serde_json::from_slice::<Value>(&body) {
        Ok(req) => {
            let cmd = req["cmd"].as_str().unwrap_or_default().to_string();
            match dispatch(state, &cmd, req.get("args").cloned().unwrap_or(Value::Null)) {
                Ok(v) => json!({ "ok": v }),
                Err(e) => json!({ "err": e }),
            }
        }
        Err(e) => json!({ "err": format!("bad request: {e}") }),
    };
    let out = serde_json::to_vec(&reply)?;
    write!(
        stream,
        "HTTP/1.1 200 OK\r\n{cors}Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        out.len()
    )?;
    stream.write_all(&out)
}

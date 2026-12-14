//! Transport hygiene for the JSON-lines control server: bounded line reads,
//! an auth-first frame on TCP, and control-token handling.
//!
//! The TCP server binds loopback only. A connection must answer the
//! `auth` method with the configured token within [`AUTH_DEADLINE`] before any
//! other method is served; every other frame is refused and the connection
//! closes. Tokens are compared in constant time.

use std::io::{BufRead, Write};
use std::net::TcpStream;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{json, Value};

use crate::automation::budgets::write_reply;
use crate::automation::headless::Headless;
use crate::automation::{bad, rpc, AutomationError, Result};

/// Maximum request line accepted on either transport.
pub const MAX_REQUEST_BYTES: usize = 1 << 20;
/// Maximum simultaneous TCP connections.
pub const MAX_CONNECTIONS: usize = 8;
/// How long a fresh TCP connection has to authenticate.
pub const AUTH_DEADLINE: Duration = Duration::from_secs(10);
/// Minimum length of a control token.
pub const MIN_TOKEN_LEN: usize = 16;

/// Resolve the control token for a TCP server: `--control-token`, a token
/// file, or a freshly generated random token printed at launch.
pub fn server_token(token: Option<&str>, token_file: Option<&Path>) -> Result<String> {
    match (token, token_file) {
        (Some(_), Some(_)) => Err(bad(
            "--control-token and --control-token-file are mutually exclusive",
        )),
        (Some(token), None) => {
            validate_token(token)?;
            Ok(token.to_string())
        }
        (None, Some(path)) => {
            let text = std::fs::read_to_string(path)
                .map_err(|error| AutomationError::Io(format!("{}: {error}", path.display())))?;
            let token = text.trim().to_string();
            validate_token(&token)?;
            Ok(token)
        }
        (None, None) => Ok(generate_token()),
    }
}

fn validate_token(token: &str) -> Result<()> {
    if token.len() < MIN_TOKEN_LEN {
        return Err(bad(format!(
            "control token must be at least {MIN_TOKEN_LEN} characters"
        )));
    }
    if token.len() > 256 {
        return Err(bad("control token must be at most 256 characters"));
    }
    if token.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(bad(
            "control token must not contain whitespace or control characters",
        ));
    }
    Ok(())
}

/// Generate 32 random bytes as 64 hex characters: `/dev/urandom` when
/// available, otherwise a time/PID mix (still unique per launch).
fn generate_token() -> String {
    let mut bytes = [0u8; 32];
    let filled = std::fs::File::open("/dev/urandom")
        .and_then(|mut file| {
            use std::io::Read as _;
            file.read_exact(&mut bytes)
        })
        .is_ok();
    if !filled {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let mut state =
            (nanos as u64) ^ ((std::process::id() as u64) << 32) ^ 0x9e37_79b9_7f4a_7c15;
        for byte in &mut bytes {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            *byte = (state & 0xff) as u8;
        }
    }
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Constant-time string comparison.
fn constant_time_eq(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

/// The reply to a connection's first frame: `auth` with the right token
/// authenticates; anything else is refused. Returns `(reply, authenticated)`.
pub fn authentication_reply(line: &str, token: &str) -> (Value, bool) {
    let request: Value = match serde_json::from_str(line) {
        Ok(value) => value,
        Err(error) => {
            return (
                json!({"id": null, "ok": false, "error": format!("bad JSON: {error}")}),
                false,
            );
        }
    };
    let id = request.get("id").cloned().unwrap_or(Value::Null);
    let method = request.get("method").and_then(Value::as_str).unwrap_or("");
    if method != "auth" {
        return (
            json!({"id": id, "ok": false, "error": "authentication required"}),
            false,
        );
    }
    let supplied = request
        .get("params")
        .and_then(|params| params.get("token"))
        .and_then(Value::as_str)
        .unwrap_or("");
    if constant_time_eq(supplied, token) {
        (
            json!({"id": id, "ok": true, "result": {"authenticated": true}}),
            true,
        )
    } else {
        (
            json!({"id": id, "ok": false, "error": "invalid token"}),
            false,
        )
    }
}

/// An `auth` frame on an already authenticated connection.
pub fn repeat_auth_reply(line: &str) -> Option<Value> {
    let request: Value = serde_json::from_str(line).ok()?;
    if request.get("method").and_then(Value::as_str) != Some("auth") {
        return None;
    }
    Some(json!({
        "id": request.get("id").cloned().unwrap_or(Value::Null),
        "ok": false,
        "error": "already authenticated",
    }))
}

/// Result of one bounded line read.
pub enum LineRead {
    Eof,
    Line,
    TooLong,
}

/// Read one `\n`-terminated line of at most [`MAX_REQUEST_BYTES`] bytes. A line
/// that is too long is consumed to its newline and reported as `TooLong`, so
/// the next read starts at the following request.
pub fn read_bounded_line(
    reader: &mut impl BufRead,
    out: &mut Vec<u8>,
) -> std::io::Result<LineRead> {
    out.clear();
    let mut too_long = false;
    loop {
        let available = match reader.fill_buf() {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        };
        if available.is_empty() {
            if too_long {
                return Ok(LineRead::TooLong);
            }
            return Ok(if out.is_empty() {
                LineRead::Eof
            } else {
                LineRead::Line
            });
        }
        let (chunk_len, newline) = match available.iter().position(|&b| b == b'\n') {
            Some(index) => (index + 1, true),
            None => (available.len(), false),
        };
        if !too_long {
            let content = &available[..if newline { chunk_len - 1 } else { chunk_len }];
            if out.len() + content.len() > MAX_REQUEST_BYTES {
                too_long = true;
                out.clear();
            } else {
                out.extend_from_slice(content);
            }
        }
        reader.consume(chunk_len);
        if newline {
            return Ok(if too_long {
                LineRead::TooLong
            } else {
                LineRead::Line
            });
        }
    }
}

/// Serve authenticated JSON lines on a loopback TCP address with one shared
/// session. Connections authenticate first and get their own thread.
pub fn serve_tcp(
    addr: &str,
    headless: Arc<Mutex<Headless>>,
    token: String,
    ready: impl FnOnce(std::net::SocketAddr),
) -> Result<()> {
    let listener = std::net::TcpListener::bind(addr)
        .map_err(|error| AutomationError::Io(format!("cannot bind {addr}: {error}")))?;
    let local = listener
        .local_addr()
        .map_err(|error| AutomationError::Io(format!("cannot read socket address: {error}")))?;
    ready(local);
    let active = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    for stream in listener.incoming() {
        let stream = match stream {
            Ok(stream) => stream,
            Err(_) => continue,
        };
        if active.load(std::sync::atomic::Ordering::Relaxed) >= MAX_CONNECTIONS {
            let _ = stream.shutdown(std::net::Shutdown::Both);
            continue;
        }
        active.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let headless = Arc::clone(&headless);
        let token = token.clone();
        let active = Arc::clone(&active);
        std::thread::spawn(move || {
            let _ = serve_tcp_connection(&headless, stream, &token);
            active.fetch_sub(1, std::sync::atomic::Ordering::Relaxed);
        });
    }
    Ok(())
}

fn serve_tcp_connection(
    headless: &Mutex<Headless>,
    stream: TcpStream,
    token: &str,
) -> std::io::Result<()> {
    let _ = stream.set_read_timeout(Some(AUTH_DEADLINE));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(10)));
    let mut writer = stream.try_clone()?;
    let mut reader = std::io::BufReader::new(stream);
    let mut line = Vec::new();
    loop {
        match read_bounded_line(&mut reader, &mut line)? {
            LineRead::Eof => return Ok(()),
            LineRead::TooLong => {
                write_reply(
                    &mut writer,
                    &json!({"id": null, "ok": false, "error": format!("request exceeds {MAX_REQUEST_BYTES} bytes")}),
                )?;
                writer.flush()?;
            }
            LineRead::Line => {
                if line.iter().all(|byte| byte.is_ascii_whitespace()) {
                    continue;
                }
                let text = match std::str::from_utf8(&line) {
                    Ok(text) => text,
                    Err(_) => {
                        write_reply(
                            &mut writer,
                            &json!({"id": null, "ok": false, "error": "request is not valid UTF-8"}),
                        )?;
                        writer.flush()?;
                        continue;
                    }
                };
                let (reply, authenticated) = authentication_reply(text, token);
                write_reply(&mut writer, &reply)?;
                writer.flush()?;
                if authenticated {
                    break;
                }
                return Ok(());
            }
        }
    }
    let _ = reader.get_ref().set_read_timeout(None);
    let _ = reader.get_ref().set_write_timeout(None);
    loop {
        let reply = match read_bounded_line(&mut reader, &mut line) {
            Ok(LineRead::Eof) => return Ok(()),
            Ok(LineRead::TooLong) => {
                json!({"id": null, "ok": false, "error": format!("request exceeds {MAX_REQUEST_BYTES} bytes")})
            }
            Ok(LineRead::Line) => {
                if line.iter().all(|byte| byte.is_ascii_whitespace()) {
                    continue;
                }
                match std::str::from_utf8(&line) {
                    Ok(text) => {
                        repeat_auth_reply(text).unwrap_or_else(|| rpc::respond(headless, text))
                    }
                    Err(_) => {
                        json!({"id": null, "ok": false, "error": "request is not valid UTF-8"})
                    }
                }
            }
            Err(error) => return Err(error),
        };
        write_reply(&mut writer, &reply)?;
        writer.flush()?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_must_be_long_and_free_of_whitespace() {
        assert!(validate_token("0123456789abcdef").is_ok());
        assert!(validate_token("short").is_err());
        assert!(validate_token("0123456789abcdef with space").is_err());
    }

    #[test]
    fn auth_reply_requires_the_exact_token() {
        let token = "0123456789abcdef";
        let (reply, ok) = authentication_reply(
            r#"{"id":1,"method":"auth","params":{"token":"0123456789abcdef"}}"#,
            token,
        );
        assert!(ok);
        assert_eq!(reply["result"]["authenticated"], true);
        let (reply, ok) = authentication_reply(
            r#"{"id":2,"method":"auth","params":{"token":"0123456789abcdee"}}"#,
            token,
        );
        assert!(!ok);
        assert_eq!(reply["error"], "invalid token");
        let (reply, ok) = authentication_reply(r#"{"id":3,"method":"methods"}"#, token);
        assert!(!ok);
        assert_eq!(reply["error"], "authentication required");
    }

    #[test]
    fn bounded_line_reads_split_long_lines_and_keep_serving() {
        let data = format!("{}\nok\n", "x".repeat(MAX_REQUEST_BYTES + 10));
        let mut reader = std::io::BufReader::new(data.as_bytes());
        let mut line = Vec::new();
        assert!(matches!(
            read_bounded_line(&mut reader, &mut line).unwrap(),
            LineRead::TooLong
        ));
        assert!(matches!(
            read_bounded_line(&mut reader, &mut line).unwrap(),
            LineRead::Line
        ));
        assert_eq!(line, b"ok");
        assert!(matches!(
            read_bounded_line(&mut reader, &mut line).unwrap(),
            LineRead::Eof
        ));
    }

    #[test]
    fn repeat_auth_is_recognised() {
        let reply = repeat_auth_reply(r#"{"id":"again","method":"auth","params":{}}"#).unwrap();
        assert_eq!(reply["error"], "already authenticated");
        assert!(repeat_auth_reply(r#"{"id":1,"method":"methods"}"#).is_none());
    }

    #[test]
    fn tcp_connections_authenticate_first_and_then_answer_methods() {
        use std::io::{BufRead, BufReader};
        use std::sync::mpsc;

        let headless = Arc::new(Mutex::new(Headless::new()));
        let token = String::from("0123456789abcdef");
        let (sender, receiver) = mpsc::channel();
        let server_headless = Arc::clone(&headless);
        let server_token = token.clone();
        std::thread::spawn(move || {
            let _ = serve_tcp("127.0.0.1:0", server_headless, server_token, move |addr| {
                let _ = sender.send(addr);
            });
        });
        let address = receiver
            .recv_timeout(Duration::from_secs(5))
            .expect("server ready");

        let connect = || {
            let stream = TcpStream::connect(address).unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let reader = BufReader::new(stream.try_clone().unwrap());
            (stream, reader)
        };
        let read_line = |reader: &mut BufReader<TcpStream>| -> Value {
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            serde_json::from_str(&line).unwrap()
        };

        let (mut stream, mut reader) = connect();
        writeln!(stream, "{{\"id\":1,\"method\":\"methods\"}}").unwrap();
        let reply = read_line(&mut reader);
        assert_eq!(reply["error"], "authentication required", "{reply}");
        drop(stream);

        let (mut stream, mut reader) = connect();
        writeln!(
            stream,
            "{{\"id\":2,\"method\":\"auth\",\"params\":{{\"token\":\"ffffffffffffffff\"}}}}"
        )
        .unwrap();
        let reply = read_line(&mut reader);
        assert_eq!(reply["error"], "invalid token", "{reply}");
        drop(stream);

        let (mut stream, mut reader) = connect();
        writeln!(
            stream,
            "{{\"id\":3,\"method\":\"auth\",\"params\":{{\"token\":\"{token}\"}}}}"
        )
        .unwrap();
        let reply = read_line(&mut reader);
        assert_eq!(reply["result"]["authenticated"], true, "{reply}");
        writeln!(
            stream,
            "{{\"id\":4,\"method\":\"auth\",\"params\":{{\"token\":\"{token}\"}}}}"
        )
        .unwrap();
        let reply = read_line(&mut reader);
        assert_eq!(reply["error"], "already authenticated", "{reply}");
        writeln!(stream, "{{\"id\":5,\"method\":\"methods\"}}").unwrap();
        let reply = read_line(&mut reader);
        assert_eq!(reply["ok"], true, "{reply}");
        assert!(reply["result"]
            .as_array()
            .unwrap()
            .contains(&Value::from("doc.render")));
    }
}

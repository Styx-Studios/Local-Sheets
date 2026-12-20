//! Where MCP tool calls end up: a control-channel method call.

use std::io::{BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::time::Duration;

use serde_json::{Value, json};

/// Something that answers control-channel methods (`engine.execute`, `engine.commands`,
/// `document.inspect`, `sheet.read`, `ui.screenshot`, …).
pub trait Backend {
    /// Call one method. `Ok` carries the `result`, `Err` the error message.
    fn call(&mut self, method: &str, params: Value) -> Result<Value, String>;
    /// True when a real UI is attached (`ui.screenshot` and dialogs work).
    fn has_ui(&self) -> bool;
    /// Short human description ("headless", "connected to 127.0.0.1:7979").
    fn describe(&self) -> String;
}

/// Read/write timeout on the control connection.
const IO_TIMEOUT: Duration = Duration::from_secs(30);
/// Longest reply line accepted from the app (guards against a runaway peer).
const MAX_REPLY: u64 = 256 * 1024 * 1024;

/// A running Local Sheets app, reached through its loopback control port.
pub struct Remote {
    addr: String,
    token: String,
    /// How long the app has to answer the token ([`IO_TIMEOUT`]; shorter in tests).
    handshake_timeout: Duration,
    conn: Option<(BufReader<TcpStream>, TcpStream)>,
    next_id: u64,
}

impl Remote {
    /// Connect to `addr` (`127.0.0.1:7979`), failing fast when nothing is listening. The app
    /// requires a token (#777): `LOCALSHEETS_CONTROL_TOKEN`, else the file the app wrote for this port.
    pub fn connect(addr: &str) -> std::io::Result<Self> {
        let token = crate::control_auth::client_token(addr).map_err(|e| std::io::Error::new(std::io::ErrorKind::PermissionDenied, e))?;
        Self::connect_with_token(addr, token)
    }

    /// Like [`Remote::connect`] with a token the caller already has.
    pub fn connect_with_token(addr: &str, token: String) -> std::io::Result<Self> {
        Self::connect_with_handshake_timeout(addr, token, IO_TIMEOUT)
    }

    /// Like [`Remote::connect_with_token`], with the time the app has to answer the token.
    pub(crate) fn connect_with_handshake_timeout(addr: &str, token: String, handshake_timeout: Duration) -> std::io::Result<Self> {
        let mut r = Self { addr: addr.to_string(), token, handshake_timeout, conn: None, next_id: 1 };
        r.reconnect()?;
        Ok(r)
    }

    pub fn addr(&self) -> &str {
        &self.addr
    }

    fn reconnect(&mut self) -> std::io::Result<()> {
        self.conn = None;
        let s = connect_first(&self.addr, self.addr.to_socket_addrs()?, |sa| TcpStream::connect_timeout(sa, Duration::from_secs(2)))?;
        s.set_nodelay(true).ok();
        s.set_read_timeout(Some(self.handshake_timeout)).ok();
        s.set_write_timeout(Some(IO_TIMEOUT)).ok();
        let read = s.try_clone()?;
        let mut conn = (BufReader::new(read), s);
        Self::authenticate(&mut conn, &self.token, self.handshake_timeout)?;
        conn.1.set_read_timeout(Some(IO_TIMEOUT)).ok();
        self.conn = Some(conn);
        Ok(())
    }

    /// The handshake every connection starts with: the app closes one that doesn't send the token first.
    ///
    /// A wrong token is answered `authentication required`. An app with every waiting place
    /// taken closes the connection before reading anything, so a connection closed or reset
    /// before any answer means the app is busy, or the port isn't the app's
    /// ([`std::io::ErrorKind::ResourceBusy`]), as does an answer starting with `busy`. No answer
    /// within `timeout` is its own error, so it doesn't read as nothing listening.
    fn authenticate(conn: &mut (BufReader<TcpStream>, TcpStream), token: &str, timeout: Duration) -> std::io::Result<()> {
        use std::io::ErrorKind::{BrokenPipe, ConnectionAborted, ConnectionReset, TimedOut, WouldBlock};
        let (reader, writer) = conn;
        let mut reply = String::new();
        let sent = writer
            .write_all(crate::control_auth::auth_line(0, token).as_bytes())
            .and_then(|()| writer.write_all(b"\n"))
            .and_then(|()| writer.flush())
            .and_then(|()| std::io::Read::take(reader, 64 * 1024).read_line(&mut reply));
        match sent {
            Ok(0) => return Err(busy("closed the connection")),
            Ok(_) => {}
            Err(e) if matches!(e.kind(), ConnectionAborted | ConnectionReset | BrokenPipe) => {
                return Err(busy(&format!("dropped the connection ({e})")));
            }
            Err(e) if matches!(e.kind(), TimedOut | WouldBlock) => {
                return Err(std::io::Error::other(format!(
                    "the port took the connection but did not answer the token within {timeout:?} (is it a Local Sheets control port?)"
                )));
            }
            Err(e) => return Err(e),
        }
        let answer = serde_json::from_str::<Value>(reply.trim()).ok();
        if answer.as_ref().and_then(|v| v.get("ok")).and_then(Value::as_bool) == Some(true) {
            return Ok(());
        }
        match answer.as_ref().and_then(|v| v.get("error")).and_then(Value::as_str) {
            Some("authentication required") => Err(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "the app refused the control token (is LOCALSHEETS_CONTROL_TOKEN or the app's token file for this port out of date?)",
            )),
            Some(e) if e.starts_with("busy") => Err(std::io::Error::new(std::io::ErrorKind::ResourceBusy, format!("the app answered: {e}"))),
            Some(e) => Err(std::io::Error::other(format!("the app did not accept the connection: {e}"))),
            None => Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "the app's answer to the token is not a control reply")),
        }
    }

    fn roundtrip(&mut self, line: &str) -> std::io::Result<String> {
        if self.conn.is_none() {
            self.reconnect()?;
        }
        let Some((reader, writer)) = self.conn.as_mut() else {
            return Err(std::io::Error::new(std::io::ErrorKind::NotConnected, "not connected"));
        };
        writer.write_all(line.as_bytes())?;
        writer.write_all(b"\n")?;
        writer.flush()?;
        let mut reply = String::new();
        let n = std::io::Read::take(reader, MAX_REPLY).read_line(&mut reply)?;
        if n == 0 {
            return Err(std::io::Error::new(std::io::ErrorKind::UnexpectedEof, "control channel closed"));
        }
        Ok(reply)
    }
}

/// The first of `addrs` that `connect` reaches. The token is written to every connection, so it
/// only goes to this machine: an address that isn't loopback is skipped without connecting
/// (checked on the resolved address, which also catches a `localhost` that resolves elsewhere).
pub(crate) fn connect_first<T>(
    label: &str,
    addrs: impl IntoIterator<Item = SocketAddr>,
    mut connect: impl FnMut(&SocketAddr) -> std::io::Result<T>,
) -> std::io::Result<T> {
    // The error of a real attempt wins over that of an address skipped before or after it.
    let mut tried = None;
    let mut skipped = None;
    for sa in addrs {
        if !sa.ip().is_loopback() {
            skipped.get_or_insert_with(|| {
                std::io::Error::new(std::io::ErrorKind::PermissionDenied, format!("{label}: the control channel is loopback only, not {}", sa.ip()))
            });
            continue;
        }
        match connect(&sa) {
            Ok(s) => return Ok(s),
            Err(e) => tried = Some(e),
        }
    }
    Err(tried.or(skipped).unwrap_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, format!("cannot resolve {label}"))))
}

/// The app took the connection but has no room for it now (every place for a connection waiting
/// to authenticate is taken): try again.
fn busy(what: &str) -> std::io::Error {
    std::io::Error::new(
        std::io::ErrorKind::ResourceBusy,
        format!("the port {what} before answering the token: the app is busy, or this is not a Local Sheets control port"),
    )
}

impl Backend for Remote {
    fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1);
        let line = json!({"id": id, "method": method, "params": params}).to_string();
        // One retry with a fresh connection (the app may have restarted).
        let reply = match self.roundtrip(&line) {
            Ok(r) => r,
            Err(_) => {
                self.conn = None;
                self.roundtrip(&line).map_err(|e| {
                    self.conn = None;
                    format!("Local Sheets app at {} is not reachable: {e}", self.addr)
                })?
            }
        };
        let v: Value = serde_json::from_str(reply.trim()).map_err(|e| format!("bad reply from app: {e}"))?;
        if v.get("ok").and_then(Value::as_bool) == Some(true) {
            Ok(v.get("result").cloned().unwrap_or(Value::Null))
        } else {
            Err(v.get("error").and_then(Value::as_str).unwrap_or("unknown error").to_string())
        }
    }

    fn has_ui(&self) -> bool {
        true
    }

    fn describe(&self) -> String {
        format!("connected to the Local Sheets app at {}", self.addr)
    }
}

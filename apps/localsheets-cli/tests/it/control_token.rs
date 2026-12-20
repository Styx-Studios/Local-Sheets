//! `localsheets-cli send` and `mcp --connect` open every connection to the app with its control
//! token, read from `LOCALSHEETS_CONTROL_TOKEN` or from the app's token file for the port. The
//! token only goes to this machine, and an app that is there but busy is not reported as a
//! refused token or as no app at all.

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::Duration;

use serde_json::{Value, json};

const TOKEN: &str = "cli-test-token-0123456789abcdef";

/// The CLI with no token of the user's and its user folders under `home`, so a test never reads
/// the real token file.
fn bin(home: &Path) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_localsheets-cli"));
    c.env_remove("LOCALSHEETS_CONTROL_TOKEN").env("USERPROFILE", home).env("HOME", home).env("XDG_RUNTIME_DIR", home);
    c.stdin(Stdio::null());
    c
}

fn tmpdir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("localsheets-cli-token-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A stand-in app on a loopback port: it answers the first connection's handshake like the real
/// app and then each request with its method name. Returns the port and a handle yielding the
/// lines it was sent.
fn app() -> (u16, std::thread::JoinHandle<Vec<Value>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let handle = std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        stream.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
        let mut out: &TcpStream = &stream;
        let mut seen = Vec::new();
        for (i, line) in BufReader::new(&stream).lines().map_while(Result::ok).enumerate() {
            let msg: Value = serde_json::from_str(&line).unwrap();
            seen.push(msg.clone());
            let reply = if i == 0 {
                if msg["method"] != "auth" || msg["params"]["token"] != TOKEN {
                    writeln!(out, "{}", json!({"ok": false, "error": "authentication required"})).unwrap();
                    break;
                }
                json!({"id": msg["id"], "ok": true, "result": {"authenticated": true}})
            } else {
                json!({"id": msg["id"], "ok": true, "result": msg["method"]})
            };
            writeln!(out, "{reply}").unwrap();
            if i == 1 {
                break;
            }
        }
        seen
    });
    (port, handle)
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

/// `send` to an app on this machine authenticates with the token and gets its answer, also
/// through `127.0.0.1:PORT`.
#[test]
fn send_to_loopback_sends_the_token() {
    let home = tmpdir("loopback");
    let (port, fake) = app();
    let out = bin(&home).env("LOCALSHEETS_CONTROL_TOKEN", TOKEN).args(["send", &format!("127.0.0.1:{port}"), "ui.inspect"]).output().unwrap();
    let seen = fake.join().unwrap();
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(seen.first().map(|m| m["params"]["token"].clone()), Some(json!(TOKEN)), "{seen:?}");
    assert!(String::from_utf8_lossy(&out.stdout).contains("ui.inspect"));
    std::fs::remove_dir_all(&home).unwrap();
}

/// `send HOST:PORT` refuses a host off this machine before connecting, as `mcp --connect` does,
/// so the token never leaves it. Literal addresses only, so nothing is looked up: 192.0.2.0/24
/// and 2001:db8::/32 are for documentation.
#[test]
fn send_refuses_a_host_that_is_not_loopback() {
    let home = tmpdir("host");
    for addr in ["192.0.2.5:7979", "[2001:db8::1]:7979"] {
        let out = bin(&home).env("LOCALSHEETS_CONTROL_TOKEN", TOKEN).args(["send", addr, "ui.inspect"]).output().unwrap();
        let err = stderr(&out);
        assert!(!out.status.success(), "{addr}");
        assert!(err.contains("loopback only") && !err.contains(TOKEN), "{addr}: {err}");
    }
    std::fs::remove_dir_all(&home).unwrap();
}

/// An app that takes the connection and closes it without answering the token (the app does
/// that when every waiting place is taken) is busy: not a refused token, not an absent app.
#[test]
fn a_busy_app_is_not_reported_as_refusing_the_token_or_absent() {
    let home = tmpdir("busy");
    for cmd in ["send", "mcp"] {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let fake = std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            stream.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
            let mut line = String::new();
            BufReader::new(&stream).read_line(&mut line).unwrap();
        });
        let port = port.to_string();
        let args: Vec<&str> = if cmd == "send" { vec!["send", &port, "ui.inspect"] } else { vec!["mcp", "--connect", &port] };
        let out = bin(&home).env("LOCALSHEETS_CONTROL_TOKEN", TOKEN).args(&args).output().unwrap();
        fake.join().unwrap();
        let err = stderr(&out);
        assert!(!out.status.success(), "{cmd}");
        assert!(err.contains("the app is busy, or this is not a Local Sheets control port"), "{cmd}: {err}");
        assert!(!err.contains("refused the control token") && !err.contains("start it with"), "{cmd}: {err}");
    }
    std::fs::remove_dir_all(&home).unwrap();
}

/// Nothing on the port: the hint names the port alone, also for `localhost:PORT`.
#[test]
fn an_absent_app_is_told_by_its_port() {
    let home = tmpdir("absent");
    let out = bin(&home).env("LOCALSHEETS_CONTROL_TOKEN", TOKEN).args(["send", "localhost:1", "ui.inspect"]).output().unwrap();
    let err = stderr(&out);
    assert!(!out.status.success());
    assert!(err.contains("no Local Sheets app") && err.contains("start it with `localsheets --control 1`"), "{err}");
    std::fs::remove_dir_all(&home).unwrap();
}

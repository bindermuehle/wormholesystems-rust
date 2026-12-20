//! What the tests of the dialogs stand on: a server on a loopback port that answers as the
//! real one would, so the client and everything above it run as they are.

use std::collections::HashMap;
use std::io::{BufRead as _, BufReader, Write as _};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::sync::{Arc, Mutex};

use serde_json::Value;

use crate::api::Client;

type Answers = Arc<Mutex<HashMap<String, Value>>>;

/// A server that answers each path with what it was told to, and with a 404 otherwise.
/// It lives as long as the test run: its thread ends with the process.
pub(crate) struct Server {
    base: String,
    answers: Answers,
}

impl Server {
    pub(crate) fn start() -> Server {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("a free port");
        let port = listener.local_addr().expect("bound").port();
        let answers = Answers::default();
        std::thread::spawn({
            let answers = Arc::clone(&answers);
            move || {
                for stream in listener.incoming().flatten() {
                    answer(stream, &answers);
                }
            }
        });
        Server {
            base: format!("http://127.0.0.1:{port}"),
            answers,
        }
    }

    /// Answer `path` with `body` from now on, whatever is asked of it.
    pub(crate) fn serve(&self, path: &str, body: Value) -> &Server {
        let mut answers = self.answers.lock().expect("no test panics holding it");
        answers.insert(path.into(), body);
        self
    }

    pub(crate) fn client(&self) -> Client {
        Client::new(&self.base, "token")
    }
}

/// Read one request and answer it. The connection is closed after each, which the client
/// is told, so it never waits on one that is gone.
fn answer(mut stream: TcpStream, answers: &Answers) {
    let mut reader = BufReader::new(&stream);
    let mut first = String::new();
    if reader.read_line(&mut first).is_err() {
        return;
    }
    // The rest of the head: a GET has nothing after it.
    let mut line = String::new();
    while reader.read_line(&mut line).is_ok_and(|read| read > 2) {
        line.clear();
    }
    let target = first.split_whitespace().nth(1).unwrap_or_default();
    let path = target.split('?').next().unwrap_or_default();
    let found = answers.lock().ok().and_then(|all| all.get(path).cloned());
    let (status, body) = match found {
        Some(body) => ("200 OK", body.to_string()),
        None => ("404 Not Found", r#"{"error":"not served"}"#.to_string()),
    };
    let _ = write!(
        stream,
        "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\
         connection: close\r\n\r\n{body}",
        body.len()
    );
}

// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/22 00:10:51.436950
//+ Revised: 	2026/11/22 00:10:51.436950
// -----------------------------------------------------------------------------

//! A fake forge on 127.0.0.1: canned answers per path, a redirect, an answer that never comes,
//! and a count of requests per path, so a test can prove the bundle was never asked for.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Clone)]
pub enum Reply {
    Ok(Vec<u8>),
    Status(u16),
    /// `303 See Other`, as GitLab answers its "latest" permalink.
    SeeOther(String),
    /// Accepts and says nothing for this long.
    Silent(Duration),
}

#[derive(Default)]
struct Routes {
    replies: HashMap<String, Reply>,
    requests: HashMap<String, usize>,
    agents: HashMap<String, String>,
}

pub struct Forge {
    pub origin: String,
    routes: Arc<Mutex<Routes>>,
}

impl Forge {
    pub fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let origin = format!("http://{}", listener.local_addr().unwrap());
        let routes = Arc::new(Mutex::new(Routes::default()));
        let shared = Arc::clone(&routes);
        std::thread::Builder::new()
            .name("fixture-forge".into())
            .spawn(move || {
                for stream in listener.incoming().flatten() {
                    let routes = Arc::clone(&shared);
                    std::thread::spawn(move || answer(stream, &routes));
                }
            })
            .unwrap();
        Self { origin, routes }
    }

    pub fn url(&self, path: &str) -> String {
        format!("{}{path}", self.origin)
    }

    pub fn set(&self, path: &str, reply: Reply) {
        self.routes.lock().unwrap().replies.insert(path.to_string(), reply);
    }

    /// The `User-Agent` of the last request for `path`.
    pub fn user_agent(&self, path: &str) -> Option<String> {
        self.routes.lock().unwrap().agents.get(path).cloned()
    }

    pub fn requests(&self, path: &str) -> usize {
        self.routes.lock().unwrap().requests.get(path).copied().unwrap_or(0)
    }
}

fn answer(stream: TcpStream, routes: &Mutex<Routes>) {
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    if reader.read_line(&mut line).is_err() {
        return;
    }
    let path = line.split_whitespace().nth(1).unwrap_or("/").to_string();
    // the headers, up to the blank line
    let mut header = String::new();
    let mut agent = None;
    while reader.read_line(&mut header).is_ok_and(|read| read > 2) {
        if let Some((name, value)) = header.split_once(':')
            && name.eq_ignore_ascii_case("user-agent")
        {
            agent = Some(value.trim().to_string());
        }
        header.clear();
    }
    let reply = {
        let mut routes = routes.lock().unwrap();
        *routes.requests.entry(path.clone()).or_default() += 1;
        if let Some(agent) = agent {
            routes.agents.insert(path.clone(), agent);
        }
        routes.replies.get(&path).cloned().unwrap_or(Reply::Status(404))
    };
    let mut stream = reader.into_inner();
    let (status, extra, body) = match reply {
        Reply::Ok(body) => ("200 OK".to_string(), String::new(), body),
        Reply::Status(code) => (format!("{code} Fixture"), String::new(), Vec::new()),
        Reply::SeeOther(to) => ("303 See Other".to_string(), format!("Location: {to}\r\n"), Vec::new()),
        Reply::Silent(wait) => {
            std::thread::sleep(wait);
            return;
        }
    };
    let head = format!("HTTP/1.1 {status}\r\n{extra}Content-Length: {}\r\nConnection: close\r\n\r\n", body.len());
    let _ = stream.write_all(head.as_bytes()).and_then(|()| stream.write_all(&body));
}

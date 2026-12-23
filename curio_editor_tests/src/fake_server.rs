use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

/// A web server on this machine that answers with what `pages` holds for a path, and remembers what was asked.
pub struct FakeServer {
    pub host: String,
    pub pages: Arc<Mutex<HashMap<String, Vec<u8>>>>,
    /// The path and the `Authorization` header of each request.
    pub requests: Arc<Mutex<Vec<(String, String)>>>,
}

impl FakeServer {
    pub fn start() -> FakeServer {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let server = FakeServer {
            host: format!("http://{}", listener.local_addr().unwrap()),
            pages: Default::default(),
            requests: Default::default(),
        };
        let (pages, requests) = (server.pages.clone(), server.requests.clone());
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let mut lines = BufReader::new(stream.try_clone().unwrap())
                    .lines()
                    .map_while(Result::ok);
                let path = lines
                    .next()
                    .and_then(|x| x.split(' ').nth(1).map(str::to_string))
                    .unwrap_or_default();
                let key = lines
                    .take_while(|x| !x.is_empty())
                    .find_map(|x| x.strip_prefix("Authorization: ").map(str::to_string))
                    .unwrap_or_default();
                requests.lock().unwrap().push((path.clone(), key));
                let page = pages.lock().unwrap().get(&path).cloned();
                let status = if page.is_some() { "200 OK" } else { "404 Not Found" };
                let body = page.unwrap_or_default();
                let _ = write!(stream, "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                let _ = stream.write_all(&body);
            }
        });
        server
    }

    pub fn put(&self, path: &str, body: impl Into<Vec<u8>>) {
        self.pages
            .lock()
            .unwrap()
            .insert(path.to_string(), body.into());
    }
}

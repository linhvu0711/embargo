//! The page a browser shows in place of a blocked one.
//!
//! Each address holds a secret, so no other web page can guess it, and no
//! answer lets another site read it.

use std::collections::HashMap;
use std::fs::File;
use std::io::{self, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

const REQUEST_TIME: Duration = Duration::from_secs(2);
const REQUEST_SIZE: usize = 8 * 1024;

/// Serves the pages for as long as the process runs.
#[derive(Clone)]
pub(crate) struct BlockPage {
    port: u16,
    random: Arc<File>,
    /// The blocked site behind each secret.
    pages: Arc<Mutex<HashMap<String, String>>>,
}

impl BlockPage {
    pub(crate) fn start() -> io::Result<BlockPage> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let page = BlockPage {
            port: listener.local_addr()?.port(),
            random: Arc::new(File::open("/dev/urandom")?),
            pages: Arc::default(),
        };
        let server = page.clone();
        thread::Builder::new()
            .name("block page".into())
            .spawn(move || {
                for stream in listener.incoming().flatten() {
                    let server = server.clone();
                    // A browser that gets no answer asks again.
                    let _ = thread::Builder::new().spawn(move || server.answer(stream));
                }
            })?;
        Ok(page)
    }

    /// A new address for each swap.
    pub(crate) fn address_for(&self, site: &str) -> String {
        let mut secret = [0; 16];
        (&*self.random)
            .read_exact(&mut secret)
            .expect("/dev/urandom always has bytes");
        let secret = format!("{:032x}", u128::from_ne_bytes(secret));
        let address = format!("http://{}/{secret}", self.host());
        self.pages.lock().unwrap().insert(secret, site.into());
        address
    }

    fn host(&self) -> String {
        format!("{}:{}", Ipv4Addr::LOCALHOST, self.port)
    }

    fn answer(&self, mut stream: TcpStream) -> io::Result<()> {
        let request = read(&mut stream)?;
        let answer = match self.page(&request) {
            Some(page) => page,
            None => "HTTP/1.1 404 Not Found\r\n\
                     Content-Length: 0\r\n\
                     Connection: close\r\n\r\n"
                .into(),
        };
        stream.write_all(answer.as_bytes())
    }

    fn page(&self, request: &str) -> Option<String> {
        let mut lines = request.lines();
        let secret = lines
            .next()?
            .strip_prefix("GET /")?
            .strip_suffix(" HTTP/1.1")?;
        let host = lines.find_map(|line| {
            let (name, value) = line.split_once(':')?;
            name.eq_ignore_ascii_case("host").then_some(value.trim())
        })?;
        if host != self.host() {
            return None;
        }
        let site = self.pages.lock().unwrap().get(secret)?.clone();
        let body = format!(
            "<!doctype html>\n\
             <html lang=\"en\">\n\
             <meta charset=\"utf-8\">\n\
             <title>Blocked</title>\n\
             <h1>{site} is blocked</h1>\n\
             <p>Embargo is blocking this site.</p>\n"
        );
        Some(format!(
            "HTTP/1.1 200 OK\r\n\
             Content-Type: text/html; charset=utf-8\r\n\
             Content-Length: {}\r\n\
             Cache-Control: no-store\r\n\
             Referrer-Policy: no-referrer\r\n\
             X-Frame-Options: DENY\r\n\
             Content-Security-Policy: default-src 'none'\r\n\
             Connection: close\r\n\r\n{body}",
            body.len()
        ))
    }
}

/// The first line and the headers.
fn read(stream: &mut TcpStream) -> io::Result<String> {
    let end = Instant::now() + REQUEST_TIME;
    let mut request = Vec::new();
    let mut part = [0; 1024];
    while !request.windows(4).any(|bytes| bytes == b"\r\n\r\n") {
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() || request.len() >= REQUEST_SIZE {
            return Err(io::ErrorKind::InvalidData.into());
        }
        stream.set_read_timeout(Some(left))?;
        match stream.read(&mut part)? {
            0 => return Err(io::ErrorKind::UnexpectedEof.into()),
            count => request.extend(&part[..count]),
        }
    }
    String::from_utf8(request).map_err(|_| io::ErrorKind::InvalidData.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn send(page: &BlockPage, method: &str, address: &str, host: &str) -> String {
        let path = address.rsplit_once('/').unwrap().1;
        let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, page.port)).unwrap();
        write!(stream, "{method} /{path} HTTP/1.1\r\nHost: {host}\r\n\r\n").unwrap();
        let mut answer = String::new();
        stream.read_to_string(&mut answer).unwrap();
        answer
    }

    #[test]
    fn answers_only_its_own_page() {
        // Given
        let page = BlockPage::start().unwrap();
        let address = page.address_for("youtube.com");
        let own = page.host();
        let last = address.chars().last().unwrap();
        let wrong = address[..address.len() - 1].to_owned() + if last == '0' { "1" } else { "0" };
        let table = [
            (&address, own.as_str(), "200"),
            (&wrong, &own, "404"),
            (&address, "example.com", "404"),
        ];
        for (address, host, status) in table {
            // When
            let answer = send(&page, "GET", address, host);
            // Then
            assert_eq!(&answer[9..12], status, "{host}");
            assert!(!answer.contains("Access-Control-Allow-Origin"));
            let (_, body) = answer.split_once("\r\n\r\n").unwrap();
            assert_eq!(body.is_empty(), status == "404");
        }
    }
}

//! The page a browser shows in place of a blocked one.
//!
//! Each address holds a secret, so no other web page can guess it, and no
//! answer lets another site read it.

use std::collections::HashMap;
use std::fs::File;
use std::io::{self, Read, Write};
use std::mem;
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use crate::wake::Wake;
use crate::watcher::getuid;

/// What the server sends to a browser. `SECRET` in the HTML stands for the
/// secret of the page's own address.
pub struct PageFiles {
    pub html: &'static str,
    pub font: &'static [u8],
}

/// A page that a tab had.
#[derive(Clone)]
pub struct Swapped {
    /// The site on a list that covers the address.
    pub site: String,
    /// No log line and no error holds it.
    pub address: String,
}

/// Answers the block pages, from the server's own threads.
pub trait Page: Send + Sync + 'static {
    /// What the page shows now, as JSON.
    fn state(&self, page: &Swapped) -> String;
    /// Does what a person pressed, and gives the new state. None when it can't
    /// read `pressed`.
    fn act(&self, page: &Swapped, pressed: &str) -> Option<String>;
}

/// A tab from before a restart still asks at the old port, so each start takes
/// the same one. macOS hands out ports from 49152 on, so these stay free.
const FIRST_PORT: u16 = 41800;
const REQUEST_TIME: Duration = Duration::from_secs(2);
/// A tab gives back its address after a restart, and some are long.
const REQUEST_SIZE: usize = 64 * 1024;
/// A page that waits for news gets its state after this also without any, so
/// that no browser gives up on the request.
const NEWS_TIME: Duration = Duration::from_secs(30);

/// Serves the pages for as long as the process runs.
#[derive(Clone)]
pub(crate) struct BlockPage {
    port: u16,
    random: Arc<File>,
    /// The page behind each secret.
    pages: Arc<Mutex<HashMap<String, Served>>>,
    files: &'static PageFiles,
    page: Arc<dyn Page>,
    on_shown: Arc<OnShown>,
    news: Arc<Wake>,
}

/// Takes the address of the page that was painted, and when.
type OnShown = dyn Fn(String, Instant) + Send + Sync;

struct Served {
    instead_of: Swapped,
    shown: bool,
}

impl BlockPage {
    /// `on_shown` is called once per address, from the server's own threads.
    pub(crate) fn start(
        files: &'static PageFiles,
        page: impl Page,
        on_shown: impl Fn(String, Instant) + Send + Sync + 'static,
    ) -> io::Result<BlockPage> {
        // Each person who is logged in runs an Embargo of their own.
        let port = FIRST_PORT + (getuid() % 1000) as u16;
        // On any other port only the tabs from before a restart are lost.
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))
            .or_else(|_| TcpListener::bind((Ipv4Addr::LOCALHOST, 0)))?;
        let server = BlockPage {
            port: listener.local_addr()?.port(),
            random: Arc::new(File::open("/dev/urandom")?),
            pages: Arc::default(),
            files,
            page: Arc::new(page),
            on_shown: Arc::new(on_shown),
            news: Arc::default(),
        };
        let answering = server.clone();
        thread::Builder::new()
            .name("block page".into())
            .spawn(move || {
                for stream in listener.incoming().flatten() {
                    let server = answering.clone();
                    // A browser that gets no answer asks again.
                    let _ = thread::Builder::new()
                        .name("block page answer".into())
                        .spawn(move || server.answer(stream));
                }
            })?;
        Ok(server)
    }

    /// The pages that wait for it get their new state.
    pub(crate) fn news(&self) {
        self.news.news();
    }

    /// A new address for each swap.
    pub(crate) fn address_for(&self, instead_of: Swapped) -> String {
        let mut secret = [0; 16];
        (&*self.random)
            .read_exact(&mut secret)
            .expect("/dev/urandom always has bytes");
        let secret = format!("{:032x}", u128::from_ne_bytes(secret));
        let address = self.address(&secret);
        let served = Served {
            instead_of,
            shown: false,
        };
        self.pages.lock().unwrap().insert(secret, served);
        address
    }

    fn address(&self, secret: &str) -> String {
        format!("http://{}/{secret}", self.host())
    }

    fn host(&self) -> String {
        format!("{}:{}", Ipv4Addr::LOCALHOST, self.port)
    }

    fn answer(&self, mut stream: TcpStream) -> io::Result<()> {
        let (head, body) = read(&mut stream)?;
        let answer = self.reply(&head, &body).unwrap_or_else(|| {
            b"HTTP/1.1 404 Not Found\r\n\
              Content-Length: 0\r\n\
              Connection: close\r\n\r\n"
                .into()
        });
        stream.write_all(&answer)
    }

    fn reply(&self, head: &str, body: &str) -> Option<Vec<u8>> {
        let line = head.lines().next()?;
        let (method, path) = line.strip_suffix(" HTTP/1.1")?.split_once(' ')?;
        if header(head, "host")? != self.host() {
            return None;
        }
        let path = path.strip_prefix('/')?;
        let (secret, what) = path.split_once('/').unwrap_or((path, ""));
        if secret.len() != 32 || !secret.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return None;
        }
        // A tab from before a restart needs these while its page isn't known.
        match (method, what) {
            ("GET", "") => return Some(self.html(secret)),
            ("GET", "font") => return Some(answer("Content-Type: font/ttf", self.files.font)),
            ("PUT", "") => return self.take_back(secret, body),
            _ => {}
        }
        let instead_of = self.pages.lock().unwrap().get(secret)?.instead_of.clone();
        match (method, what) {
            ("GET", "behind") => Some(behind(&instead_of)),
            ("GET", "state") => self.state(|page| Some(page.state(&instead_of))),
            ("POST", "act") => {
                let state = self.state(|page| page.act(&instead_of, body));
                Some(state.unwrap_or_else(bad_request))
            }
            ("GET", "open") => open(&instead_of.address),
            ("POST", "shown") => self.shown(secret),
            ("GET", what) => {
                let mut seen = what.strip_prefix("state/")?.parse().ok()?;
                self.news.sleep(&mut seen, Some(NEWS_TIME));
                self.state(|page| Some(page.state(&instead_of)))
            }
            _ => None,
        }
    }

    /// Learns a page from before a restart, from what [`behind`] told its tab.
    /// No other website can send this: a browser asks with OPTIONS first.
    fn take_back(&self, secret: &str, body: &str) -> Option<Vec<u8>> {
        let (site, address) = body.split_once('\n')?;
        let served = Served {
            instead_of: Swapped {
                site: site.into(),
                address: address.into(),
            },
            shown: false,
        };
        let mut pages = self.pages.lock().unwrap();
        pages.entry(secret.into()).or_insert(served);
        Some(no_content())
    }

    /// The page asks for `state/<News>` next. The count is from before the
    /// state, so no news between the two is lost.
    fn state(&self, state: impl FnOnce(&dyn Page) -> Option<String>) -> Option<Vec<u8>> {
        let news = self.news.count();
        let head = format!("Content-Type: application/json\r\nNews: {news}");
        Some(answer(&head, state(&*self.page)?.as_bytes()))
    }

    /// The page says that it is painted.
    fn shown(&self, secret: &str) -> Option<Vec<u8>> {
        let now = Instant::now();
        let before = {
            let mut pages = self.pages.lock().unwrap();
            mem::replace(&mut pages.get_mut(secret)?.shown, true)
        };
        if !before {
            (self.on_shown)(self.address(secret), now);
        }
        Some(no_content())
    }

    fn html(&self, secret: &str) -> Vec<u8> {
        let body = self.files.html.replace("SECRET", secret);
        let mut reply = format!(
            "HTTP/1.1 200 OK\r\n\
             Content-Type: text/html; charset=utf-8\r\n\
             Content-Length: {}\r\n\
             Cache-Control: no-store\r\n\
             Referrer-Policy: no-referrer\r\n\
             X-Frame-Options: DENY\r\n\
             Content-Security-Policy: default-src 'none'; \
             script-src 'nonce-{secret}'; style-src 'nonce-{secret}'; \
             font-src 'self'; img-src data:; connect-src 'self'\r\n\
             Connection: close\r\n\r\n",
            body.len()
        );
        reply.push_str(&body);
        reply.into()
    }
}

/// What the tab keeps, and gives back after a restart.
fn behind(page: &Swapped) -> Vec<u8> {
    let behind = format!("{}\n{}", page.site, page.address);
    answer("Content-Type: text/plain; charset=utf-8", behind.as_bytes())
}

fn bad_request() -> Vec<u8> {
    b"HTTP/1.1 400 Bad Request\r\n\
      Content-Length: 0\r\n\
      Connection: close\r\n\r\n"
        .into()
}

fn no_content() -> Vec<u8> {
    b"HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n".into()
}

/// `about` is the headers that say what the body is.
fn answer(about: &str, body: &[u8]) -> Vec<u8> {
    let head = format!(
        "HTTP/1.1 200 OK\r\n\
         {about}\r\n\
         Content-Length: {}\r\n\
         Cache-Control: no-store\r\n\
         Connection: close\r\n\r\n",
        body.len()
    );
    [head.as_bytes(), body].concat()
}

/// Sends the tab back to the page it had.
fn open(address: &str) -> Option<Vec<u8>> {
    // A line break would let the address write its own headers.
    if address.contains(char::is_control) {
        return None;
    }
    let reply = format!(
        "HTTP/1.1 302 Found\r\n\
         Location: {address}\r\n\
         Content-Length: 0\r\n\
         Cache-Control: no-store\r\n\
         Referrer-Policy: no-referrer\r\n\
         Connection: close\r\n\r\n"
    );
    Some(reply.into())
}

fn header<'a>(head: &'a str, name: &str) -> Option<&'a str> {
    head.lines().skip(1).find_map(|line| {
        let (known, value) = line.split_once(':')?;
        known.eq_ignore_ascii_case(name).then_some(value.trim())
    })
}

/// The first line with the headers, and the body.
fn read(stream: &mut TcpStream) -> io::Result<(String, String)> {
    let end = Instant::now() + REQUEST_TIME;
    let mut request = Vec::new();
    let mut part = [0; 1024];
    loop {
        if let Some((head, body)) = split(&request)? {
            return Ok((head, body));
        }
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
}

/// None while a part of the request is still on its way.
fn split(request: &[u8]) -> io::Result<Option<(String, String)>> {
    let Some(end) = request.windows(4).position(|bytes| bytes == b"\r\n\r\n") else {
        return Ok(None);
    };
    let text = |bytes: &[u8]| {
        String::from_utf8(bytes.into()).map_err(|_| io::Error::from(io::ErrorKind::InvalidData))
    };
    let (head, body) = (text(&request[..end])?, &request[end + 4..]);
    let length = match header(&head, "content-length") {
        Some(length) => length
            .parse()
            .map_err(|_| io::Error::from(io::ErrorKind::InvalidData))?,
        None => 0,
    };
    if body.len() < length {
        return Ok(None);
    }
    Ok(Some((head, text(&body[..length])?)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::{self, Sender};

    const FILES: PageFiles = PageFiles {
        html: "<html>",
        font: b"font",
    };
    const ADDRESS: &str = "https://youtube.com/watch?v=1";

    /// Method, path, address, host, status, and what is heard of it.
    type Row<'a> = (
        &'a str,
        &'a str,
        &'a String,
        &'a str,
        &'a str,
        Option<&'a str>,
    );

    /// Tells what it hears.
    struct Told(Sender<String>);

    impl Page for Told {
        fn state(&self, page: &Swapped) -> String {
            page.site.clone()
        }

        fn act(&self, page: &Swapped, pressed: &str) -> Option<String> {
            if pressed != "press" {
                return None;
            }
            self.0.send(pressed.into()).unwrap();
            Some(page.site.clone())
        }
    }

    fn send(page: &BlockPage, method: &str, address: &str, host: &str, body: &str) -> String {
        let path = address.splitn(4, '/').nth(3).unwrap();
        let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, page.port)).unwrap();
        let length = body.len();
        write!(
            stream,
            "{method} /{path} HTTP/1.1\r\nHost: {host}\r\nContent-Length: {length}\r\n\r\n{body}"
        )
        .unwrap();
        let mut answer = String::new();
        stream.read_to_string(&mut answer).unwrap();
        answer
    }

    #[test]
    fn answers_only_its_own_page() {
        // Given
        let (sender, heard) = mpsc::channel();
        let told = Told(sender.clone());
        let page = BlockPage::start(&FILES, told, move |address, _| {
            sender.send(address).unwrap()
        });
        let page = page.unwrap();
        let [one, two, three] = [(); 3].map(|()| {
            page.address_for(Swapped {
                site: "youtube.com".into(),
                address: ADDRESS.into(),
            })
        });
        let own = page.host();
        let last = one.chars().last().unwrap();
        let wrong = one[..one.len() - 1].to_owned() + if last == '0' { "1" } else { "0" };
        let short = one[..one.len() - 1].to_owned();
        let table: [Row; 22] = [
            ("GET", "", &one, &own, "200", None),
            // A tab that loads again after a restart isn't known yet.
            ("GET", "", &wrong, &own, "200", None),
            ("GET", "", &short, &own, "404", None),
            ("GET", "/behind", &wrong, &own, "404", None),
            // A browser asks this before it sends PUT for another website.
            ("OPTIONS", "", &wrong, &own, "404", None),
            ("PUT", "", &wrong, "example.com", "404", None),
            ("GET", "", &one, "example.com", "404", None),
            ("POST", "/shown", &wrong, &own, "404", None),
            ("POST", "/shown", &one, "example.com", "404", None),
            // Out of the order the addresses were given in.
            ("POST", "/shown", &two, &own, "204", Some(&two)),
            ("POST", "/shown", &one, &own, "204", Some(&one)),
            ("POST", "/shown", &three, &own, "204", Some(&three)),
            ("POST", "/shown", &two, &own, "204", None),
            ("POST", "/shown", &one, &own, "204", None),
            ("POST", "/act", &one, &own, "200", Some("press")),
            ("POST", "/act", &wrong, &own, "404", None),
            ("POST", "/act", &one, "example.com", "404", None),
            // A link on another page can only ask with GET.
            ("GET", "/act", &one, &own, "404", None),
            ("GET", "/open", &one, &own, "302", None),
            ("GET", "/open", &wrong, &own, "404", None),
            ("GET", "/open", &one, "example.com", "404", None),
            ("GET", "/state", &one, "example.com", "404", None),
        ];
        let unreadable: Row = ("POST", "/act", &one, &own, "400", None);
        let table = table.map(|row| (row, "press"));
        for (row, body) in table.into_iter().chain([(unreadable, "other")]) {
            let (method, path, address, host, status, event) = row;
            // When
            let answer = send(&page, method, &format!("{address}{path}"), host, body);
            // Then
            assert_eq!(&answer[9..12], status, "{method} {path} {host}");
            assert!(!answer.contains("Access-Control-Allow-Origin"));
            let (head, body) = answer.split_once("\r\n\r\n").unwrap();
            assert_eq!(body.is_empty(), status != "200");
            let sent_to = header(head, "location");
            assert_eq!(sent_to, (status == "302").then_some(ADDRESS));
            let heard = heard.try_iter().next();
            assert_eq!(heard.as_deref(), event, "{method} {path} {host}");
        }
    }

    #[test]
    fn knows_a_tab_from_before_a_restart() {
        // Given
        let (sender, _heard) = mpsc::channel();
        let [before, after] =
            [(); 2].map(|()| BlockPage::start(&FILES, Told(sender.clone()), |_, _| {}).unwrap());
        let long = ADDRESS.to_owned() + &"1".repeat(10_000);
        let address = before.address_for(Swapped {
            site: "youtube.com".into(),
            address: long.clone(),
        });
        // When
        let told = send(
            &before,
            "GET",
            &format!("{address}/behind"),
            &before.host(),
            "",
        );
        let (_, behind) = told.split_once("\r\n\r\n").unwrap();
        send(&after, "PUT", &address, &after.host(), behind);
        let answer = send(&after, "GET", &format!("{address}/open"), &after.host(), "");
        // Then
        assert_eq!(header(&answer, "location"), Some(&*long));
    }

    #[test]
    fn answers_at_once_when_there_was_news() {
        // Given
        let (sender, _heard) = mpsc::channel();
        let page = BlockPage::start(&FILES, Told(sender), |_, _| ()).unwrap();
        let address = page.address_for(Swapped {
            site: "youtube.com".into(),
            address: ADDRESS.into(),
        });
        let ask = move |page: &BlockPage, path: &str| {
            let answer = send(page, "GET", &format!("{address}/{path}"), &page.host(), "");
            assert_eq!(&answer[9..12], "200", "{path}");
            let news = header(&answer, "news").expect("each state says its news");
            news.parse::<u64>().unwrap()
        };
        let before = ask(&page, "state");

        // When
        page.news();
        let (tell, told) = mpsc::channel();
        thread::spawn(move || tell.send(ask(&page, &format!("state/{before}"))));

        // Then
        let after = told.recv_timeout(Duration::from_secs(5));
        assert_eq!(after, Ok(before + 1));
    }
}

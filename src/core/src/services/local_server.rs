use std::io::Write;
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, RwLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use serde_json::Value;

use super::connection_slot::ConnectionSlot;
use super::deadline_reader::DeadlineReader;
use super::http_request::HttpRequest;
use super::request_error::RequestError;
use crate::{AnswerBuilder, Catalog, ServerError, StatusBook};

const MAX_CONNECTIONS: usize = 16;
const ACCEPT_POLL: Duration = Duration::from_millis(20);
const READ_TIMEOUT: Duration = Duration::from_secs(5);

type Shared = Arc<RwLock<Arc<Catalog>>>;

/// The loopback HTTP server that answers the Servers tab calls from the current catalog.
pub struct LocalServer {
    addr: SocketAddr,
    catalog: Shared,
    statuses: StatusBook,
    stop: Arc<AtomicBool>,
    failed: Arc<AtomicU64>,
    accept: Option<JoinHandle<()>>,
}

/// What a connection thread needs, cloned out of the server.
#[derive(Clone)]
struct Context {
    catalog: Shared,
    statuses: StatusBook,
    images: Arc<PathBuf>,
    fetched: Arc<PathBuf>,
    failed: Arc<AtomicU64>,
    timeout: Duration,
}

impl LocalServer {
    /// Serves player images from `images` and images fetched for server details from `fetched`.
    pub fn start(images: PathBuf, fetched: PathBuf) -> Result<Self, ServerError> {
        Self::start_with_timeout(images, fetched, READ_TIMEOUT)
    }

    /// `start` with a chosen read and write timeout.
    pub fn start_with_timeout(images: PathBuf, fetched: PathBuf, timeout: Duration) -> Result<Self, ServerError> {
        let listener = TcpListener::bind(("127.0.0.1", 0)).map_err(ServerError::Bind)?;
        listener.set_nonblocking(true).map_err(ServerError::Bind)?;
        let addr = listener.local_addr().map_err(ServerError::Bind)?;
        let base = format!("http://127.0.0.1:{}", addr.port());
        let catalog: Shared = Arc::new(RwLock::new(Arc::new(Catalog::new(Vec::new(), base))));
        let stop = Arc::new(AtomicBool::new(false));
        let failed = Arc::new(AtomicU64::new(0));
        let statuses = StatusBook::new();
        let context = Context {
            catalog: Arc::clone(&catalog),
            statuses: statuses.clone(),
            images: Arc::new(images),
            fetched: Arc::new(fetched),
            failed: Arc::clone(&failed),
            timeout,
        };
        let accept_stop = Arc::clone(&stop);
        let accept = std::thread::Builder::new()
            .name("servers-accept".into())
            .spawn(move || Self::accept_loop(listener, accept_stop, context))
            .map_err(ServerError::Thread)?;
        Ok(Self { addr, catalog, statuses, stop, failed, accept: Some(accept) })
    }

    pub fn base(&self) -> String {
        format!("http://127.0.0.1:{}", self.addr.port())
    }

    /// Swaps the catalog; the next request sees the new one.
    pub fn replace(&self, catalog: Catalog) {
        let next = Arc::new(catalog);
        match self.catalog.write() {
            Ok(mut guard) => *guard = next,
            Err(poisoned) => *poisoned.into_inner() = next,
        }
    }

    /// The book of server statuses the answers read; a status recorded in it shows in the next answer.
    pub fn statuses(&self) -> StatusBook {
        self.statuses.clone()
    }

    /// Requests that were dropped or failed at the connection level.
    pub fn failed_requests(&self) -> u64 {
        self.failed.load(Ordering::Relaxed)
    }

    fn accept_loop(listener: TcpListener, stop: Arc<AtomicBool>, context: Context) {
        let active = Arc::new(AtomicUsize::new(0));
        while !stop.load(Ordering::Acquire) {
            let stream = match listener.accept() {
                Ok((stream, _)) => stream,
                Err(_) => {
                    std::thread::sleep(ACCEPT_POLL);
                    continue;
                }
            };
            let accepted = Instant::now();
            // A socket from a non-blocking listener may be non-blocking itself
            if stream.set_nonblocking(false).is_err() {
                continue;
            }
            let Some(slot) = ConnectionSlot::take(&active, MAX_CONNECTIONS) else {
                context.failed.fetch_add(1, Ordering::Relaxed);
                let _ = stream.shutdown(Shutdown::Both);
                continue;
            };
            let conn = context.clone();
            let spawned = std::thread::Builder::new().name("servers-conn".into()).spawn(move || {
                let _slot = slot;
                Self::serve(stream, &conn, accepted);
            });
            if spawned.is_err() {
                context.failed.fetch_add(1, Ordering::Relaxed);
            }
        }
    }

    fn serve(mut stream: TcpStream, context: &Context, accepted: Instant) {
        let _ = stream.set_write_timeout(Some(context.timeout));
        let response = match HttpRequest::read(&mut DeadlineReader::new(&mut stream, accepted + context.timeout)) {
            Ok(request) => Self::route(&request, context),
            Err(RequestError::Malformed) => Self::status_only(400, "Bad Request"),
            Err(RequestError::Dropped) => {
                context.failed.fetch_add(1, Ordering::Relaxed);
                return;
            }
        };
        if stream.write_all(&response).and_then(|_| stream.flush()).is_err() {
            context.failed.fetch_add(1, Ordering::Relaxed);
        }
        let _ = stream.shutdown(Shutdown::Both);
    }

    fn snapshot(context: &Context) -> Arc<Catalog> {
        match context.catalog.read() {
            Ok(guard) => Arc::clone(&guard),
            Err(poisoned) => Arc::clone(&poisoned.into_inner()),
        }
    }

    fn route(request: &HttpRequest, context: &Context) -> Vec<u8> {
        if let Some(name) = request.path.strip_prefix("/img/") {
            return Self::image(name, &context.images);
        }
        if let Some(name) = request.path.strip_prefix("/fetched/") {
            return Self::image(name, &context.fetched);
        }
        let path = request.path.to_ascii_lowercase();
        let catalog = Self::snapshot(context).with_statuses(&context.statuses);
        let answers = AnswerBuilder::new(&catalog);
        if path.starts_with("/api/v2.0/discovery/blob/client") {
            Self::json(answers.blob())
        } else if path.starts_with("/api/v1.0/layout/servertab") {
            Self::json(answers.layout())
        } else if path.starts_with("/api/v1.0/layout/mainmenu") {
            Self::json(answers.main_menu())
        } else if let Some(segment) = path.strip_prefix("/api/v1.0/layout/").filter(|rest| rest.starts_with("mcd_")) {
            AnswerBuilder::detail_page_experience(segment)
                .and_then(|id| answers.detail_page(id))
                .map_or_else(|| Self::status_only(404, "Not Found"), Self::json)
        } else if path.starts_with("/api/v1.0/layout/fabs") {
            let values = request.query_values();
            let ids: Vec<&str> = values.iter().map(String::as_str).collect();
            Self::json(answers.fabs(&ids))
        } else if path.starts_with("/api/v2.0/dataquery/playercounts") {
            Self::json(answers.player_counts())
        } else if path.starts_with("/api/v2.0/join/experience") {
            match serde_json::from_slice::<Value>(&request.body) {
                Err(_) => Self::status_only(400, "Bad Request"),
                Ok(body) => body["experienceId"]
                    .as_str()
                    .and_then(|id| answers.join(id))
                    .map_or_else(|| Self::status_only(404, "Not Found"), Self::json),
            }
        } else {
            Self::status_only(404, "Not Found")
        }
    }

    fn image(raw_name: &str, folder: &Path) -> Vec<u8> {
        let not_found = || Self::status_only(404, "Not Found");
        let Some(name) = HttpRequest::decode(raw_name) else { return not_found() };
        let Some(content_type) = Self::image_type(&name) else { return not_found() };
        match std::fs::read(folder.join(&name)) {
            Ok(bytes) => Self::response(200, "OK", content_type, &bytes),
            Err(_) => not_found(),
        }
    }

    /// The content type of a plain, safe file name; `None` for anything else.
    fn image_type(name: &str) -> Option<&'static str> {
        if name.is_empty()
            || name.contains("..")
            || name.ends_with(['.', ' '])
            || name.chars().any(|c| c == '/' || c == '\\' || c == ':' || c.is_control())
        {
            return None;
        }
        let stem = name.split('.').next().unwrap_or("").trim_end().to_ascii_uppercase();
        let digit =
            |prefix: &str| stem.strip_prefix(prefix).is_some_and(|rest| matches!(rest.as_bytes(), [b'1'..=b'9']));
        if matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL") || digit("COM") || digit("LPT") {
            return None;
        }
        let (_, extension) = name.rsplit_once('.')?;
        match extension.to_ascii_lowercase().as_str() {
            "png" => Some("image/png"),
            "jpg" | "jpeg" => Some("image/jpeg"),
            _ => None,
        }
    }

    fn json(value: Value) -> Vec<u8> {
        Self::response(200, "OK", "application/json", value.to_string().as_bytes())
    }

    fn status_only(code: u16, reason: &str) -> Vec<u8> {
        Self::response(code, reason, "text/plain", reason.as_bytes())
    }

    fn response(code: u16, reason: &str, content_type: &str, body: &[u8]) -> Vec<u8> {
        let mut out = format!(
            "HTTP/1.1 {code} {reason}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        )
        .into_bytes();
        out.extend_from_slice(body);
        out
    }
}

impl Drop for LocalServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(handle) = self.accept.take() {
            let _ = handle.join();
        }
    }
}

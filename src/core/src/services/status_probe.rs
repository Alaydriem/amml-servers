use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::time::Duration;

use rustls::pki_types::ServerName;
use rustls::{ClientConfig, ClientConnection, RootCertStore, StreamOwned};
use serde_json::Value;

use crate::ServerStatus;

const MAX_ANSWER: u64 = 16 * 1024;

/// Asks a server for its status with `GET /v1/join`, the call the game makes before it lists a server: over
/// https first, then over plain http, the order the game uses.
#[derive(Debug, Clone)]
pub struct StatusProbe {
    timeout: Duration,
    tls: Option<Arc<ClientConfig>>,
}

impl StatusProbe {
    /// `timeout` bounds the connect, and each read and write.
    pub fn new(timeout: Duration) -> Self {
        let roots = RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() };
        // ring builds with no extra tools; the status answer is public, so post-quantum key exchange adds nothing
        #[allow(deprecated)]
        let provider = rustls::crypto::ring::default_provider();
        let tls = ClientConfig::builder_with_provider(Arc::new(provider))
            .with_safe_default_protocol_versions()
            .ok()
            .map(|builder| Arc::new(builder.with_root_certificates(roots).with_no_client_auth()));
        Self { timeout, tls }
    }

    pub fn fetch(&self, host: &str, port: u16) -> Option<ServerStatus> {
        let address = (host, port).to_socket_addrs().ok()?.next()?;
        self.https(address, host, port).or_else(|| self.http(address, host, port))
    }

    fn https(&self, address: SocketAddr, host: &str, port: u16) -> Option<ServerStatus> {
        let tls = Arc::clone(self.tls.as_ref()?);
        let name = ServerName::try_from(host.to_string()).ok()?;
        let connection = ClientConnection::new(tls, name).ok()?;
        let mut stream = StreamOwned::new(connection, self.connect(address)?);
        Self::exchange(&mut stream, host, port)
    }

    fn http(&self, address: SocketAddr, host: &str, port: u16) -> Option<ServerStatus> {
        let mut stream = self.connect(address)?;
        Self::exchange(&mut stream, host, port)
    }

    fn connect(&self, address: SocketAddr) -> Option<TcpStream> {
        let stream = TcpStream::connect_timeout(&address, self.timeout).ok()?;
        stream.set_read_timeout(Some(self.timeout)).ok()?;
        stream.set_write_timeout(Some(self.timeout)).ok()?;
        Some(stream)
    }

    fn exchange<S: Read + Write>(stream: &mut S, host: &str, port: u16) -> Option<ServerStatus> {
        // HTTP/1.0 keeps the answer unchunked and closed at the end
        let request = format!("GET /v1/join HTTP/1.0\r\nHost: {host}:{port}\r\nAccept: application/json\r\n\r\n");
        stream.write_all(request.as_bytes()).ok()?;
        stream.flush().ok()?;
        let mut answer = Vec::new();
        // A server that closes without a TLS close_notify ends the read with an error after the whole answer
        let _ = stream.take(MAX_ANSWER).read_to_end(&mut answer);
        Self::parse(&answer)
    }

    fn parse(answer: &[u8]) -> Option<ServerStatus> {
        let split = answer.windows(4).position(|w| w == b"\r\n\r\n")?;
        let head = std::str::from_utf8(&answer[..split]).ok()?;
        let code = head.split(' ').nth(1)?;
        if code != "200" {
            return None;
        }
        let body: Value = serde_json::from_slice(&answer[split + 4..]).ok()?;
        let count = |key: &str| body[key].as_u64().and_then(|n| u32::try_from(n).ok()).unwrap_or(0);
        Some(ServerStatus {
            name: body["name"].as_str()?.trim().to_string(),
            version: body["version"].as_str().unwrap_or("").to_string(),
            players: count("players"),
            max_players: count("maxPlayers"),
        })
    }
}

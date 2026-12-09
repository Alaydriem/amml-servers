use std::io::Read;

use super::request_error::RequestError;

/// One parsed HTTP/1.1 request: path, raw query and body.
#[derive(Debug)]
pub struct HttpRequest {
    pub path: String,
    pub query: String,
    pub body: Vec<u8>,
}

impl HttpRequest {
    /// The largest request, head and body together.
    pub const LIMIT: usize = 64 * 1024;

    pub fn read(stream: &mut impl Read) -> Result<Self, RequestError> {
        let mut data: Vec<u8> = Vec::new();
        let mut chunk = [0u8; 4096];
        let head_end = loop {
            if let Some(at) = data.windows(4).position(|w| w == b"\r\n\r\n") {
                break at;
            }
            if data.len() > Self::LIMIT {
                return Err(RequestError::Dropped);
            }
            let n = stream.read(&mut chunk).map_err(|_| RequestError::Dropped)?;
            if n == 0 {
                return Err(RequestError::Malformed);
            }
            data.extend_from_slice(&chunk[..n]);
        };
        if head_end + 4 > Self::LIMIT {
            return Err(RequestError::Dropped);
        }
        let head = std::str::from_utf8(&data[..head_end]).map_err(|_| RequestError::Malformed)?;
        let mut lines = head.split("\r\n");
        let request_line = lines.next().ok_or(RequestError::Malformed)?;
        let mut parts = request_line.split(' ');
        let (method, target, version) = match (parts.next(), parts.next(), parts.next(), parts.next()) {
            (Some(m), Some(t), Some(v), None) => (m, t, v),
            _ => return Err(RequestError::Malformed),
        };
        if method.is_empty() || !method.bytes().all(|b| b.is_ascii_alphabetic()) {
            return Err(RequestError::Malformed);
        }
        if !version.starts_with("HTTP/1.") || !target.starts_with('/') {
            return Err(RequestError::Malformed);
        }
        let mut length = 0usize;
        for line in lines {
            let (name, value) = line.split_once(':').ok_or(RequestError::Malformed)?;
            if name.is_empty() || name.contains(' ') {
                return Err(RequestError::Malformed);
            }
            if name.eq_ignore_ascii_case("content-length") {
                length = value.trim().parse().map_err(|_| RequestError::Malformed)?;
            }
        }
        if length > Self::LIMIT || head_end + 4 + length > Self::LIMIT {
            return Err(RequestError::Dropped);
        }
        let mut body = data[head_end + 4..].to_vec();
        while body.len() < length {
            let n = stream.read(&mut chunk).map_err(|_| RequestError::Dropped)?;
            if n == 0 {
                return Err(RequestError::Malformed);
            }
            body.extend_from_slice(&chunk[..n]);
        }
        body.truncate(length);
        let (path, query) = target.split_once('?').unwrap_or((target, ""));
        Ok(Self { path: path.to_string(), query: query.to_string(), body })
    }

    /// Decodes `%XX` escapes; `None` when an escape is broken or the result is not UTF-8.
    pub fn decode(text: &str) -> Option<String> {
        let bytes = text.as_bytes();
        let mut out = Vec::with_capacity(bytes.len());
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'%' {
                let hex = text.get(i + 1..i + 3)?;
                out.push(u8::from_str_radix(hex, 16).ok()?);
                i += 3;
            } else {
                out.push(bytes[i]);
                i += 1;
            }
        }
        String::from_utf8(out).ok()
    }

    /// Every query value, split on commas, decoded; a pair with no `=` counts as a value.
    pub fn query_values(&self) -> Vec<String> {
        let mut values = Vec::new();
        for pair in self.query.split('&') {
            let raw = pair.split_once('=').map_or(pair, |(_, v)| v);
            let Some(decoded) = Self::decode(raw) else { continue };
            for part in decoded.split(',') {
                let part = part.trim();
                if !part.is_empty() {
                    values.push(part.to_string());
                }
            }
        }
        values
    }
}

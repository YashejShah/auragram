//  auragram - Telegram MTProto API Client Library for Rust
//  Copyright (C) 2026-present irisXDR <https://github.com/irisXDR>
//
//  This file is part of auragram.
//
//  auragram is free software: you can redistribute it and/or modify
//  it under the terms of the GNU Affero General Public License v3.0 as published
//  by the Free Software Foundation, either version 3 of the License, or
//  (at your option) any later version.
//
//  auragram is distributed in the hope that it will be useful,
//  but WITHOUT ANY WARRANTY; without even the implied warranty of
//  MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
//  GNU Affero General Public License v3.0 for more details.
//
//  auragram is inspired from Pyroblack <https://github.com/eymarv/pyroblack>
//
//  You should have received a copy of the GNU Affero General Public License v3.0
//  along with auragram.  If not, see <http://www.gnu.org/licenses/>.

use base64::Engine;
use thiserror::Error;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};

pub const MAX_FRAME_SIZE: usize = 64 * 1024 * 1024;

#[derive(Clone, PartialEq, Eq)]
pub enum ProxyConfig {
    Socks5 {
        host: String,
        port: u16,
        username: Option<String>,
        password: Option<String>,
    },
    Http {
        host: String,
        port: u16,
        username: Option<String>,
        password: Option<String>,
    },
}

impl std::fmt::Debug for ProxyConfig {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let name = match self {
            Self::Socks5 { .. } => "Socks5",
            Self::Http { .. } => "Http",
        };
        let (host, port) = self.endpoint();
        formatter
            .debug_struct(name)
            .field("host", &host)
            .field("port", &port)
            .finish_non_exhaustive()
    }
}

impl ProxyConfig {
    fn endpoint(&self) -> (&str, u16) {
        match self {
            Self::Socks5 { host, port, .. } | Self::Http { host, port, .. } => (host, *port),
        }
    }

    fn credentials(&self) -> (Option<&str>, Option<&str>) {
        match self {
            Self::Socks5 {
                username, password, ..
            }
            | Self::Http {
                username, password, ..
            } => (username.as_deref(), password.as_deref()),
        }
    }
}

fn invalid_proxy(message: impl Into<String>) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::InvalidData, message.into())
}

fn abridged_header(size: usize) -> Result<([u8; 4], usize), TransportError> {
    if size == 0 || size % 4 != 0 || size > MAX_FRAME_SIZE - 4 {
        return Err(TransportError::InvalidFrameSize(size as i64));
    }
    let length = size / 4;
    if length <= 126 {
        Ok(([length as u8, 0, 0, 0], 1))
    } else {
        let bytes = (length as u32).to_le_bytes();
        Ok(([0x7f, bytes[0], bytes[1], bytes[2]], 4))
    }
}

/// Upper bound for opening a connection, including any proxy handshake.
/// Without it a silently dropped SYN leaves the caller waiting for the
/// operating system's own timeout, which can be minutes.
pub const CONNECT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);

async fn within<T>(
    limit: std::time::Duration,
    attempt: impl Future<Output = std::io::Result<T>>,
) -> std::io::Result<T> {
    match tokio::time::timeout(limit, attempt).await {
        Ok(result) => result,
        Err(_) => Err(std::io::Error::new(
            std::io::ErrorKind::TimedOut,
            "connection attempt timed out",
        )),
    }
}

/// Number of bytes a preframed buffer reserves in front of its payload.
pub(crate) const PREFRAME_RESERVED: usize = 4;

/// Place the Abridged header directly in front of the payload of a preframed
/// buffer and return the offset where the wire frame starts. A one-byte
/// header sits in the last reserved byte; the four-byte form fills them all.
pub(crate) fn abridged_prefix_in_place(frame: &mut [u8]) -> Result<usize, TransportError> {
    let Some(payload_len) = frame.len().checked_sub(PREFRAME_RESERVED) else {
        return Err(TransportError::InvalidFrameSize(frame.len() as i64));
    };
    let (header, header_len) = abridged_header(payload_len)?;
    let start = PREFRAME_RESERVED - header_len;
    frame[start..PREFRAME_RESERVED].copy_from_slice(&header[..header_len]);
    Ok(start)
}

async fn connect_proxy_stream(
    proxy: &ProxyConfig,
    target_host: &str,
    target_port: u16,
) -> Result<TcpStream, std::io::Error> {
    let (proxy_host, proxy_port) = proxy.endpoint();
    let mut stream = TcpStream::connect((proxy_host, proxy_port)).await?;
    match proxy {
        ProxyConfig::Socks5 { .. } => {
            let (username, password) = proxy.credentials();
            let use_auth = username.is_some();
            stream
                .write_all(
                    &[0x05, if use_auth { 2 } else { 1 }, 0x00, 0x02]
                        [..if use_auth { 4 } else { 3 }],
                )
                .await?;
            let mut choice = [0u8; 2];
            stream.read_exact(&mut choice).await?;
            if choice[0] != 0x05 {
                return Err(invalid_proxy("invalid SOCKS5 proxy response"));
            }
            match choice[1] {
                0x00 => {}
                0x02 if use_auth => {
                    let username = username.unwrap_or_default().as_bytes();
                    let password = password.unwrap_or_default().as_bytes();
                    if username.len() > 255 || password.len() > 255 {
                        return Err(invalid_proxy("SOCKS5 credentials are too long"));
                    }
                    let mut packet = Vec::with_capacity(username.len() + password.len() + 3);
                    packet.push(0x01);
                    packet.push(username.len() as u8);
                    packet.extend_from_slice(username);
                    packet.push(password.len() as u8);
                    packet.extend_from_slice(password);
                    stream.write_all(&packet).await?;
                    let mut auth_response = [0u8; 2];
                    stream.read_exact(&mut auth_response).await?;
                    if auth_response != [0x01, 0x00] {
                        return Err(invalid_proxy("SOCKS5 proxy authentication failed"));
                    }
                }
                method => {
                    return Err(invalid_proxy(format!(
                        "SOCKS5 proxy requires unsupported auth method {method}"
                    )));
                }
            }
            let mut request = vec![0x05, 0x01, 0x00];
            if let Ok(ip) = target_host.parse::<std::net::Ipv4Addr>() {
                request.push(0x01);
                request.extend_from_slice(&ip.octets());
            } else if let Ok(ip) = target_host.parse::<std::net::Ipv6Addr>() {
                request.push(0x04);
                request.extend_from_slice(&ip.octets());
            } else {
                let host = target_host.as_bytes();
                if host.len() > 255 {
                    return Err(invalid_proxy("SOCKS5 target hostname is too long"));
                }
                request.push(0x03);
                request.push(host.len() as u8);
                request.extend_from_slice(host);
            }
            request.extend_from_slice(&target_port.to_be_bytes());
            stream.write_all(&request).await?;
            let mut head = [0u8; 4];
            stream.read_exact(&mut head).await?;
            if head[0] != 0x05 || head[1] != 0x00 {
                return Err(invalid_proxy(format!(
                    "SOCKS5 connect failed with status {}",
                    head[1]
                )));
            }
            let remaining = match head[3] {
                0x01 => 4,
                0x03 => {
                    let mut len = [0u8; 1];
                    stream.read_exact(&mut len).await?;
                    len[0] as usize
                }
                0x04 => 16,
                _ => return Err(invalid_proxy("invalid SOCKS5 address type")),
            } + 2;
            let mut discard = vec![0u8; remaining];
            stream.read_exact(&mut discard).await?;
        }
        ProxyConfig::Http { .. } => {
            let (username, password) = proxy.credentials();
            let authority = format!("{target_host}:{target_port}");
            let mut request = format!(
                "CONNECT {authority} HTTP/1.1\r\nHost: {authority}\r\nProxy-Connection: keep-alive\r\n"
            );
            if let Some(username) = username {
                let credentials = base64::engine::general_purpose::STANDARD.encode(format!(
                    "{}:{}",
                    username,
                    password.unwrap_or_default()
                ));
                request.push_str(&format!("Proxy-Authorization: Basic {credentials}\r\n"));
            }
            request.push_str("\r\n");
            stream.write_all(request.as_bytes()).await?;
            let mut response = Vec::with_capacity(256);
            let mut byte = [0u8; 1];
            while !response.ends_with(b"\r\n\r\n") {
                stream.read_exact(&mut byte).await?;
                response.push(byte[0]);
                if response.len() > 8192 {
                    return Err(invalid_proxy("HTTP proxy response too large"));
                }
            }
            let status = response
                .split(|byte| *byte == b' ')
                .nth(1)
                .and_then(|code| std::str::from_utf8(code).ok())
                .and_then(|code| code.parse::<u16>().ok())
                .unwrap_or_default();
            if !(200..300).contains(&status) {
                return Err(invalid_proxy(format!(
                    "HTTP CONNECT failed with status {status}"
                )));
            }
        }
    }
    Ok(stream)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportMode {
    Abridged,
    Intermediate,
}

#[derive(Debug, Error)]
pub enum TransportError {
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error("invalid MTProto frame size {0}")]
    InvalidFrameSize(i64),
    #[error("connection closed")]
    Closed,
}

pub struct TcpTransport {
    reader: TcpTransportReader,
    writer: TcpTransportWriter,
}

pub struct TcpTransportReader {
    reader: OwnedReadHalf,
    mode: TransportMode,
}

pub struct TcpTransportWriter {
    writer: OwnedWriteHalf,
    mode: TransportMode,
}

impl TcpTransport {
    pub async fn connect(
        host: &str,
        port: u16,
        mode: TransportMode,
    ) -> Result<Self, TransportError> {
        Self::connect_optional_proxy(host, port, mode, None).await
    }

    pub async fn connect_with_proxy(
        host: &str,
        port: u16,
        mode: TransportMode,
        proxy: &ProxyConfig,
    ) -> Result<Self, TransportError> {
        Self::connect_optional_proxy(host, port, mode, Some(proxy)).await
    }

    async fn connect_optional_proxy(
        host: &str,
        port: u16,
        mode: TransportMode,
        proxy: Option<&ProxyConfig>,
    ) -> Result<Self, TransportError> {
        let stream = if let Some(proxy) = proxy {
            within(CONNECT_TIMEOUT, connect_proxy_stream(proxy, host, port)).await?
        } else {
            within(CONNECT_TIMEOUT, TcpStream::connect((host, port))).await?
        };
        stream.set_nodelay(true)?;
        let (reader, mut writer) = stream.into_split();
        match mode {
            TransportMode::Abridged => writer.write_all(&[0xef]).await?,
            TransportMode::Intermediate => writer.write_all(&[0xee, 0xee, 0xee, 0xee]).await?,
        }
        writer.flush().await?;
        Ok(Self {
            reader: TcpTransportReader { reader, mode },
            writer: TcpTransportWriter { writer, mode },
        })
    }

    pub fn into_split(self) -> (TcpTransportReader, TcpTransportWriter) {
        (self.reader, self.writer)
    }

    pub async fn send(&mut self, data: &[u8]) -> Result<(), TransportError> {
        self.writer.send(data).await
    }

    pub async fn recv(&mut self) -> Result<Vec<u8>, TransportError> {
        self.reader.recv().await
    }
}

impl TcpTransportWriter {
    pub async fn send(&mut self, data: &[u8]) -> Result<(), TransportError> {
        match self.mode {
            TransportMode::Abridged => {
                let (header, header_len) = abridged_header(data.len())?;
                self.writer.write_all(&header[..header_len]).await?;
                self.writer.write_all(data).await?;
                self.writer.flush().await?;
            }
            TransportMode::Intermediate => {
                if data.len() > MAX_FRAME_SIZE {
                    return Err(TransportError::InvalidFrameSize(data.len() as i64));
                }
                self.writer
                    .write_all(&(data.len() as i32).to_le_bytes())
                    .await?;
                self.writer.write_all(data).await?;
                self.writer.flush().await?;
            }
        }
        Ok(())
    }

    /// Write a frame whose transport header is already baked into the buffer
    /// (Intermediate mode with the length prefix at offset zero). This is the
    /// zero-copy fast path used by the session send pipeline.
    pub async fn send_preframed(&mut self, frame: &[u8]) -> Result<(), TransportError> {
        debug_assert!(self.mode == TransportMode::Intermediate);
        self.writer.write_all(frame).await?;
        self.writer.flush().await?;
        Ok(())
    }

    /// Write an Abridged frame from a buffer that keeps four spare bytes in
    /// front of the payload. The length header is written into that spare
    /// room so header and payload leave in one write. With `TCP_NODELAY` set,
    /// two separate writes would put the one-byte header in its own segment.
    pub async fn send_abridged_preframed(&mut self, frame: &mut [u8]) -> Result<(), TransportError> {
        debug_assert!(self.mode == TransportMode::Abridged);
        let start = abridged_prefix_in_place(frame)?;
        self.writer.write_all(&frame[start..]).await?;
        self.writer.flush().await?;
        Ok(())
    }

    pub fn mode(&self) -> TransportMode {
        self.mode.clone()
    }
}

impl TcpTransportReader {
    pub async fn recv(&mut self) -> Result<Vec<u8>, TransportError> {
        match self.mode {
            TransportMode::Abridged => {
                let mut first = [0u8; 1];
                self.read_exact_or_closed(&mut first).await?;
                let length = if first[0] == 0x7f {
                    let mut raw = [0u8; 3];
                    self.read_exact_or_closed(&mut raw).await?;
                    u32::from_le_bytes([raw[0], raw[1], raw[2], 0]) as usize
                } else {
                    first[0] as usize
                };
                let frame_size = length * 4;
                if frame_size > MAX_FRAME_SIZE {
                    return Err(TransportError::InvalidFrameSize(frame_size as i64));
                }
                let mut data = Vec::with_capacity(frame_size);
                self.read_full_or_closed(&mut data, frame_size).await?;
                Ok(data)
            }
            TransportMode::Intermediate => {
                let mut raw = [0u8; 4];
                self.read_exact_or_closed(&mut raw).await?;
                let frame_size = i32::from_le_bytes(raw) as i64;
                if !(0..=MAX_FRAME_SIZE as i64).contains(&frame_size) {
                    return Err(TransportError::InvalidFrameSize(frame_size));
                }
                let mut data = Vec::with_capacity(frame_size as usize);
                self.read_full_or_closed(&mut data, frame_size as usize)
                    .await?;
                Ok(data)
            }
        }
    }

    async fn read_exact_or_closed(&mut self, buf: &mut [u8]) -> Result<(), TransportError> {
        match self.reader.read_exact(buf).await {
            Ok(_) => Ok(()),
            Err(err) if err.kind() == std::io::ErrorKind::UnexpectedEof => {
                Err(TransportError::Closed)
            }
            Err(err) => Err(err.into()),
        }
    }

    /// Fill `buf` up to `target` bytes using its spare capacity. Unlike
    /// `vec![0; n]` + `read_exact`, this never memsets large frame buffers
    /// that the socket is about to overwrite anyway.
    async fn read_full_or_closed(
        &mut self,
        buf: &mut Vec<u8>,
        target: usize,
    ) -> Result<(), TransportError> {
        use tokio::io::AsyncReadExt as _;
        while buf.len() < target {
            match self.reader.read_buf(buf).await {
                Ok(0) => return Err(TransportError::Closed),
                Ok(_) => {}
                Err(err) if err.kind() == std::io::ErrorKind::UnexpectedEof => {
                    return Err(TransportError::Closed);
                }
                Err(err) => return Err(err.into()),
            }
        }
        Ok(())
    }
}

impl TcpTransportReader {
    /// Convert into the buffered frame reader used by the pipelined session
    /// dispatch loop.
    pub fn into_frame_reader(self) -> FrameReader {
        FrameReader::new(self.reader, self.mode)
    }
}

/// Cancellation-safe buffered frame reader. Bytes are pulled from the
/// socket with single `read_buf` calls into one growable buffer and complete
/// frames are split out of it without copying, so a reader task can race
/// fills against other work inside `select!` without ever losing partially
/// consumed frame bytes the way `read_exact` would.
pub struct FrameReader {
    reader: OwnedReadHalf,
    mode: TransportMode,
    buf: bytes::BytesMut,
}

impl FrameReader {
    pub fn new(reader: OwnedReadHalf, mode: TransportMode) -> Self {
        Self {
            reader,
            mode,
            buf: bytes::BytesMut::with_capacity(64 * 1024),
        }
    }

    /// Pull whatever the socket has ready right now into the buffer. This is
    /// a single read operation: dropping the future before completion cannot
    /// consume bytes, which is what makes it safe to use inside `select!`.
    pub async fn fill(&mut self) -> Result<usize, TransportError> {
        use tokio::io::AsyncReadExt as _;
        match self.reader.read_buf(&mut self.buf).await {
            Ok(0) => Err(TransportError::Closed),
            Ok(n) => Ok(n),
            Err(err) if err.kind() == std::io::ErrorKind::UnexpectedEof => {
                Err(TransportError::Closed)
            }
            Err(err) => Err(err.into()),
        }
    }

    fn frame_layout(&self) -> Option<Result<(usize, usize), TransportError>> {
        match self.mode {
            TransportMode::Intermediate => {
                if self.buf.len() < 4 {
                    return None;
                }
                let size = i32::from_le_bytes(self.buf[..4].try_into().unwrap()) as i64;
                if !(0..=MAX_FRAME_SIZE as i64).contains(&size) {
                    return Some(Err(TransportError::InvalidFrameSize(size)));
                }
                let total = 4 + size as usize;
                if self.buf.len() < total {
                    return None;
                }
                Some(Ok((4, size as usize)))
            }
            TransportMode::Abridged => {
                if self.buf.is_empty() {
                    return None;
                }
                let first = self.buf[0];
                let (header, units) = if first == 0x7f {
                    if self.buf.len() < 4 {
                        return None;
                    }
                    (
                        4,
                        u32::from_le_bytes([self.buf[1], self.buf[2], self.buf[3], 0]) as usize,
                    )
                } else {
                    (1, first as usize)
                };
                let size = units * 4;
                if size > MAX_FRAME_SIZE {
                    return Some(Err(TransportError::InvalidFrameSize(size as i64)));
                }
                let total = header + size;
                if self.buf.len() < total {
                    return None;
                }
                Some(Ok((header, size)))
            }
        }
    }

    /// Split out the next complete frame if enough bytes have arrived. The
    /// returned buffer is an independent mutable view disjoint from what
    /// stays behind, so decryption can run in place on it.
    pub fn try_extract(&mut self) -> Option<Result<bytes::BytesMut, TransportError>> {
        let layout = self.frame_layout();
        match layout {
            None => None,
            Some(Err(err)) => Some(Err(err)),
            Some(Ok((header, size))) => {
                use bytes::Buf as _;
                self.buf.advance(header);
                Some(Ok(self.buf.split_to(size)))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn credentials() -> (Option<String>, Option<String>) {
        (
            Some("fixture-user".to_string()),
            Some("fixture-password".to_string()),
        )
    }

    #[test]
    fn proxy_debug_redacts_credentials() {
        let (username, password) = credentials();
        let socks5 = ProxyConfig::Socks5 {
            host: "proxy.example".to_string(),
            port: 1080,
            username: username.clone(),
            password: password.clone(),
        };
        let http = ProxyConfig::Http {
            host: "proxy.example".to_string(),
            port: 8080,
            username,
            password,
        };
        for (proxy, port) in [(socks5, "1080"), (http, "8080")] {
            let debug = format!("{proxy:?}");
            assert!(debug.contains("proxy.example"));
            assert!(debug.contains(port));
            assert!(!debug.contains("fixture-user"));
            assert!(!debug.contains("fixture-password"));
        }
    }

    #[tokio::test]
    async fn connection_attempts_are_bounded_and_report_a_timeout() {
        let limit = std::time::Duration::from_millis(20);
        let stalled = within(limit, std::future::pending::<std::io::Result<()>>()).await;
        assert_eq!(
            stalled.expect_err("stalled attempt").kind(),
            std::io::ErrorKind::TimedOut
        );
        assert_eq!(within(limit, async { Ok(7) }).await.expect("ready attempt"), 7);
        let refused = within(limit, async {
            Err::<(), _>(std::io::Error::from(std::io::ErrorKind::ConnectionRefused))
        })
        .await;
        assert_eq!(
            refused.expect_err("refused attempt").kind(),
            std::io::ErrorKind::ConnectionRefused
        );
    }

    #[test]
    fn abridged_prefix_fills_the_reserved_bytes_for_both_header_forms() {
        let mut short = vec![0xaa; PREFRAME_RESERVED + 8];
        assert_eq!(abridged_prefix_in_place(&mut short).expect("short frame"), 3);
        assert_eq!(short[3], 2);
        assert!(short[4..].iter().all(|byte| *byte == 0xaa));

        let mut long = vec![0xaa; PREFRAME_RESERVED + 508];
        assert_eq!(abridged_prefix_in_place(&mut long).expect("long frame"), 0);
        assert_eq!(&long[..4], &[0x7f, 127, 0, 0]);
        assert!(long[4..].iter().all(|byte| *byte == 0xaa));

        // Too short to hold the reserve, an empty payload, and a payload that
        // is not a multiple of four bytes are all refused.
        for len in [3, PREFRAME_RESERVED, PREFRAME_RESERVED + 5] {
            assert!(matches!(
                abridged_prefix_in_place(&mut vec![0u8; len]),
                Err(TransportError::InvalidFrameSize(_))
            ));
        }
    }

    async fn abridged_pair() -> (TcpTransport, TcpStream) {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind loopback listener");
        let port = listener.local_addr().expect("listener address").port();
        let connect = tokio::spawn(async move {
            TcpTransport::connect("127.0.0.1", port, TransportMode::Abridged).await
        });
        let (socket, _) = listener.accept().await.expect("accept loopback connection");
        let transport = connect
            .await
            .expect("join loopback connect")
            .expect("connect loopback transport");
        (transport, socket)
    }

    #[tokio::test]
    async fn preframed_abridged_send_puts_the_same_bytes_on_the_wire() {
        for payload_len in [8usize, 504, 508, 4096] {
            let payload: Vec<u8> = (0..payload_len).map(|i| (i % 251) as u8).collect();
            let header_len = if payload_len / 4 <= 126 { 1 } else { 4 };
            let wire_len = 1 + header_len + payload_len;

            let (transport, mut plain_socket) = abridged_pair().await;
            let (_reader, mut writer) = transport.into_split();
            writer.send(&payload).await.expect("two-step send");
            let mut expected = vec![0u8; wire_len];
            plain_socket
                .read_exact(&mut expected)
                .await
                .expect("read two-step frame");

            let (transport, mut preframed_socket) = abridged_pair().await;
            let (_reader, mut writer) = transport.into_split();
            let mut frame = vec![0u8; PREFRAME_RESERVED];
            frame.extend_from_slice(&payload);
            writer
                .send_abridged_preframed(&mut frame)
                .await
                .expect("preframed send");
            let mut actual = vec![0u8; wire_len];
            preframed_socket
                .read_exact(&mut actual)
                .await
                .expect("read preframed frame");

            assert_eq!(actual, expected, "payload of {payload_len} bytes");
            assert_eq!(actual[0], 0xef);
        }
    }

    #[test]
    fn abridged_header_rejects_unsendable_local_frames() {
        for size in [0, 5, MAX_FRAME_SIZE] {
            assert!(matches!(
                abridged_header(size),
                Err(TransportError::InvalidFrameSize(_))
            ));
        }
    }

    #[test]
    fn abridged_header_encodes_short_extended_and_largest_lengths() {
        assert_eq!(
            abridged_header(504).expect("short header"),
            ([126, 0, 0, 0], 1)
        );
        assert_eq!(
            abridged_header(508).expect("extended header"),
            ([0x7f, 127, 0, 0], 4)
        );
        let largest = MAX_FRAME_SIZE - 4;
        assert_eq!(
            abridged_header(largest).expect("largest valid abridged frame"),
            ([0x7f, 0xff, 0xff, 0xff], 4)
        );
    }
}

use crate::http1::{self, DecodeProgress, Http1Decoder, Http1Request};
use crate::http2::{H2Connection, H2Error, H2Event};
use crate::pool::{OriginKey, PoolError, WireProtocol, WireRequest, WireResponse};
use std::io;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use uring_net::tls::{NegotiatedProtocol, TlsConfig, TlsError, TlsStream};

const READ_BUF_CAP: usize = 16 * 1024;

fn feed_all_ciphertext(
    tls: &mut TlsStream,
    mut remaining: &[u8],
    plaintext: &mut Vec<u8>,
) -> Result<(), PoolError> {
    while !remaining.is_empty() {
        let status = tls.feed_ciphertext(remaining).map_err(tls_error_to_pool)?;
        if status.bytes_consumed == 0 {
            let drained = tls
                .read_plaintext_into(plaintext)
                .map_err(tls_error_to_pool)?;
            if drained == 0 {
                return Err(PoolError::Io(io::Error::other(
                    "TLS ciphertext feed made no forward progress",
                )));
            }
            continue;
        }
        remaining = remaining
            .get(status.bytes_consumed..)
            .ok_or_else(|| PoolError::Io(io::Error::other("TLS consumed length out of bounds")))?;
    }
    Ok(())
}

pub struct WireConn<S> {
    stream: S,
    origin: OriginKey,
    tls: Option<TlsStream>,
    protocol: WireProtocol,
    h1: Http1Decoder,
    h2: Option<H2Connection>,
    read_buf: Vec<u8>,
    plain_buf: Vec<u8>,
    send_buf: Vec<u8>,
    tls_scratch: Vec<u8>,
    reusable: bool,
}

fn tls_error_to_pool(err: TlsError) -> PoolError {
    PoolError::Io(io::Error::other(err.to_string()))
}

async fn drain_tls_ciphertext<S>(
    tls: &mut TlsStream,
    stream: &mut S,
    scratch: &mut Vec<u8>,
) -> Result<(), PoolError>
where
    S: AsyncWrite + Unpin,
{
    if !tls.wants_write() {
        return Ok(());
    }
    scratch.clear();
    tls.drain_ciphertext_into(scratch)
        .map_err(tls_error_to_pool)?;
    if !scratch.is_empty() {
        stream.write_all(scratch).await?;
        stream.flush().await?;
    }
    Ok(())
}

impl<S> WireConn<S>
where
    S: AsyncRead + AsyncWrite + Unpin + Send,
{
    pub async fn plaintext(stream: S, origin: OriginKey) -> Result<Self, PoolError> {
        Ok(Self {
            stream,
            origin,
            tls: None,
            protocol: WireProtocol::Http11,
            h1: Http1Decoder::new(),
            h2: None,
            read_buf: vec![0_u8; READ_BUF_CAP],
            plain_buf: Vec::new(),
            send_buf: Vec::new(),
            tls_scratch: Vec::new(),
            reusable: true,
        })
    }

    pub async fn handshake(
        mut stream: S,
        origin: OriginKey,
        tls: &TlsConfig,
    ) -> Result<Self, PoolError> {
        let mut tls_stream = tls.connect(&origin.host).map_err(tls_error_to_pool)?;
        let mut read_buf = vec![0_u8; READ_BUF_CAP];
        let mut tls_scratch: Vec<u8> = Vec::new();
        let mut plain_buf = Vec::new();
        loop {
            drain_tls_ciphertext(&mut tls_stream, &mut stream, &mut tls_scratch).await?;
            if !tls_stream.is_handshaking() {
                break;
            }
            let read = stream.read(&mut read_buf).await?;
            if read == 0 {
                return Err(PoolError::ConnectionClosed);
            }
            let Some(chunk) = read_buf.get(..read) else {
                return Err(PoolError::Io(io::Error::other(
                    "read buffer shorter than reported read size",
                )));
            };
            feed_all_ciphertext(&mut tls_stream, chunk, &mut plain_buf)?;
        }
        let protocol = match tls_stream.negotiated_protocol() {
            Some(NegotiatedProtocol::Http2) => WireProtocol::Http2,
            _ => WireProtocol::Http11,
        };
        let mut conn = Self {
            stream,
            origin,
            tls: Some(tls_stream),
            protocol,
            h1: Http1Decoder::new(),
            h2: None,
            read_buf,
            plain_buf,
            send_buf: Vec::new(),
            tls_scratch,
            reusable: true,
        };
        if let Some(tls) = conn.tls.as_mut() {
            tls.read_plaintext_into(&mut conn.plain_buf)
                .map_err(tls_error_to_pool)?;
        }
        if protocol == WireProtocol::Http2 {
            let mut h2 = H2Connection::new();
            h2.init_client_preface()?;
            conn.h2 = Some(h2);
            conn.flush_pending_h2().await?;
        }
        Ok(conn)
    }

    pub fn protocol(&self) -> WireProtocol {
        self.protocol
    }

    pub fn is_reusable(&self) -> bool {
        self.reusable
    }

    pub async fn round_trip(&mut self, request: &WireRequest) -> Result<WireResponse, PoolError> {
        match self.protocol {
            WireProtocol::Http11 => self.round_trip_http1(request).await,
            WireProtocol::Http2 => self.round_trip_http2(request).await,
        }
    }

    async fn round_trip_http1(&mut self, request: &WireRequest) -> Result<WireResponse, PoolError> {
        if !self.reusable {
            return Err(PoolError::ConnectionClosed);
        }
        let authority = self.origin.authority();
        let header_refs: Vec<(&str, &str)> = request
            .headers
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str()))
            .collect();
        let mut h1_request = Http1Request::new(
            &request.method,
            &request.path_and_query,
            &authority,
            &header_refs,
            &request.body,
        );
        h1_request.accept_gzip = request.accept_gzip;
        h1_request.keep_alive = true;

        let mut out = std::mem::take(&mut self.send_buf);
        http1::serialize_request(&h1_request, &mut out)?;
        self.transmit(&out).await?;
        self.send_buf = out;

        self.h1.reset();
        loop {
            let data = std::mem::take(&mut self.plain_buf);
            match self.h1.feed(&data)? {
                DecodeProgress::Complete { .. } => {
                    self.plain_buf.clear();
                    let meta = self.h1.meta().clone();
                    let status = self.h1.status();
                    let body = self.h1.take_body();
                    if !self.h1.keep_alive() {
                        self.reusable = false;
                    }
                    return Ok(WireResponse::from_http1(status, &meta, body));
                }
                DecodeProgress::NeedMore => {
                    if !self.read_more().await? {
                        self.reusable = false;
                        return match self.h1.finish_eof() {
                            Ok(true) => {
                                let meta = self.h1.meta().clone();
                                let status = self.h1.status();
                                let body = self.h1.take_body();
                                Ok(WireResponse::from_http1(status, &meta, body))
                            }
                            _ => Err(PoolError::ConnectionClosed),
                        };
                    }
                }
            }
        }
    }

    async fn round_trip_http2(&mut self, request: &WireRequest) -> Result<WireResponse, PoolError> {
        if !self.reusable {
            return Err(PoolError::ConnectionClosed);
        }
        let authority = self.origin.authority();
        let header_refs: Vec<(&str, &str)> = request
            .headers
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str()))
            .collect();
        let stream_id = {
            let Some(h2) = self.h2.as_mut() else {
                return Err(PoolError::ProtocolMismatch);
            };
            h2.open_request(
                &request.method,
                &authority,
                &request.path_and_query,
                &header_refs,
                &request.body,
            )?
        };
        self.flush_pending_h2().await?;
        loop {
            if !self.read_more().await? {
                self.reusable = false;
                return Err(PoolError::ConnectionClosed);
            }
            let events = {
                let Some(h2) = self.h2.as_mut() else {
                    return Err(PoolError::ProtocolMismatch);
                };
                h2.feed_bytes(&self.plain_buf)?
            };
            self.plain_buf.clear();
            self.flush_pending_h2().await?;
            for event in events {
                match event {
                    H2Event::StreamComplete(completed) if completed == stream_id => {
                        let Some(h2) = self.h2.as_mut() else {
                            return Err(PoolError::ProtocolMismatch);
                        };
                        let Some(h2_stream) = h2.take_completed_stream(completed) else {
                            return Err(PoolError::Http2(H2Error::StreamNotFound(completed)));
                        };
                        return WireResponse::from_h2_stream(&h2_stream);
                    }
                    H2Event::StreamReset {
                        stream_id: reset_id,
                        ..
                    } if reset_id == stream_id => {
                        self.reusable = false;
                        return Err(PoolError::Http2(H2Error::StreamClosed(reset_id)));
                    }
                    H2Event::GoAway {
                        last_stream_id,
                        error_code,
                    } => {
                        self.reusable = false;
                        if last_stream_id < stream_id {
                            return Err(PoolError::Http2(H2Error::ConnectionGoAway {
                                last_stream_id,
                                error_code,
                            }));
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    async fn transmit(&mut self, plaintext: &[u8]) -> Result<(), PoolError> {
        match &mut self.tls {
            Some(tls) => {
                tls.write_all_plaintext(plaintext)
                    .map_err(tls_error_to_pool)?;
                drain_tls_ciphertext(tls, &mut self.stream, &mut self.tls_scratch).await?;
            }
            None => {
                self.stream.write_all(plaintext).await?;
                self.stream.flush().await?;
            }
        }
        Ok(())
    }

    async fn flush_pending_h2(&mut self) -> Result<(), PoolError> {
        let Some(h2) = self.h2.as_mut() else {
            return Ok(());
        };
        let pending_len = h2.pending_send().len();
        if pending_len == 0 {
            return Ok(());
        }
        match &mut self.tls {
            Some(tls) => {
                tls.write_all_plaintext(h2.pending_send())
                    .map_err(tls_error_to_pool)?;
                h2.consume_sent(pending_len);
                if let Err(err) =
                    drain_tls_ciphertext(tls, &mut self.stream, &mut self.tls_scratch).await
                {
                    self.reusable = false;
                    return Err(err);
                }
            }
            None => {
                self.stream.write_all(h2.pending_send()).await?;
                self.stream.flush().await?;
                h2.consume_sent(pending_len);
            }
        }
        Ok(())
    }

    async fn read_more(&mut self) -> Result<bool, PoolError> {
        let read = self.stream.read(&mut self.read_buf).await?;
        if read == 0 {
            return Ok(false);
        }
        let Some(chunk) = self.read_buf.get(..read) else {
            return Err(PoolError::Io(io::Error::other(
                "read buffer shorter than reported read size",
            )));
        };
        match &mut self.tls {
            Some(tls) => {
                feed_all_ciphertext(tls, chunk, &mut self.plain_buf)?;
                drain_tls_ciphertext(tls, &mut self.stream, &mut self.tls_scratch).await?;
                tls.read_plaintext_into(&mut self.plain_buf)
                    .map_err(tls_error_to_pool)?;
            }
            None => {
                self.plain_buf.extend_from_slice(chunk);
            }
        }
        Ok(true)
    }
}

#[cfg(test)]
#[allow(clippy::panic_in_result_fn)]
mod tests {
    use super::*;
    use crate::http2::{
        CLIENT_PREFACE, FLAG_END_HEADERS, FLAG_END_STREAM, FRAME_HEADER_LEN, FrameHeader,
        FrameType, HpackDecoder, HpackEncoder, encode_frame,
    };
    use rustls::pki_types::PrivateKeyDer;
    use std::io::{ErrorKind, Read, Write};
    use uring_net::tls::TlsConfigOptions;

    const HEADER_END: &[u8] = b"\r\n\r\n";

    async fn read_request_head<S>(stream: &mut S) -> Result<String, io::Error>
    where
        S: AsyncRead + Unpin,
    {
        let mut buf: Vec<u8> = Vec::new();
        let mut chunk = [0_u8; 256];
        let mut header_end = None;
        while header_end.is_none() {
            let read = stream.read(&mut chunk).await?;
            if read == 0 {
                return Err(io::Error::other(
                    "server saw end of stream before request headers",
                ));
            }
            buf.extend_from_slice(&chunk[..read]);
            header_end = buf.windows(HEADER_END.len()).position(|w| w == HEADER_END);
        }
        let end = header_end.ok_or_else(|| io::Error::other("header terminator never located"))?;
        Ok(String::from_utf8_lossy(&buf[..end + HEADER_END.len()]).into_owned())
    }

    fn length_response(body: &str) -> String {
        format!(
            "HTTP/1.1 200 OK\r\ncontent-type: text/plain\r\ncontent-length: {}\r\n\r\n{}",
            body.len(),
            body
        )
    }

    #[tokio::test]
    async fn plaintext_http1_round_trip_returns_status_headers_and_body()
    -> Result<(), Box<dyn std::error::Error>> {
        let (client_stream, server_stream) = tokio::io::duplex(65_536);
        let server = tokio::spawn(async move {
            let mut stream = server_stream;
            let head = read_request_head(&mut stream).await?;
            stream
                .write_all(length_response("hello").as_bytes())
                .await?;
            stream.flush().await?;
            Ok::<String, io::Error>(head)
        });

        let origin = OriginKey::http("localhost", 80);
        let mut conn = WireConn::plaintext(client_stream, origin.clone()).await?;
        let request = WireRequest::new(origin, "GET", "/hello").with_accept_gzip(false);
        let response = conn.round_trip(&request).await?;

        let head = server.await??;
        assert!(head.starts_with("GET /hello HTTP/1.1\r\n"));
        assert!(head.to_ascii_lowercase().contains("host: localhost"));
        assert_eq!(response.status, 200);
        assert_eq!(response.protocol, WireProtocol::Http11);
        assert_eq!(response.header("content-type"), Some("text/plain"));
        assert_eq!(response.body, b"hello");
        assert!(conn.is_reusable());
        Ok(())
    }

    #[tokio::test]
    async fn plaintext_http1_connection_is_reused_for_a_second_request()
    -> Result<(), Box<dyn std::error::Error>> {
        let (client_stream, server_stream) = tokio::io::duplex(65_536);
        let server = tokio::spawn(async move {
            let mut stream = server_stream;
            let mut heads = Vec::new();
            for index in 0..2_usize {
                let head = read_request_head(&mut stream).await?;
                heads.push(head);
                stream
                    .write_all(length_response(&format!("response-{index}")).as_bytes())
                    .await?;
                stream.flush().await?;
            }
            Ok::<Vec<String>, io::Error>(heads)
        });

        let origin = OriginKey::http("localhost", 80);
        let mut conn = WireConn::plaintext(client_stream, origin.clone()).await?;
        let first = conn
            .round_trip(&WireRequest::new(origin.clone(), "GET", "/first"))
            .await?;
        assert_eq!(first.body, b"response-0");
        assert!(conn.is_reusable());
        let second = conn
            .round_trip(&WireRequest::new(origin, "GET", "/second"))
            .await?;
        assert_eq!(second.body, b"response-1");
        assert!(conn.is_reusable());

        let heads = server.await??;
        assert!(heads[0].starts_with("GET /first HTTP/1.1\r\n"));
        assert!(heads[1].starts_with("GET /second HTTP/1.1\r\n"));
        Ok(())
    }

    #[tokio::test]
    async fn plaintext_http1_chunked_response_is_decoded() -> Result<(), Box<dyn std::error::Error>>
    {
        let (client_stream, server_stream) = tokio::io::duplex(65_536);
        let server = tokio::spawn(async move {
            let mut stream = server_stream;
            let _head = read_request_head(&mut stream).await?;
            stream
                .write_all(
                    b"HTTP/1.1 200 OK\r\ntransfer-encoding: chunked\r\n\r\n5\r\nhello\r\n0\r\n\r\n",
                )
                .await?;
            stream.flush().await?;
            Ok::<(), io::Error>(())
        });

        let origin = OriginKey::http("localhost", 80);
        let mut conn = WireConn::plaintext(client_stream, origin.clone()).await?;
        let response = conn
            .round_trip(&WireRequest::new(origin, "GET", "/chunked"))
            .await?;
        assert_eq!(response.status, 200);
        assert_eq!(response.body, b"hello");
        assert!(conn.is_reusable());
        server.await??;
        Ok(())
    }

    #[tokio::test]
    async fn plaintext_http1_early_close_reports_connection_closed_and_is_not_reusable()
    -> Result<(), Box<dyn std::error::Error>> {
        let (client_stream, server_stream) = tokio::io::duplex(65_536);
        let server = tokio::spawn(async move {
            let mut stream = server_stream;
            stream
                .write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 5\r\n")
                .await?;
            stream.flush().await?;
            drop(stream);
            Ok::<(), io::Error>(())
        });

        let origin = OriginKey::http("localhost", 80);
        let mut conn = WireConn::plaintext(client_stream, origin.clone()).await?;
        let result = conn
            .round_trip(&WireRequest::new(origin, "GET", "/early-close"))
            .await;
        assert!(matches!(result, Err(PoolError::ConnectionClosed)));
        assert!(!conn.is_reusable());
        server.await??;
        Ok(())
    }

    #[tokio::test]
    async fn h2_tls_flush_failure_consumes_accepted_plaintext_and_closes_connection()
    -> Result<(), Box<dyn std::error::Error>> {
        let tls = TlsConfig::new(&TlsConfigOptions::default())
            .map_err(|err| io::Error::other(err.to_string()))?;
        let origin = OriginKey::https("localhost", 443);
        let (client_stream, server_stream) = tokio::io::duplex(1024);
        drop(server_stream);
        let mut conn = WireConn {
            stream: client_stream,
            origin: origin.clone(),
            tls: Some(
                tls.connect(&origin.host)
                    .map_err(|err| io::Error::other(err.to_string()))?,
            ),
            protocol: WireProtocol::Http2,
            h1: Http1Decoder::new(),
            h2: Some(H2Connection::new()),
            read_buf: vec![0; READ_BUF_CAP],
            plain_buf: Vec::new(),
            send_buf: Vec::new(),
            tls_scratch: Vec::new(),
            reusable: true,
        };
        conn.h2.as_mut().unwrap().init_client_preface()?;

        assert!(conn.flush_pending_h2().await.is_err());
        assert!(conn.h2.as_ref().unwrap().pending_send().is_empty());
        assert!(!conn.is_reusable());
        Ok(())
    }

    #[tokio::test]
    async fn http1_close_header_marks_connection_not_reusable()
    -> Result<(), Box<dyn std::error::Error>> {
        let (client_stream, server_stream) = tokio::io::duplex(65_536);
        let server = tokio::spawn(async move {
            let mut stream = server_stream;
            let _head = read_request_head(&mut stream).await?;
            stream
                .write_all(b"HTTP/1.1 200 OK\r\nconnection: close\r\ncontent-length: 2\r\n\r\nhi")
                .await?;
            stream.flush().await?;
            Ok::<(), io::Error>(())
        });

        let origin = OriginKey::http("localhost", 80);
        let mut conn = WireConn::plaintext(client_stream, origin.clone()).await?;
        let response = conn
            .round_trip(&WireRequest::new(origin, "GET", "/close"))
            .await?;
        assert_eq!(response.status, 200);
        assert_eq!(response.body, b"hi");
        assert!(!conn.is_reusable());
        server.await??;
        Ok(())
    }

    #[tokio::test]
    async fn tls_http2_round_trip_over_duplex() -> Result<(), Box<dyn std::error::Error>> {
        let certified_key = rcgen::generate_simple_self_signed(vec!["localhost".to_string()])
            .map_err(|err| io::Error::other(err.to_string()))?;
        let cert_pem = certified_key.cert.pem();
        let cert_der = certified_key.cert.der().clone();
        let key_der = PrivateKeyDer::try_from(certified_key.key_pair.serialize_der())
            .map_err(io::Error::other)?;

        #[allow(deprecated)]
        let provider = std::sync::Arc::new(rustls::crypto::aws_lc_rs::default_provider());
        let mut server_config = rustls::ServerConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .map_err(|err| io::Error::other(err.to_string()))?
            .with_no_client_auth()
            .with_single_cert(vec![cert_der], key_der)
            .map_err(|err| io::Error::other(err.to_string()))?;
        server_config.alpn_protocols = vec![b"h2".to_vec()];

        let options = TlsConfigOptions::default()
            .with_native_roots(false)
            .with_extra_ca_pem(cert_pem.into_bytes());
        let tls = TlsConfig::new(&options).map_err(|err| io::Error::other(err.to_string()))?;
        let origin = OriginKey::https("localhost", 443);

        let (client_stream, server_stream) = tokio::io::duplex(65_536);
        let server = tokio::spawn(async move {
            let mut conn = rustls::ServerConnection::new(std::sync::Arc::new(server_config))
                .map_err(|err| io::Error::other(err.to_string()))?;
            let mut stream = server_stream;
            let mut out: Vec<u8> = Vec::new();
            let mut chunk = [0_u8; 16_384];
            let mut tmp = [0_u8; 16_384];
            loop {
                while conn.wants_write() {
                    out.clear();
                    let written = conn
                        .write_tls(&mut out)
                        .map_err(|err| io::Error::other(err.to_string()))?;
                    if written > 0 {
                        stream.write_all(&out).await?;
                        stream.flush().await?;
                    }
                }
                if !conn.is_handshaking() {
                    break;
                }
                let read = stream.read(&mut chunk).await?;
                if read == 0 {
                    return Err(io::Error::other(
                        "server saw end of stream during handshake",
                    ));
                }
                conn.read_tls(&mut &chunk[..read])
                    .map_err(|err| io::Error::other(err.to_string()))?;
                conn.process_new_packets()
                    .map_err(|err| io::Error::other(err.to_string()))?;
            }

            let mut app: Vec<u8> = Vec::new();
            let mut request_headers: Option<Vec<(String, String)>> = None;
            let mut request_stream_id = 0_u32;
            while request_headers.is_none() {
                loop {
                    match conn.reader().read(&mut tmp) {
                        Ok(0) => {
                            return Err(io::Error::other(
                                "server saw clean TLS close before request",
                            ));
                        }
                        Ok(count) => app.extend_from_slice(&tmp[..count]),
                        Err(err) if err.kind() == ErrorKind::WouldBlock => break,
                        Err(err) => return Err(err),
                    }
                }
                if app.len() >= CLIENT_PREFACE.len() {
                    if app[..CLIENT_PREFACE.len()] != *CLIENT_PREFACE {
                        return Err(io::Error::other("server saw a client preface mismatch"));
                    }
                    let mut cursor = CLIENT_PREFACE.len();
                    while cursor + FRAME_HEADER_LEN <= app.len() {
                        let Some(header) = FrameHeader::decode(&app[cursor..]) else {
                            break;
                        };
                        let end = cursor
                            .checked_add(FRAME_HEADER_LEN)
                            .and_then(|v| v.checked_add(header.length as usize))
                            .ok_or_else(|| io::Error::other("frame length overflow"))?;
                        if end > app.len() {
                            break;
                        }
                        let payload = &app[cursor + FRAME_HEADER_LEN..end];
                        cursor = end;
                        if header.frame_type == FrameType::Headers
                            && (header.flags & FLAG_END_HEADERS) != 0
                        {
                            let mut decoder = HpackDecoder::new(4096);
                            request_headers = Some(
                                decoder
                                    .decode_block(payload)
                                    .map_err(|err| io::Error::other(err.to_string()))?,
                            );
                            request_stream_id = header.stream_id;
                            break;
                        }
                    }
                }
                if request_headers.is_none() {
                    let read = stream.read(&mut chunk).await?;
                    if read == 0 {
                        return Err(io::Error::other(
                            "server saw end of stream before request headers",
                        ));
                    }
                    conn.read_tls(&mut &chunk[..read])
                        .map_err(|err| io::Error::other(err.to_string()))?;
                    conn.process_new_packets()
                        .map_err(|err| io::Error::other(err.to_string()))?;
                }
            }

            let mut server_wire: Vec<u8> = Vec::new();
            encode_frame(FrameType::Settings, 0, 0, &[], &mut server_wire)
                .map_err(|err| io::Error::other(err.to_string()))?;
            let mut resp_hpack = HpackEncoder::with_compress_session_token(4096, false);
            let mut resp_block: Vec<u8> = Vec::new();
            resp_hpack
                .encode_headers(
                    &[
                        (":status", "200"),
                        ("x-amzn-requestid", "req-tls-h2-001"),
                        ("content-type", "text/plain"),
                    ],
                    &mut resp_block,
                )
                .map_err(|err| io::Error::other(err.to_string()))?;
            encode_frame(
                FrameType::Headers,
                FLAG_END_HEADERS,
                request_stream_id,
                &resp_block,
                &mut server_wire,
            )
            .map_err(|err| io::Error::other(err.to_string()))?;
            encode_frame(
                FrameType::Data,
                FLAG_END_STREAM,
                request_stream_id,
                b"hello over h2",
                &mut server_wire,
            )
            .map_err(|err| io::Error::other(err.to_string()))?;
            {
                let mut writer = conn.writer();
                writer
                    .write_all(&server_wire)
                    .map_err(|err| io::Error::other(err.to_string()))?;
            }
            while conn.wants_write() {
                out.clear();
                let written = conn
                    .write_tls(&mut out)
                    .map_err(|err| io::Error::other(err.to_string()))?;
                if written > 0 {
                    stream.write_all(&out).await?;
                    stream.flush().await?;
                }
            }

            loop {
                let read = stream.read(&mut chunk).await?;
                if read == 0 {
                    break;
                }
                conn.read_tls(&mut &chunk[..read])
                    .map_err(|err| io::Error::other(err.to_string()))?;
                conn.process_new_packets()
                    .map_err(|err| io::Error::other(err.to_string()))?;
                loop {
                    match conn.reader().read(&mut tmp) {
                        Ok(0) => break,
                        Ok(_) => {}
                        Err(err) if err.kind() == ErrorKind::WouldBlock => break,
                        Err(err) => return Err(err),
                    }
                }
            }
            let headers =
                request_headers.ok_or_else(|| io::Error::other("request headers never parsed"))?;
            Ok::<Vec<(String, String)>, io::Error>(headers)
        });

        let mut conn = WireConn::handshake(client_stream, origin.clone(), &tls).await?;
        let request = WireRequest::new(origin, "GET", "/hello");
        let response = conn.round_trip(&request).await?;
        assert_eq!(response.status, 200);
        assert_eq!(response.body, b"hello over h2");
        assert_eq!(conn.protocol(), WireProtocol::Http2);
        assert_eq!(response.request_id.as_deref(), Some("req-tls-h2-001"));
        assert!(conn.is_reusable());
        drop(conn);

        let request_headers = server.await??;
        let method = request_headers
            .iter()
            .find(|(name, _)| name == ":method")
            .map(|(_, value)| value.as_str());
        let path = request_headers
            .iter()
            .find(|(name, _)| name == ":path")
            .map(|(_, value)| value.as_str());
        assert_eq!(method, Some("GET"));
        assert_eq!(path, Some("/hello"));
        Ok(())
    }
}

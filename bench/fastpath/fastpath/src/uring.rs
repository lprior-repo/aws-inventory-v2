//! io_uring client driver: one thread drives many keep-alive connections.
//!
//! Each connection is a future on a thread-local monoio runtime. An I/O call
//! only queues an SQE; the runtime submits every queued SQE and reaps every
//! ready completion with one `io_uring_enter` when no connection can make
//! progress, so syscalls per request fall well below the two (write + read) a
//! readiness-based loop needs.
//!
//! Buffers are moved into each operation and handed back on completion, so the
//! kernel never holds a pointer this module can still reach: no `unsafe` here.
//!
//! TLS uses rustls in sans-I/O mode (`read_tls`/`process_new_packets`/
//! `write_tls`) so io_uring performs all socket I/O. Connects and handshakes
//! run concurrently, before `on_ready`.
//!
//! Thread safety: the ring, the connections and the handler all live on the
//! calling thread and nothing is shared, so any number of threads may each
//! call [`run`] at once.

#![forbid(unsafe_code)]

use futures_util::stream::{FuturesUnordered, StreamExt};
use monoio::buf::IoBufMut;
use monoio::io::{AsyncReadRent, AsyncWriteRentExt};
use monoio::net::TcpStream;
use std::cell::RefCell;
use std::io::{self, Read, Write};
use std::net::SocketAddr;
use std::sync::Arc;

/// Per-request callbacks. `conn` indexes the connection.
pub trait Handler {
    /// Write the next plaintext HTTP request into `wbuf`; `false` stops this connection.
    fn request(&mut self, conn: usize, wbuf: &mut Vec<u8>) -> bool;
    /// Called with each complete response.
    fn response(&mut self, conn: usize, status: u16, body: &[u8]);
}

type Tls = (
    Arc<rustls::ClientConfig>,
    rustls::pki_types::ServerName<'static>,
);

/// Largest submission queue the kernel accepts.
const MAX_ENTRIES: usize = 32768;

struct Conn {
    tcp: TcpStream,
    tls: Option<rustls::ClientConnection>,
    /// Plaintext request, written by the handler.
    wbuf: Vec<u8>,
    /// Wire bytes of the request.
    out: Vec<u8>,
    /// Wire bytes received (the response itself for plain HTTP).
    rbuf: Vec<u8>,
    /// Plaintext response accumulator (TLS only; plain HTTP decodes from `rbuf`).
    /// Kept fully initialized (len == capacity) so rustls can read into it
    /// without re-zeroing; `app_len` is the filled prefix.
    app: Vec<u8>,
    app_len: usize,
}

fn invalid(msg: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, msg)
}

/// If `buf` holds a complete Content-Length response: (status, header len, body len).
fn complete(buf: &[u8]) -> io::Result<Option<(u16, usize, usize)>> {
    let mut headers = [httparse::EMPTY_HEADER; 32];
    let mut resp = httparse::Response::new(&mut headers);
    match resp
        .parse(buf)
        .map_err(|_| invalid("malformed HTTP response"))?
    {
        httparse::Status::Partial => Ok(None),
        httparse::Status::Complete(head) => {
            let mut len = None;
            for h in resp.headers.iter() {
                if h.name.eq_ignore_ascii_case("content-length") {
                    len = std::str::from_utf8(h.value)
                        .ok()
                        .and_then(|v| v.trim().parse::<usize>().ok());
                } else if h.name.eq_ignore_ascii_case("transfer-encoding") {
                    return Err(invalid("chunked responses are not supported"));
                }
            }
            let len = len.ok_or_else(|| invalid("missing content-length"))?;
            let end = head
                .checked_add(len)
                .ok_or_else(|| invalid("content-length overflow"))?;
            Ok((buf.len() >= end).then_some((resp.code.unwrap_or(0), head, len)))
        }
    }
}

impl Conn {
    async fn connect(addr: SocketAddr, tls: Option<&Tls>) -> io::Result<Self> {
        let tcp = TcpStream::connect_addr(addr).await?;
        tcp.set_nodelay(true)?;
        let tls = match tls {
            Some((cfg, name)) => Some(
                rustls::ClientConnection::new(cfg.clone(), name.clone())
                    .map_err(io::Error::other)?,
            ),
            None => None,
        };
        let mut c = Self {
            tcp,
            app: vec![0; if tls.is_some() { 256 << 10 } else { 0 }],
            tls,
            wbuf: Vec::with_capacity(4096),
            out: Vec::with_capacity(8192),
            rbuf: Vec::with_capacity(256 << 10),
            app_len: 0,
        };
        c.handshake().await?;
        Ok(c)
    }

    /// Drive the TLS handshake to completion; a no-op for plain HTTP.
    async fn handshake(&mut self) -> io::Result<()> {
        loop {
            let Some(t) = &mut self.tls else {
                return Ok(());
            };
            self.out.clear();
            while t.wants_write() {
                t.write_tls(&mut self.out)?;
            }
            let handshaking = t.is_handshaking();
            if !self.out.is_empty() {
                self.flush().await?;
            }
            if !handshaking {
                return Ok(());
            }
            self.fill().await?;
            if let Some(t) = &mut self.tls {
                let mut src: &[u8] = &self.rbuf;
                while !src.is_empty() {
                    t.read_tls(&mut src)?;
                    t.process_new_packets().map_err(io::Error::other)?;
                }
            }
            self.rbuf.clear();
        }
    }

    /// Send the plaintext request in `wbuf`.
    async fn send(&mut self) -> io::Result<()> {
        self.out.clear();
        match &mut self.tls {
            Some(t) => {
                t.writer().write_all(&self.wbuf)?;
                while t.wants_write() {
                    t.write_tls(&mut self.out)?;
                }
            }
            None => std::mem::swap(&mut self.out, &mut self.wbuf),
        }
        self.flush().await
    }

    /// Write all of `out` to the socket.
    async fn flush(&mut self) -> io::Result<()> {
        let (res, out) = self.tcp.write_all(std::mem::take(&mut self.out)).await;
        self.out = out;
        res.map(drop)
    }

    /// Append whatever the socket has to `rbuf`.
    async fn fill(&mut self) -> io::Result<()> {
        if self.rbuf.capacity() - self.rbuf.len() < 32 << 10 {
            self.rbuf.reserve(128 << 10);
        }
        let buf = std::mem::take(&mut self.rbuf);
        let spare = buf.len()..buf.capacity();
        let (res, buf) = self.tcp.read(buf.slice_mut(spare)).await;
        self.rbuf = buf.into_inner();
        match res? {
            0 => Err(io::ErrorKind::UnexpectedEof.into()),
            _ => Ok(()),
        }
    }

    /// Receive one complete response: (status, header len, body len) into
    /// `app[..app_len]` for TLS, `rbuf` otherwise.
    async fn recv(&mut self) -> io::Result<(u16, usize, usize)> {
        loop {
            self.fill().await?;
            let ready = match &mut self.tls {
                None => complete(&self.rbuf)?,
                Some(t) => {
                    // Feed ciphertext and drain plaintext in step: rustls caps
                    // buffered plaintext (16 KiB), so large responses must be
                    // read out between record batches.
                    let mut src: &[u8] = &self.rbuf;
                    loop {
                        if !src.is_empty() {
                            t.read_tls(&mut src)?;
                            t.process_new_packets().map_err(io::Error::other)?;
                        }
                        loop {
                            if self.app.len() - self.app_len < 16 << 10 {
                                let grow = self.app.len();
                                self.app.resize(grow * 2, 0);
                            }
                            match t.reader().read(&mut self.app[self.app_len..]) {
                                Ok(0) => break,
                                Ok(k) => self.app_len += k,
                                Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                                Err(e) => return Err(e),
                            }
                        }
                        if src.is_empty() {
                            break;
                        }
                    }
                    self.rbuf.clear();
                    complete(&self.app[..self.app_len])?
                }
            };
            if let Some(ready) = ready {
                return Ok(ready);
            }
        }
    }

    /// Request/response loop until the handler stops this connection.
    async fn serve<H: Handler>(mut self, i: usize, handler: &RefCell<&mut H>) -> io::Result<()> {
        loop {
            // The handler is only ever borrowed between awaits, so on this
            // single thread the borrow cannot be contended.
            if !handler
                .try_borrow_mut()
                .map_err(io::Error::other)?
                .request(i, &mut self.wbuf)
            {
                return Ok(());
            }
            self.send().await?;
            let (status, head, len) = self.recv().await?;
            let buf = if self.tls.is_some() {
                &self.app[..self.app_len]
            } else {
                &self.rbuf[..]
            };
            handler
                .try_borrow_mut()
                .map_err(io::Error::other)?
                .response(i, status, &buf[head..head + len]);
            self.rbuf.clear();
            self.app_len = 0;
        }
    }
}

/// Run `conns` connections to `addr` until the handler stops them all.
/// `on_ready` runs once every connection is established.
///
/// Must not be called from inside another monoio runtime.
pub fn run<H: Handler>(
    addr: SocketAddr,
    conns: usize,
    tls: Option<Tls>,
    handler: &mut H,
    on_ready: impl FnOnce(),
) -> io::Result<()> {
    // A connection has at most one operation in flight, so at most `conns`
    // SQEs are queued between two submissions. Sizing the ring above that
    // means the queue is never full, which is the only state in which monoio
    // submits (and can fail) from inside a read or write call.
    let entries = conns
        .checked_mul(2)
        .map(usize::next_power_of_two)
        .filter(|&n| n <= MAX_ENTRIES)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "too many connections"))?;
    let mut ring = io_uring::IoUring::builder();
    ring.setup_single_issuer()
        .setup_coop_taskrun()
        .setup_defer_taskrun();
    let mut rt = monoio::RuntimeBuilder::<monoio::IoUringDriver>::new()
        .with_entries(entries as u32)
        .uring_builder(ring)
        .build()?;
    rt.block_on(async {
        let mut pending: FuturesUnordered<_> = (0..conns)
            .map(|_| Conn::connect(addr, tls.as_ref()))
            .collect();
        let mut cs = Vec::with_capacity(conns);
        while let Some(c) = pending.next().await {
            cs.push(c?);
        }
        drop(pending);
        on_ready();
        let handler = RefCell::new(handler);
        let mut live: FuturesUnordered<_> = cs
            .into_iter()
            .enumerate()
            .map(|(i, c)| c.serve(i, &handler))
            .collect();
        while let Some(done) = live.next().await {
            done?;
        }
        Ok(())
    })
}

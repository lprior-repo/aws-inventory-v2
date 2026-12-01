//! io_uring client driver: one thread drives many keep-alive connections.
//! Sends and receives for every connection are queued as SQEs and submitted
//! together; one `io_uring_enter` both submits the batch and reaps whatever
//! completed, so syscalls per request fall well below the two (write + read)
//! a readiness-based loop needs.
//!
//! TLS uses rustls in sans-I/O mode (`read_tls`/`process_new_packets`/
//! `write_tls`) so io_uring performs all socket I/O. The handshake runs
//! before the timed loop.

use io_uring::{IoUring, opcode, squeue, types};
use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::os::fd::AsRawFd;
use std::sync::Arc;

/// Per-request callbacks. `conn` indexes the connection.
pub trait Handler {
    /// Write the next plaintext HTTP request into `wbuf`; `false` stops this connection.
    fn request(&mut self, conn: usize, wbuf: &mut Vec<u8>) -> bool;
    /// Called with each complete response.
    fn response(&mut self, conn: usize, status: u16, body: &[u8]);
}

#[derive(Debug, Default, Clone, Copy)]
pub struct Stats {
    /// `io_uring_enter` calls made by the timed loop.
    pub enters: u64,
    pub completions: u64,
    pub requests: u64,
}

struct Conn {
    tcp: TcpStream,
    tls: Option<rustls::ClientConnection>,
    wbuf: Vec<u8>,
    out: Vec<u8>,
    out_off: usize,
    rbuf: Vec<u8>,
    /// Plaintext response accumulator (TLS only; plain HTTP decodes from `rbuf`).
    /// Kept fully initialized (len == capacity) so rustls can read into it
    /// without re-zeroing; `app_len` is the filled prefix.
    app: Vec<u8>,
    app_len: usize,
    live: bool,
}

const SEND: u64 = 0;
const RECV: u64 = 1;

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
            Ok((buf.len() >= head + len).then_some((resp.code.unwrap_or(0), head, len)))
        }
    }
}

impl Conn {
    fn connect(
        addr: SocketAddr,
        tls: Option<(
            &Arc<rustls::ClientConfig>,
            rustls::pki_types::ServerName<'static>,
        )>,
    ) -> io::Result<Self> {
        let mut tcp = TcpStream::connect(addr)?;
        tcp.set_nodelay(true)?;
        let tls = match tls {
            Some((cfg, name)) => {
                let mut c =
                    rustls::ClientConnection::new(cfg.clone(), name).map_err(io::Error::other)?;
                while c.is_handshaking() {
                    c.complete_io(&mut tcp)?;
                }
                Some(c)
            }
            None => None,
        };
        Ok(Self {
            tcp,
            tls,
            wbuf: Vec::with_capacity(4096),
            out: Vec::with_capacity(8192),
            out_off: 0,
            rbuf: Vec::with_capacity(256 << 10),
            app: vec![0; 256 << 10],
            app_len: 0,
            live: true,
        })
    }

    /// Turn the plaintext request in `wbuf` into wire bytes in `out`.
    fn stage(&mut self) -> io::Result<()> {
        self.out.clear();
        self.out_off = 0;
        match &mut self.tls {
            Some(t) => {
                t.writer().write_all(&self.wbuf)?;
                while t.wants_write() {
                    t.write_tls(&mut self.out)?;
                }
            }
            None => std::mem::swap(&mut self.out, &mut self.wbuf),
        }
        Ok(())
    }
}

fn push(ring: &mut IoUring, e: squeue::Entry) -> io::Result<()> {
    loop {
        // SAFETY: every buffer referenced by `e` belongs to a `Conn` that stays
        // in place (and is not resized) until its completion is reaped.
        if unsafe { ring.submission().push(&e) }.is_ok() {
            return Ok(());
        }
        ring.submit()?;
    }
}

fn send_sqe(i: usize, c: &Conn) -> squeue::Entry {
    let rest = &c.out[c.out_off..];
    opcode::Send::new(types::Fixed(i as u32), rest.as_ptr(), rest.len() as u32)
        .build()
        .user_data(((i as u64) << 1) | SEND)
}

fn recv_sqe(i: usize, c: &mut Conn) -> squeue::Entry {
    if c.rbuf.capacity() - c.rbuf.len() < 32 << 10 {
        c.rbuf.reserve(128 << 10);
    }
    let len = c.rbuf.len();
    let spare = c.rbuf.capacity() - len;
    // SAFETY (pointer only): the kernel writes at most `spare` bytes past `len`;
    // `set_len` is applied on completion with the byte count it reports.
    let ptr = unsafe { c.rbuf.as_mut_ptr().add(len) };
    opcode::Recv::new(types::Fixed(i as u32), ptr, spare as u32)
        .build()
        .user_data(((i as u64) << 1) | RECV)
}

/// Run `conns` connections to `addr` until the handler stops them all.
pub fn run<H: Handler>(
    addr: SocketAddr,
    conns: usize,
    tls: Option<(
        Arc<rustls::ClientConfig>,
        rustls::pki_types::ServerName<'static>,
    )>,
    handler: &mut H,
    on_ready: impl FnOnce(),
) -> io::Result<Stats> {
    let mut cs: Vec<Conn> = (0..conns)
        .map(|_| Conn::connect(addr, tls.as_ref().map(|(c, n)| (c, n.clone()))))
        .collect::<io::Result<_>>()?;
    let mut ring = IoUring::builder()
        .setup_single_issuer()
        .setup_defer_taskrun()
        .setup_coop_taskrun()
        .build((conns * 2).next_power_of_two().max(8) as u32)?;
    // Registered (fixed) descriptors: the kernel skips the per-op fd lookup/refcount.
    let fds: Vec<i32> = cs.iter().map(|c| c.tcp.as_raw_fd()).collect();
    ring.submitter().register_files(&fds)?;
    let mut stats = Stats::default();
    on_ready();
    for i in 0..cs.len() {
        if !handler.request(i, &mut cs[i].wbuf) {
            cs[i].live = false;
            continue;
        }
        cs[i].stage()?;
        let e = send_sqe(i, &cs[i]);
        push(&mut ring, e)?;
    }
    let mut live = cs.iter().filter(|c| c.live).count();
    let mut done: Vec<(u64, i32)> = Vec::with_capacity(conns * 2);
    while live > 0 {
        ring.submit_and_wait(1)?;
        stats.enters += 1;
        done.clear();
        done.extend(ring.completion().map(|c| (c.user_data(), c.result())));
        for &(ud, res) in &done {
            stats.completions += 1;
            let i = (ud >> 1) as usize;
            if res < 0 {
                return Err(io::Error::from_raw_os_error(-res));
            }
            let n = res as usize;
            let c = &mut cs[i];
            if ud & 1 == SEND {
                c.out_off += n;
                let e = if c.out_off < c.out.len() {
                    send_sqe(i, c)
                } else {
                    recv_sqe(i, c)
                };
                push(&mut ring, e)?;
                continue;
            }
            if n == 0 {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
            // SAFETY: the kernel initialized exactly `n` bytes after the old length.
            unsafe { c.rbuf.set_len(c.rbuf.len() + n) };
            let ready = match &mut c.tls {
                None => complete(&c.rbuf)?,
                Some(t) => {
                    // Feed ciphertext and drain plaintext in step: rustls caps
                    // buffered plaintext (16 KiB), so large responses must be
                    // read out between record batches.
                    let mut src: &[u8] = &c.rbuf;
                    loop {
                        if !src.is_empty() {
                            t.read_tls(&mut src)?;
                            t.process_new_packets().map_err(io::Error::other)?;
                        }
                        loop {
                            if c.app.len() - c.app_len < 16 << 10 {
                                let grow = c.app.len();
                                c.app.resize(grow * 2, 0);
                            }
                            match t.reader().read(&mut c.app[c.app_len..]) {
                                Ok(0) => break,
                                Ok(k) => c.app_len += k,
                                Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                                Err(e) => return Err(e),
                            }
                        }
                        if src.is_empty() {
                            break;
                        }
                    }
                    c.rbuf.clear();
                    complete(&c.app[..c.app_len])?
                }
            };
            let Some((status, head, len)) = ready else {
                let e = recv_sqe(i, c);
                push(&mut ring, e)?;
                continue;
            };
            {
                let buf = if c.tls.is_some() {
                    &c.app[..c.app_len]
                } else {
                    &c.rbuf[..]
                };
                handler.response(i, status, &buf[head..head + len]);
            }
            stats.requests += 1;
            c.rbuf.clear();
            c.app_len = 0;
            if !handler.request(i, &mut c.wbuf) {
                c.live = false;
                live -= 1;
                continue;
            }
            c.stage()?;
            let e = send_sqe(i, c);
            push(&mut ring, e)?;
        }
    }
    Ok(stats)
}

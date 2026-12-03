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
//! Every wait is bounded. A connection that does not finish its current step
//! (connecting, the TLS handshake, or one response) within `timeout` fails the
//! run with `TimedOut`; a stall is noticed at most one further `timeout` later.
//!
//! A peer that announces `Connection: close` (AWS endpoints do, every few
//! hundred requests), or ends the TLS session along with a response, is
//! reconnected to before the next request. No request is in flight at that
//! point, so nothing is sent twice.
//!
//! Teardown is fenced. One failed connection ends the run, but first the
//! in-flight socket operations of every other connection are cancelled and
//! awaited, so the ring is never closed while the kernel can still write into
//! a buffer. A connection that ends while a response is outstanding is such a
//! failure: whether to send that request again is the caller's policy, as is
//! retrying a failed run.
//!
//! Thread safety: the ring, the connections and the handler all live on the
//! calling thread and nothing is shared, so any number of threads may each
//! call [`run`] at once.

#![forbid(unsafe_code)]

use crate::http::{Head, READ_CHUNK, invalid, parse_head, reserve};
use futures_util::future;
use futures_util::stream::{self, FuturesUnordered, StreamExt};
use monoio::buf::IoBufMut;
use monoio::io::{CancelHandle, CancelableAsyncReadRent, CancelableAsyncWriteRentExt, Canceller};
use monoio::net::TcpStream;
use std::cell::{Cell, RefCell};
use std::io::{self, BufRead, Write};
use std::net::SocketAddr;
use std::sync::{Arc, LazyLock};
use std::time::Duration;

/// Per-request callbacks. `conn` indexes the connection.
pub trait Handler {
    /// Write the next plaintext HTTP request into `wbuf`, which is empty on
    /// entry; `false` stops this connection.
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

/// Most connections one run can drive. Between two submissions a connection
/// queues at most one operation, one cancellation and the close of a socket
/// it has replaced, and the runtime queues one park timeout, so three times
/// the connections plus one must fit the ring.
const MAX_CONNS: usize = MAX_ENTRIES / 3 - 1;

/// Mark in [`Sweep::seen`] for a connection whose future has finished.
const DONE: u64 = u64::MAX;

fn tls_error(e: rustls::Error) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, e)
}

/// Submission-queue size for `conns` connections. Keeping the queue larger
/// than anything that can be queued between two submissions means it is never
/// full, which is the only state in which monoio submits, and can fail or
/// panic, from inside a read or write call.
fn ring_entries(conns: usize) -> io::Result<u32> {
    if conns > MAX_CONNS {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "too many connections",
        ));
    }
    let entries = conns
        .saturating_mul(3)
        .saturating_add(1)
        .next_power_of_two();
    u32::try_from(entries).map_err(io::Error::other)
}

fn ring_builder() -> io_uring::Builder {
    let mut ring = io_uring::IoUring::builder();
    ring.setup_single_issuer()
        .setup_coop_taskrun()
        .setup_defer_taskrun();
    ring
}

/// Check, once per process, that the kernel accepts both `io_uring_setup` with
/// this module's flags and `io_uring_enter`. monoio ignores `io_uring_enter`
/// failures while it waits, so a kernel or sandbox that refuses the call has to
/// be caught here, as an error, rather than spin inside the runtime.
fn probe() -> io::Result<()> {
    static REFUSED: LazyLock<Option<io::ErrorKind>> = LazyLock::new(|| {
        ring_builder()
            .build(1)
            .and_then(|ring| ring.submit())
            .err()
            .map(|e| e.kind())
    });
    match *REFUSED {
        Some(kind) => Err(io::Error::new(
            kind,
            "io_uring is not usable in this process",
        )),
        None => Ok(()),
    }
}

/// Where every connection of a run connects to, and how.
struct Peer<'a> {
    addr: SocketAddr,
    tls: Option<&'a Tls>,
    /// Bound on connecting, on the TLS handshake and on each response.
    limit: Duration,
}

impl Peer<'_> {
    /// Connect within `limit` and, for TLS, start a session.
    async fn dial(&self) -> io::Result<(TcpStream, Option<rustls::ClientConnection>)> {
        // A connect lends the kernel no buffer, so its own timer may drop it.
        // It cannot be cancelled, and this timer is what bounds the wait for it.
        let tcp = monoio::time::timeout(self.limit, TcpStream::connect_addr(self.addr))
            .await
            .unwrap_or_else(|_| Err(io::ErrorKind::TimedOut.into()))?;
        tcp.set_nodelay(true)?;
        let tls = self
            .tls
            .map(|(cfg, name)| rustls::ClientConnection::new(cfg.clone(), name.clone()))
            .transpose()
            .map_err(tls_error)?;
        Ok((tcp, tls))
    }
}

struct Conn<'a> {
    idx: usize,
    peer: &'a Peer<'a>,
    tcp: TcpStream,
    tls: Option<rustls::ClientConnection>,
    /// The peer ended the TLS session or announced `Connection: close`:
    /// nothing more can be exchanged on this socket.
    closed: bool,
    /// Plaintext request, written by the handler.
    wbuf: Vec<u8>,
    /// Wire bytes of the request.
    out: Vec<u8>,
    /// Wire bytes received (the response itself for plain HTTP).
    rbuf: Vec<u8>,
    /// Plaintext response (TLS only; plain HTTP decodes from `rbuf`).
    app: Vec<u8>,
    /// Cancels this connection's in-flight socket operation.
    cancel: CancelHandle,
    /// Steps completed, read by the watchdog in [`Sweep`].
    steps: &'a Cell<u64>,
}

/// Move the plaintext rustls has buffered into `app`. Each pass consumes at
/// least one buffered byte, so this ends.
fn drain(tls: &mut rustls::ClientConnection, app: &mut Vec<u8>) -> io::Result<()> {
    let mut reader = tls.reader();
    loop {
        let chunk = match reader.fill_buf() {
            Ok(chunk) if !chunk.is_empty() => chunk,
            Ok(_) => return Ok(()),
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => return Ok(()),
            Err(e) => return Err(e),
        };
        let n = chunk.len();
        reserve(app, n)?;
        app.extend_from_slice(chunk);
        reader.consume(n);
    }
}

/// Encrypt `plain` into `out`. rustls caps the records it buffers, so they are
/// moved out as they are produced. Each pass consumes plaintext, so this ends.
fn encrypt(
    tls: &mut rustls::ClientConnection,
    mut plain: &[u8],
    out: &mut Vec<u8>,
) -> io::Result<()> {
    while !plain.is_empty() {
        let n = tls.writer().write(plain)?;
        if n == 0 {
            return Err(io::ErrorKind::WriteZero.into());
        }
        while tls.wants_write() {
            tls.write_tls(out)?;
        }
        plain = plain.get(n..).unwrap_or_default();
    }
    Ok(())
}

impl<'a> Conn<'a> {
    /// Connect and, for TLS, complete the handshake.
    async fn establish(
        idx: usize,
        peer: &'a Peer<'a>,
        cancel: CancelHandle,
        steps: &'a Cell<u64>,
    ) -> io::Result<Self> {
        let (tcp, tls) = peer.dial().await?;
        let mut conn = Self {
            idx,
            peer,
            tcp,
            tls,
            closed: false,
            wbuf: Vec::with_capacity(4096),
            out: Vec::with_capacity(8192),
            rbuf: Vec::with_capacity(256 << 10),
            app: Vec::new(),
            cancel,
            steps,
        };
        conn.greet().await?;
        Ok(conn)
    }

    /// Replace the socket the peer has finished with by a new connection.
    /// Nothing is in flight on the old socket; dropping it queues its close.
    async fn reopen(&mut self) -> io::Result<()> {
        let (tcp, tls) = self.peer.dial().await?;
        self.tcp = tcp;
        self.tls = tls;
        self.closed = false;
        self.greet().await
    }

    /// Complete the TLS handshake on a socket that has just connected,
    /// telling the watchdog about both steps.
    async fn greet(&mut self) -> io::Result<()> {
        self.step_done();
        self.handshake().await?;
        self.step_done();
        Ok(())
    }

    /// Tell the watchdog this connection finished a step.
    fn step_done(&self) {
        self.steps.set(self.steps.get().wrapping_add(1));
    }

    /// The response bytes received so far, decrypted.
    fn plain(&self) -> &[u8] {
        if self.tls.is_some() {
            &self.app
        } else {
            &self.rbuf
        }
    }

    /// Move the TLS records rustls wants sent into `out`; `true` while the
    /// handshake is still running. `false` with nothing queued for plain HTTP.
    fn queue_tls(&mut self) -> io::Result<bool> {
        self.out.clear();
        let Some(tls) = &mut self.tls else {
            return Ok(false);
        };
        while tls.wants_write() {
            tls.write_tls(&mut self.out)?;
        }
        Ok(tls.is_handshaking())
    }

    /// Feed the ciphertext in `rbuf` to rustls and move the plaintext it
    /// yields to `app`. A no-op for plain HTTP.
    fn decrypt(&mut self) -> io::Result<()> {
        let Some(tls) = &mut self.tls else {
            return Ok(());
        };
        let mut src: &[u8] = &self.rbuf;
        // Each pass consumes ciphertext, so this ends within `rbuf.len()`
        // passes. rustls caps the plaintext it buffers, hence the drain
        // between record batches.
        while !src.is_empty() && !self.closed {
            if tls.read_tls(&mut src)? == 0 {
                return Err(invalid("TLS session accepts no more data"));
            }
            self.closed = tls
                .process_new_packets()
                .map_err(tls_error)?
                .peer_has_closed();
            drain(tls, &mut self.app)?;
        }
        self.rbuf.clear();
        Ok(())
    }

    /// Drive the TLS handshake to completion; a no-op for plain HTTP.
    async fn handshake(&mut self) -> io::Result<()> {
        loop {
            let handshaking = self.queue_tls()?;
            self.flush().await?;
            if !handshaking {
                return Ok(());
            }
            if self.closed {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
            self.fill(READ_CHUNK).await?;
            if let Err(e) = self.decrypt() {
                return Err(self.reject(e).await);
            }
        }
    }

    /// Send the alert rustls queued for a failed handshake and hand `cause` back.
    async fn reject(&mut self, cause: io::Error) -> io::Error {
        if self.queue_tls().is_ok() {
            // The handshake has already failed with `cause`; an alert that
            // cannot be delivered changes nothing.
            match self.flush().await {
                Ok(()) | Err(_) => {}
            }
        }
        cause
    }

    /// Send the plaintext request in `wbuf`.
    async fn send(&mut self) -> io::Result<()> {
        self.out.clear();
        match &mut self.tls {
            Some(tls) => encrypt(tls, &self.wbuf, &mut self.out)?,
            None => std::mem::swap(&mut self.out, &mut self.wbuf),
        }
        self.flush().await
    }

    /// Write all of `out` to the socket.
    async fn flush(&mut self) -> io::Result<()> {
        if self.out.is_empty() {
            return Ok(());
        }
        let out = std::mem::take(&mut self.out);
        let (res, out) = self.tcp.write_all(out, self.cancel.clone()).await;
        self.out = out;
        res.map(drop)
    }

    /// Append whatever the socket has to `rbuf`, with room for at least `want`
    /// more bytes.
    async fn fill(&mut self, want: usize) -> io::Result<()> {
        reserve(&mut self.rbuf, want)?;
        let buf = std::mem::take(&mut self.rbuf);
        let spare = buf.len()..buf.capacity();
        let (res, buf) = self
            .tcp
            .cancelable_read(buf.slice_mut(spare), self.cancel.clone())
            .await;
        self.rbuf = buf.into_inner();
        match res? {
            0 => Err(io::ErrorKind::UnexpectedEof.into()),
            _ => Ok(()),
        }
    }

    /// Receive one complete response into `app` for TLS, `rbuf` otherwise.
    ///
    /// Each pass reads at least one byte and the response is bounded by
    /// `MAX_HEAD` and `MAX_BODY`; the watchdog bounds a peer that sends TLS
    /// records carrying no response bytes.
    async fn recv(&mut self) -> io::Result<Head> {
        let mut head = None;
        loop {
            let want = match head {
                Some(h) if self.tls.is_none() => Head::end(h).saturating_sub(self.rbuf.len()),
                _ => READ_CHUNK,
            };
            self.fill(want).await?;
            self.decrypt()?;
            if head.is_none() {
                head = parse_head(self.plain())?;
            }
            match head {
                Some(h) if self.plain().len() >= h.end() => return Ok(h),
                _ if self.closed => return Err(io::ErrorKind::UnexpectedEof.into()),
                _ => {}
            }
        }
    }

    /// Request/response loop until the handler stops this connection.
    async fn serve<H: Handler>(mut self, handler: &RefCell<&mut H>) -> io::Result<()> {
        loop {
            self.wbuf.clear();
            // The handler is only ever borrowed between awaits, so on this
            // single thread the borrow cannot be contended.
            if !handler
                .try_borrow_mut()
                .map_err(io::Error::other)?
                .request(self.idx, &mut self.wbuf)
            {
                return Ok(());
            }
            if self.closed {
                self.reopen().await?;
            }
            self.send().await?;
            let head = self.recv().await?;
            handler
                .try_borrow_mut()
                .map_err(io::Error::other)?
                .response(self.idx, head.status, head.body_of(self.plain())?);
            self.closed |= head.close;
            self.rbuf.clear();
            self.app.clear();
            self.step_done();
        }
    }
}

/// What [`drive`] reacts to.
enum Event<T> {
    /// Connection `.0` finished.
    Done(usize, io::Result<T>),
    /// One `timeout` has passed.
    Tick,
}

/// State of one [`drive`] call.
struct Sweep<'a, T> {
    /// Steps each connection has completed.
    steps: &'a [Cell<u64>],
    /// `steps` as of the previous tick, or [`DONE`].
    seen: Vec<u64>,
    /// Futures still running.
    left: usize,
    out: Vec<T>,
    err: Option<io::Error>,
    canceller: &'a mut Canceller,
}

impl<T> Sweep<'_, T> {
    /// Apply one event; `true` once every future has finished.
    fn step(&mut self, event: Event<T>) -> bool {
        match event {
            Event::Done(idx, result) => {
                self.left = self.left.saturating_sub(1);
                if let Some(seen) = self.seen.get_mut(idx) {
                    *seen = DONE;
                }
                match result {
                    Ok(value) => self.out.push(value),
                    Err(e) => self.fail(e),
                }
            }
            Event::Tick => {
                let mut stalled = false;
                for (steps, seen) in self.steps.iter().zip(&mut self.seen) {
                    stalled |= *seen == steps.get();
                    if *seen != DONE {
                        *seen = steps.get();
                    }
                }
                if stalled {
                    self.fail(io::ErrorKind::TimedOut.into());
                }
            }
        }
        self.left == 0
    }

    /// Keep the first failure and cancel every in-flight socket operation.
    /// The other connections then fail with `ECANCELED` at once, and are still
    /// awaited.
    fn fail(&mut self, e: io::Error) {
        if self.err.is_none() {
            self.err = Some(e);
            *self.canceller = std::mem::take(self.canceller).cancel();
        }
    }
}

/// Run every future to completion and collect what they return.
///
/// The first error, or a tick that finds a connection with no step completed
/// since the previous tick, cancels all in-flight socket operations. Every
/// future is awaited regardless, so no operation outlives this call; then the
/// first error is returned.
async fn drive<T, F>(
    futs: FuturesUnordered<F>,
    steps: &[Cell<u64>],
    period: Duration,
    canceller: &mut Canceller,
) -> io::Result<Vec<T>>
where
    F: Future<Output = (usize, io::Result<T>)>,
{
    let mut sweep = Sweep {
        steps,
        seen: steps.iter().map(Cell::get).collect(),
        left: futs.len(),
        out: Vec::with_capacity(futs.len()),
        err: None,
        canceller,
    };
    if sweep.left > 0 {
        let ticks = stream::unfold((), |()| async move {
            monoio::time::sleep(period).await;
            Some((Event::Tick, ()))
        });
        let done = futs.map(|(idx, result)| Event::Done(idx, result));
        stream::select(done, ticks)
            .any(|event| future::ready(sweep.step(event)))
            .await;
    }
    match sweep.err {
        Some(e) => Err(e),
        None => Ok(sweep.out),
    }
}

/// Connect everything, then serve until the handler stops every connection.
async fn session<H: Handler>(
    addr: SocketAddr,
    conns: usize,
    tls: Option<&Tls>,
    timeout: Duration,
    handler: &mut H,
    on_ready: impl FnOnce(),
) -> io::Result<()> {
    let steps = vec![Cell::new(0u64); conns];
    let peer = &Peer {
        addr,
        tls,
        limit: timeout,
    };
    let mut canceller = Canceller::new();
    let connecting = steps
        .iter()
        .enumerate()
        .map(|(idx, steps)| {
            let cancel = canceller.handle();
            async move {
                let conn = Conn::establish(idx, peer, cancel, steps).await;
                (idx, conn)
            }
        })
        .collect();
    let ready = drive(connecting, &steps, timeout, &mut canceller).await?;
    on_ready();
    let handler = &RefCell::new(handler);
    let serving = ready
        .into_iter()
        .map(|conn| async move { (conn.idx, conn.serve(handler).await) })
        .collect();
    drive(serving, &steps, timeout, &mut canceller)
        .await
        .map(drop)
}

/// Run `conns` connections to `addr` until the handler stops them all.
/// `on_ready` runs once every connection is established.
///
/// `timeout` bounds each step of each connection: connecting, the TLS
/// handshake and every response. It must be longer than the handler ever
/// holds the thread, because nothing progresses meanwhile.
///
/// Must not be called from inside another monoio runtime.
pub fn run<H: Handler>(
    addr: SocketAddr,
    conns: usize,
    tls: Option<Tls>,
    timeout: Duration,
    handler: &mut H,
    on_ready: impl FnOnce(),
) -> io::Result<()> {
    if timeout.is_zero() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "timeout must be non-zero",
        ));
    }
    let entries = ring_entries(conns)?;
    probe()?;
    let mut rt = monoio::RuntimeBuilder::<monoio::IoUringDriver>::new()
        .with_entries(entries)
        .uring_builder(ring_builder())
        .enable_timer()
        .build()?;
    rt.block_on(session(
        addr,
        conns,
        tls.as_ref(),
        timeout,
        handler,
        on_ready,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ring_holds_an_operation_a_cancel_and_a_close_per_connection_plus_the_park_timeout() {
        assert_eq!(ring_entries(0).unwrap(), 1);
        assert_eq!(ring_entries(1).unwrap(), 4);
        assert_eq!(ring_entries(21).unwrap(), 64);
        assert_eq!(ring_entries(22).unwrap(), 128);
        assert_eq!(ring_entries(MAX_CONNS).unwrap(), 32768);
        let err = ring_entries(MAX_CONNS + 1).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidInput);
        assert_eq!(
            ring_entries(usize::MAX).unwrap_err().kind(),
            io::ErrorKind::InvalidInput
        );
    }

    fn sweep<'a>(steps: &'a [Cell<u64>], canceller: &'a mut Canceller) -> Sweep<'a, u8> {
        Sweep {
            steps,
            seen: steps.iter().map(Cell::get).collect(),
            left: steps.len(),
            out: Vec::new(),
            err: None,
            canceller,
        }
    }

    #[test]
    fn a_connection_with_no_step_between_two_ticks_times_the_run_out() {
        let steps = [Cell::new(0), Cell::new(0)];
        let mut canceller = Canceller::new();
        let mut s = sweep(&steps, &mut canceller);
        steps[0].set(1);
        assert!(!s.step(Event::Tick));
        assert_eq!(s.err.unwrap().kind(), io::ErrorKind::TimedOut);
    }

    #[test]
    fn progressing_and_finished_connections_never_time_out() {
        let steps = [Cell::new(0), Cell::new(0)];
        let mut canceller = Canceller::new();
        let mut s = sweep(&steps, &mut canceller);
        // Connection 1 finishes and stays silent; connection 0 keeps stepping.
        assert!(!s.step(Event::Done(1, Ok(7))));
        for n in 1..=3 {
            steps[0].set(n);
            assert!(!s.step(Event::Tick));
        }
        assert!(s.err.is_none());
        assert!(s.step(Event::Done(0, Ok(9))));
        assert_eq!(s.out, [7, 9]);
    }

    #[test]
    fn the_first_error_wins_and_the_rest_are_still_awaited() {
        let steps = [Cell::new(0), Cell::new(0), Cell::new(0)];
        let mut canceller = Canceller::new();
        let mut s = sweep(&steps, &mut canceller);
        let refused = io::ErrorKind::ConnectionRefused;
        assert!(!s.step(Event::Done(2, Err(refused.into()))));
        assert!(!s.step(Event::Tick));
        assert!(!s.step(Event::Done(0, Err(io::Error::from_raw_os_error(125)))));
        assert!(s.step(Event::Done(1, Ok(1))));
        assert_eq!(s.err.unwrap().kind(), refused);
    }
}

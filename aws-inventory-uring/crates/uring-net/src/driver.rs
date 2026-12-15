use std::collections::{HashMap, VecDeque};
use std::io::{self, IoSlice, Write as _};
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, TcpStream};
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll, Waker};
use std::thread;

use bytes::BytesMut;
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::sync::oneshot;

use crate::bufpool::{BufPoolConfig, OwnedBuf};
use crate::reactor::{Completion, CompletionKind, ConnId, IoError, ReactorConfig, UringReactor};

const WAKE_PEER: SocketAddr = SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::LOCALHOST, 0));
const CONN_ERROR: &str = "uring connection error";

#[derive(Clone)]
pub struct DriverConfig {
    pub reactor: ReactorConfig,
    pub read_high_water: usize,
    pub write_high_water: usize,
}

impl Default for DriverConfig {
    fn default() -> Self {
        Self {
            reactor: ReactorConfig {
                buf_pool: BufPoolConfig::new(8192, 16_384),
                register_buffers: false,
                ..ReactorConfig::default()
            },
            read_high_water: 262_144,
            write_high_water: 262_144,
        }
    }
}

pub struct Counters {
    connects: AtomicU64,
    bytes_sent: AtomicU64,
    bytes_received: AtomicU64,
    wakes: AtomicU64,
}

impl Counters {
    fn snapshot(&self) -> DriverStats {
        DriverStats {
            connects: self.connects.load(Ordering::Relaxed),
            bytes_sent: self.bytes_sent.load(Ordering::Relaxed),
            bytes_received: self.bytes_received.load(Ordering::Relaxed),
            wakes: self.wakes.load(Ordering::Relaxed),
        }
    }
}

type ConnectReply = oneshot::Sender<Result<(ConnId, Arc<ConnShared>), IoError>>;

enum Command {
    Connect {
        addr: SocketAddr,
        reply: ConnectReply,
    },
    Adopt {
        fd: OwnedFd,
        peer_addr: SocketAddr,
        reply: ConnectReply,
    },
    Send {
        conn: ConnId,
        data: Vec<u8>,
    },
    ResumeRead {
        conn: ConnId,
    },
    Close {
        conn: ConnId,
    },
}

#[derive(Default)]
struct ConnIo {
    rx: BytesMut,
    rx_closed: bool,
    rx_paused: bool,
    error: Option<io::ErrorKind>,
    read_waker: Option<Waker>,
    write_waker: Option<Waker>,
    tx_queued: usize,
}

struct ConnShared {
    peer_addr: SocketAddr,
    io: Mutex<ConnIo>,
}

impl ConnShared {
    fn new(peer_addr: SocketAddr) -> Self {
        Self {
            peer_addr,
            io: Mutex::new(ConnIo::default()),
        }
    }
}

fn lock_conn_io(lock: &Mutex<ConnIo>) -> MutexGuard<'_, ConnIo> {
    lock.lock().unwrap_or_else(PoisonError::into_inner)
}

struct ConnSend {
    data: Vec<u8>,
    in_ring: usize,
}

struct DriverConn {
    shared: Arc<ConnShared>,
    tx_queue: VecDeque<Vec<u8>>,
    send: Option<ConnSend>,
    recv_armed: bool,
}

impl DriverConn {
    fn new(shared: Arc<ConnShared>) -> Self {
        Self {
            shared,
            tx_queue: VecDeque::new(),
            send: None,
            recv_armed: false,
        }
    }
}

struct DriverShared {
    cmd_tx: Sender<Command>,
    wake_tx: Mutex<UnixStream>,
    sleeping: Arc<AtomicBool>,
    counters: Arc<Counters>,
    read_high_water: usize,
    write_high_water: usize,
}

impl DriverShared {
    fn dispatch(&self, command: Command) {
        let _ = self.cmd_tx.send(command);
        if self.sleeping.swap(false, Ordering::AcqRel) {
            let mut wake = self.wake_tx.lock().unwrap_or_else(PoisonError::into_inner);
            let _ = wake.write(&[1]);
        }
    }
}

impl Drop for DriverShared {
    fn drop(&mut self) {
        let mut wake = self.wake_tx.lock().unwrap_or_else(PoisonError::into_inner);
        let _ = wake.write(&[1]);
    }
}

#[derive(Clone)]
pub struct UringDriver {
    shared: Arc<DriverShared>,
}

impl UringDriver {
    pub fn start(config: DriverConfig) -> Result<Self, IoError> {
        let (cmd_tx, cmd_rx) = channel::<Command>();
        let (wake_tx, wake_rx) = UnixStream::pair()?;
        let wake_fd: OwnedFd = wake_rx.into();
        let counters = Arc::new(Counters {
            connects: AtomicU64::new(0),
            bytes_sent: AtomicU64::new(0),
            bytes_received: AtomicU64::new(0),
            wakes: AtomicU64::new(0),
        });
        let sleeping = Arc::new(AtomicBool::new(false));
        let (startup_tx, startup_rx) = channel::<Result<(), IoError>>();
        let read_high_water = config.read_high_water;
        let write_high_water = config.write_high_water;
        let thread_counters = Arc::clone(&counters);
        let thread_sleeping = Arc::clone(&sleeping);

        thread::Builder::new()
            .name("uring-driver".to_owned())
            .spawn(move || {
                driver_loop(
                    config,
                    cmd_rx,
                    wake_fd,
                    startup_tx,
                    thread_counters,
                    thread_sleeping,
                )
            })?;

        let startup = startup_rx.recv().map_err(|_| {
            IoError::Os(io::Error::other(
                "driver thread exited before startup completed",
            ))
        })?;
        startup?;

        Ok(Self {
            shared: Arc::new(DriverShared {
                cmd_tx,
                wake_tx: Mutex::new(wake_tx),
                sleeping,
                counters,
                read_high_water,
                write_high_water,
            }),
        })
    }

    pub fn stats(&self) -> DriverStats {
        self.shared.counters.snapshot()
    }

    pub async fn connect(&self, addr: SocketAddr) -> Result<UringTcp, IoError> {
        let (reply_tx, reply_rx) = oneshot::channel();
        self.shared.dispatch(Command::Connect {
            addr,
            reply: reply_tx,
        });
        let (conn, conn_shared) = reply_rx.await.map_err(driver_gone)??;
        Ok(self.build_tcp(conn, conn_shared))
    }

    pub async fn adopt(&self, stream: TcpStream) -> Result<UringTcp, IoError> {
        let peer_addr = stream.peer_addr()?;
        let fd: OwnedFd = stream.into();
        let (reply_tx, reply_rx) = oneshot::channel();
        self.shared.dispatch(Command::Adopt {
            fd,
            peer_addr,
            reply: reply_tx,
        });
        let (conn, conn_shared) = reply_rx.await.map_err(driver_gone)??;
        Ok(self.build_tcp(conn, conn_shared))
    }

    fn build_tcp(&self, conn: ConnId, conn_shared: Arc<ConnShared>) -> UringTcp {
        UringTcp {
            conn,
            driver: Arc::clone(&self.shared),
            conn_shared,
            read_high_water: self.shared.read_high_water,
            write_high_water: self.shared.write_high_water,
            close_sent: AtomicBool::new(false),
        }
    }
}

fn driver_gone(_err: oneshot::error::RecvError) -> IoError {
    IoError::Os(io::Error::other(
        "driver thread dropped the connection reply",
    ))
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DriverStats {
    pub connects: u64,
    pub bytes_sent: u64,
    pub bytes_received: u64,
    pub wakes: u64,
}

pub struct UringTcp {
    conn: ConnId,
    driver: Arc<DriverShared>,
    conn_shared: Arc<ConnShared>,
    read_high_water: usize,
    write_high_water: usize,
    close_sent: AtomicBool,
}

impl UringTcp {
    #[must_use]
    pub fn peer_addr(&self) -> SocketAddr {
        self.conn_shared.peer_addr
    }

    fn queue_write(&self, cx: &mut Context<'_>, data: Vec<u8>) -> Poll<io::Result<usize>> {
        let len = data.len();
        let mut guard = lock_conn_io(&self.conn_shared.io);
        if let Some(kind) = guard.error {
            return Poll::Ready(Err(io::Error::new(kind, CONN_ERROR)));
        }
        if guard.tx_queued >= self.write_high_water {
            guard.write_waker = Some(cx.waker().clone());
            return Poll::Pending;
        }
        guard.tx_queued = guard.tx_queued.saturating_add(len);
        drop(guard);
        self.driver.dispatch(Command::Send {
            conn: self.conn,
            data,
        });
        Poll::Ready(Ok(len))
    }
}

impl Drop for UringTcp {
    fn drop(&mut self) {
        if !self.close_sent.swap(true, Ordering::AcqRel) {
            self.driver.dispatch(Command::Close { conn: self.conn });
        }
    }
}

impl AsyncRead for UringTcp {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        let mut guard = lock_conn_io(&this.conn_shared.io);
        let take = buf.remaining().min(guard.rx.len());
        if take == 0 {
            if let Some(kind) = guard.error {
                return Poll::Ready(Err(io::Error::new(kind, CONN_ERROR)));
            }
            if guard.rx_closed {
                return Poll::Ready(Ok(()));
            }
            guard.read_waker = Some(cx.waker().clone());
            drop(guard);
            this.driver
                .dispatch(Command::ResumeRead { conn: this.conn });
            return Poll::Pending;
        }
        let chunk = guard.rx.split_to(take);
        let resume = guard.rx_paused && guard.rx.len() < this.read_high_water;
        if resume {
            guard.rx_paused = false;
        }
        drop(guard);
        if resume {
            this.driver
                .dispatch(Command::ResumeRead { conn: this.conn });
        }
        buf.put_slice(&chunk);
        Poll::Ready(Ok(()))
    }
}

impl AsyncWrite for UringTcp {
    fn poll_write(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        data: &[u8],
    ) -> Poll<io::Result<usize>> {
        self.get_mut().queue_write(cx, data.to_vec())
    }

    fn poll_write_vectored(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buffers: &[IoSlice<'_>],
    ) -> Poll<io::Result<usize>> {
        let this = self.get_mut();
        let mut data = Vec::new();
        for buffer in buffers {
            data.extend_from_slice(buffer);
        }
        this.queue_write(cx, data)
    }

    fn is_write_vectored(&self) -> bool {
        true
    }

    fn poll_flush(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Poll::Ready(Ok(()))
    }

    fn poll_shutdown(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        if !this.close_sent.swap(true, Ordering::AcqRel) {
            this.driver.dispatch(Command::Close { conn: this.conn });
        }
        Poll::Ready(Ok(()))
    }
}

struct DriverState {
    reactor: UringReactor,
    read_high_water: usize,
    write_high_water: usize,
    cmd_rx: Receiver<Command>,
    wake_conn: ConnId,
    conns: HashMap<ConnId, DriverConn>,
    pending_replies: HashMap<ConnId, ConnectReply>,
    starved_reads: VecDeque<ConnId>,
    starved_sends: VecDeque<ConnId>,
    counters: Arc<Counters>,
    sleeping: Arc<AtomicBool>,
    disconnected: bool,
    data_conns: usize,
}

fn driver_loop(
    config: DriverConfig,
    cmd_rx: Receiver<Command>,
    wake_fd: OwnedFd,
    startup_tx: Sender<Result<(), IoError>>,
    counters: Arc<Counters>,
    sleeping: Arc<AtomicBool>,
) {
    match build_driver_state(config, cmd_rx, wake_fd, counters, sleeping) {
        Ok(mut state) => {
            let _ = startup_tx.send(Ok(()));
            run_driver(&mut state);
        }
        Err(err) => {
            let _ = startup_tx.send(Err(err));
        }
    }
}

fn build_driver_state(
    config: DriverConfig,
    cmd_rx: Receiver<Command>,
    wake_fd: OwnedFd,
    counters: Arc<Counters>,
    sleeping: Arc<AtomicBool>,
) -> Result<DriverState, IoError> {
    let read_high_water = config.read_high_water;
    let write_high_water = config.write_high_water;
    let mut reactor = UringReactor::new(config.reactor)?;
    let wake_conn = reactor.adopt_stream(wake_fd, WAKE_PEER)?;
    let mut state = DriverState {
        reactor,
        read_high_water,
        write_high_water,
        cmd_rx,
        wake_conn,
        conns: HashMap::new(),
        pending_replies: HashMap::new(),
        starved_reads: VecDeque::new(),
        starved_sends: VecDeque::new(),
        counters,
        sleeping,
        disconnected: false,
        data_conns: 0,
    };
    state.conns.insert(
        wake_conn,
        DriverConn::new(Arc::new(ConnShared::new(WAKE_PEER))),
    );
    state.arm_recv(wake_conn);
    Ok(state)
}

fn run_driver(state: &mut DriverState) {
    let mut completions: Vec<Completion> = Vec::new();
    loop {
        state.sleeping.store(true, Ordering::Release);
        if state.drain_commands() {
            break;
        }
        if state.reactor.run_once(1, &mut completions).is_err() {
            break;
        }
        state.sleeping.store(false, Ordering::Release);
        state.handle_completions(&mut completions);
        state.retry_starved();
    }
}

impl DriverState {
    fn drain_commands(&mut self) -> bool {
        loop {
            match self.cmd_rx.try_recv() {
                Ok(command) => self.handle_command(command),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.disconnected = true;
                    break;
                }
            }
        }
        self.disconnected && self.data_conns == 0
    }

    fn handle_command(&mut self, command: Command) {
        match command {
            Command::Connect { addr, reply } => match self.reactor.submit_connect(addr) {
                Ok((conn, _op_id)) => {
                    self.pending_replies.insert(conn, reply);
                }
                Err(err) => {
                    let _ = reply.send(Err(err));
                }
            },
            Command::Adopt {
                fd,
                peer_addr,
                reply,
            } => match self.reactor.adopt_stream(fd, peer_addr) {
                Ok(conn) => {
                    let shared = self.register_conn(conn, peer_addr);
                    let _ = reply.send(Ok((conn, shared)));
                }
                Err(err) => {
                    let _ = reply.send(Err(err));
                }
            },
            Command::Send { conn, data } => {
                if let Some(dc) = self.conns.get_mut(&conn) {
                    dc.tx_queue.push_back(data);
                }
                self.pump_send(conn);
            }
            Command::ResumeRead { conn } => {
                let needs_arm = self.conns.get(&conn).is_some_and(|dc| !dc.recv_armed);
                if needs_arm {
                    self.arm_recv(conn);
                }
            }
            Command::Close { conn } => {
                let _ = self.reactor.submit_close(conn);
                if self.conns.remove(&conn).is_some() {
                    self.data_conns = self.data_conns.saturating_sub(1);
                }
            }
        }
    }

    fn register_conn(&mut self, conn: ConnId, peer_addr: SocketAddr) -> Arc<ConnShared> {
        self.counters.connects.fetch_add(1, Ordering::Relaxed);
        let shared = Arc::new(ConnShared::new(peer_addr));
        self.conns
            .insert(conn, DriverConn::new(Arc::clone(&shared)));
        self.data_conns = self.data_conns.saturating_add(1);
        self.arm_recv(conn);
        shared
    }

    fn arm_recv(&mut self, conn: ConnId) -> bool {
        if self.reactor.buf_pool().available() < 2 {
            self.starved_reads.push_back(conn);
            return false;
        }
        match self.reactor.acquire_buf() {
            Err(_) => {
                self.starved_reads.push_back(conn);
                false
            }
            Ok(buf) => match self.reactor.submit_recv(conn, buf) {
                Ok(_) => {
                    if let Some(dc) = self.conns.get_mut(&conn) {
                        dc.recv_armed = true;
                    }
                    true
                }
                Err((_, _)) => {
                    self.starved_reads.push_back(conn);
                    false
                }
            },
        }
    }

    fn pump_send(&mut self, conn: ConnId) {
        if let Some(dc) = self.conns.get_mut(&conn)
            && dc.send.is_none()
            && let Some(data) = dc.tx_queue.pop_front()
        {
            dc.send = Some(ConnSend { data, in_ring: 0 });
        }
        self.submit_send_chunk(conn);
    }

    fn idle_chunk_len(&self, conn: ConnId) -> Option<usize> {
        let dc = self.conns.get(&conn)?;
        let send = dc.send.as_ref()?;
        if send.in_ring != 0 || send.data.is_empty() {
            return None;
        }
        Some(send.data.len().min(self.reactor.buf_pool().buf_size()))
    }

    fn submit_send_chunk(&mut self, conn: ConnId) {
        let Some(chunk_len) = self.idle_chunk_len(conn) else {
            return;
        };
        let Ok(mut buf) = self.reactor.acquire_buf() else {
            self.starved_sends.push_back(conn);
            return;
        };
        let Some(send) = self.conns.get_mut(&conn).and_then(|dc| dc.send.as_mut()) else {
            return;
        };
        if send.data.len() < chunk_len {
            return;
        }
        if buf.extend_from_slice(&send.data[..chunk_len]).is_err() {
            self.starved_sends.push_back(conn);
            return;
        }
        send.in_ring = chunk_len;
        match self.reactor.submit_send(conn, buf) {
            Ok(_) => {}
            Err((_, IoError::RingFull)) => {
                send.in_ring = 0;
                self.starved_sends.push_back(conn);
            }
            Err((_, _)) => {
                send.in_ring = 0;
            }
        }
    }

    fn handle_completions(&mut self, completions: &mut Vec<Completion>) {
        while let Some(completion) = completions.pop() {
            self.handle_completion(completion);
        }
    }

    fn handle_completion(&mut self, completion: Completion) {
        match completion.kind {
            CompletionKind::Connect { conn, result } => self.finish_connect(conn, result),
            CompletionKind::Recv { conn, buf, result } => self.finish_recv(conn, buf, result),
            CompletionKind::Send { conn, buf, result } => self.finish_send(conn, buf, result),
            CompletionKind::Close { .. } => {}
            CompletionKind::Timeout { .. } => {}
            CompletionKind::Cancel { .. } => {}
        }
    }

    fn finish_connect(&mut self, conn: ConnId, result: Result<(), IoError>) {
        let Some(reply) = self.pending_replies.remove(&conn) else {
            return;
        };
        match result {
            Ok(()) => {
                let peer_addr = self
                    .reactor
                    .peer_addr(conn)
                    .unwrap_or_else(|| SocketAddr::from(([0, 0, 0, 1], 0)));
                let shared = self.register_conn(conn, peer_addr);
                let _ = reply.send(Ok((conn, shared)));
            }
            Err(err) => {
                let _ = reply.send(Err(err));
            }
        }
    }

    fn finish_recv(&mut self, conn: ConnId, buf: OwnedBuf, result: Result<usize, IoError>) {
        if conn == self.wake_conn {
            let woke = matches!(result, Ok(sent) if sent > 0);
            drop(buf);
            if woke {
                self.counters.wakes.fetch_add(1, Ordering::Relaxed);
            }
            if let Some(dc) = self.conns.get_mut(&conn) {
                dc.recv_armed = false;
            }
            self.arm_recv(conn);
            return;
        }
        let Some(dc) = self.conns.get_mut(&conn) else {
            drop(buf);
            return;
        };
        match result {
            Ok(0) => {
                let waker = {
                    let mut io = lock_conn_io(&dc.shared.io);
                    io.rx_closed = true;
                    io.read_waker.take()
                };
                wake_optional(waker);
                dc.recv_armed = false;
            }
            Ok(sent) => {
                let received = buf.readable();
                self.counters
                    .bytes_received
                    .fetch_add(sent as u64, Ordering::Relaxed);
                let (waker, paused) = {
                    let mut io = lock_conn_io(&dc.shared.io);
                    io.rx.extend_from_slice(received);
                    let paused = io.rx.len() >= self.read_high_water;
                    if paused {
                        io.rx_paused = true;
                    }
                    (io.read_waker.take(), paused)
                };
                wake_optional(waker);
                dc.recv_armed = false;
            }
            Err(err) => {
                let kind = io_error_kind(&err);
                let wakers = {
                    let mut io = lock_conn_io(&dc.shared.io);
                    io.error = Some(kind);
                    (io.read_waker.take(), io.write_waker.take())
                };
                wake_optional(wakers.0);
                wake_optional(wakers.1);
                dc.recv_armed = false;
            }
        }
    }

    fn finish_send(&mut self, conn: ConnId, buf: OwnedBuf, result: Result<usize, IoError>) {
        drop(buf);
        if let Some(dc) = self.conns.get_mut(&conn) {
            match result {
                Ok(sent) => {
                    self.counters
                        .bytes_sent
                        .fetch_add(sent as u64, Ordering::Relaxed);
                    let waker = {
                        let mut io = lock_conn_io(&dc.shared.io);
                        io.tx_queued = io.tx_queued.saturating_sub(sent);
                        if io.tx_queued < self.write_high_water {
                            io.write_waker.take()
                        } else {
                            None
                        }
                    };
                    wake_optional(waker);
                    if let Some(send) = dc.send.as_mut() {
                        let cut = sent.min(send.data.len());
                        send.data.drain(..cut);
                        send.in_ring = 0;
                        if send.data.is_empty() {
                            dc.send = None;
                        }
                    }
                }
                Err(err) => {
                    let kind = io_error_kind(&err);
                    let wakers = {
                        let mut io = lock_conn_io(&dc.shared.io);
                        io.error = Some(kind);
                        (io.read_waker.take(), io.write_waker.take())
                    };
                    wake_optional(wakers.0);
                    wake_optional(wakers.1);
                    dc.send = None;
                    dc.tx_queue.clear();
                }
            }
        }
        self.pump_send(conn);
    }

    fn retry_starved(&mut self) {
        let reads: Vec<ConnId> = self.starved_reads.drain(..).collect();
        for conn in reads {
            self.arm_recv(conn);
        }
        let sends: Vec<ConnId> = self.starved_sends.drain(..).collect();
        for conn in sends {
            if self.conns.contains_key(&conn) {
                self.pump_send(conn);
            }
        }
    }
}

fn wake_optional(waker: Option<Waker>) {
    if let Some(waker) = waker {
        waker.wake_by_ref();
    }
}

fn io_error_kind(err: &IoError) -> io::ErrorKind {
    match err {
        IoError::Os(io_err) => io_err.kind(),
        _ => io::ErrorKind::ConnectionReset,
    }
}
#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream};

    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    use super::*;

    const ECHO_BUF: usize = 16 * 1024;

    fn io_error(err: IoError) -> io::Error {
        match err {
            IoError::Os(io_err) => io_err,
            _ => io::Error::other(err.to_string()),
        }
    }

    fn pattern(len: usize) -> Vec<u8> {
        let mut data = Vec::with_capacity(len);
        for i in 0..len {
            let mixed = (((i as u64).wrapping_mul(2_654_435_761) >> 24) as u8) ^ (i as u8);
            data.push(mixed);
        }
        data
    }

    fn spawn_echo_server(listener: TcpListener) {
        thread::spawn(move || {
            for accepted in listener.incoming() {
                let Ok(mut stream) = accepted else {
                    continue;
                };
                thread::spawn(move || {
                    let mut buf = [0u8; ECHO_BUF];
                    loop {
                        match stream.read(&mut buf) {
                            Ok(0) => break,
                            Ok(n) => {
                                if stream.write_all(&buf[..n]).is_err() {
                                    break;
                                }
                            }
                            Err(err) if err.kind() == io::ErrorKind::Interrupted => continue,
                            Err(_) => break,
                        }
                    }
                });
            }
        });
    }

    async fn echo_round_trip(
        driver: &UringDriver,
        addr: SocketAddr,
        payload: &[u8],
    ) -> Result<bool, io::Error> {
        let mut tcp = driver.connect(addr).await.map_err(io_error)?;
        let (mut reader, mut writer) = tokio::io::split(&mut tcp);
        let mut echoed = vec![0u8; payload.len()];
        let (read_result, write_result) =
            tokio::join!(reader.read_exact(&mut echoed), writer.write_all(payload));
        read_result?;
        write_result?;
        Ok(echoed == payload)
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn echo_round_trips_one_mebibyte() -> Result<(), Box<dyn std::error::Error>> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let addr = listener.local_addr()?;
        spawn_echo_server(listener);

        let driver = UringDriver::start(DriverConfig::default())?;
        let mut tcp = driver.connect(addr).await?;
        assert_eq!(tcp.peer_addr(), addr);

        let payload = pattern(1024 * 1024);
        let (mut reader, mut writer) = tokio::io::split(&mut tcp);
        let mut echoed = vec![0u8; payload.len()];
        let (read_result, write_result) =
            tokio::join!(reader.read_exact(&mut echoed), writer.write_all(&payload));
        read_result?;
        write_result?;
        assert_eq!(echoed, payload);
        Ok(())
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn peer_close_reads_end_of_stream() -> Result<(), Box<dyn std::error::Error>> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let addr = listener.local_addr()?;
        thread::spawn(move || {
            if let Ok((mut stream, _peer)) = listener.accept() {
                let _ = stream.write_all(b"hello");
                let _ = stream.shutdown(std::net::Shutdown::Write);
            }
        });

        let driver = UringDriver::start(DriverConfig::default())?;
        let mut tcp = driver.connect(addr).await?;
        let mut head = [0u8; 5];
        tcp.read_exact(&mut head).await?;
        assert_eq!(&head, b"hello");
        let mut tail = [0u8; 16];
        let tail_len = tcp.read(&mut tail).await?;
        assert_eq!(tail_len, 0);
        Ok(())
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn refused_connect_reports_error() -> Result<(), Box<dyn std::error::Error>> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let addr = listener.local_addr()?;
        drop(listener);

        let driver = UringDriver::start(DriverConfig::default())?;
        let result = driver.connect(addr).await;
        assert!(result.is_err());
        Ok(())
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn two_hundred_connections_echo_concurrently() -> Result<(), Box<dyn std::error::Error>> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let addr = listener.local_addr()?;
        spawn_echo_server(listener);

        let driver = UringDriver::start(DriverConfig::default())?;
        let mut tasks = Vec::with_capacity(200);
        for index in 0..200usize {
            let driver = driver.clone();
            tasks.push(tokio::spawn(async move {
                let mut payload = pattern(4096);
                payload.rotate_left(index % 4096);
                echo_round_trip(&driver, addr, &payload).await
            }));
        }
        for task in tasks {
            assert!(task.await??);
        }
        Ok(())
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn slow_reader_applies_backpressure_without_loss()
    -> Result<(), Box<dyn std::error::Error>> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let addr = listener.local_addr()?;
        let payload = pattern(4 * 1024 * 1024);
        let server_payload = payload.clone();
        thread::spawn(move || {
            if let Ok((mut stream, _peer)) = listener.accept() {
                let _ = stream.write_all(&server_payload);
                let _ = stream.shutdown(std::net::Shutdown::Write);
            }
        });

        let config = DriverConfig {
            reactor: DriverConfig::default().reactor,
            read_high_water: 65_536,
            write_high_water: 262_144,
        };
        let driver = UringDriver::start(config)?;
        let mut tcp = driver.connect(addr).await?;
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        let mut received = Vec::with_capacity(payload.len());
        tcp.read_to_end(&mut received).await?;
        assert_eq!(received, payload);
        Ok(())
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn small_pool_still_serves_many_connections() -> Result<(), Box<dyn std::error::Error>> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let addr = listener.local_addr()?;
        spawn_echo_server(listener);

        let config = DriverConfig {
            reactor: ReactorConfig {
                buf_pool: BufPoolConfig::new(8, 16_384),
                register_buffers: false,
                ..ReactorConfig::default()
            },
            read_high_water: 262_144,
            write_high_water: 262_144,
        };
        let driver = UringDriver::start(config)?;
        let mut tasks = Vec::with_capacity(64);
        for _ in 0..64usize {
            let driver = driver.clone();
            tasks.push(tokio::spawn(async move {
                echo_round_trip(&driver, addr, &pattern(64 * 1024)).await
            }));
        }
        for task in tasks {
            assert!(task.await??);
        }
        Ok(())
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn adopted_std_stream_echoes() -> Result<(), Box<dyn std::error::Error>> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let addr = listener.local_addr()?;
        spawn_echo_server(listener);

        let driver = UringDriver::start(DriverConfig::default())?;
        let stream = TcpStream::connect(addr)?;
        stream.set_nonblocking(true)?;
        let mut tcp = driver.adopt(stream).await?;
        assert_eq!(tcp.peer_addr(), addr);

        let payload = pattern(64 * 1024);
        let (mut reader, mut writer) = tokio::io::split(&mut tcp);
        let mut echoed = vec![0u8; payload.len()];
        let (read_result, write_result) =
            tokio::join!(reader.read_exact(&mut echoed), writer.write_all(&payload));
        read_result?;
        write_result?;
        assert_eq!(echoed, payload);
        Ok(())
    }
}

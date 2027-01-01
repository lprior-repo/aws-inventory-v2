use std::collections::{HashMap, VecDeque};
#[cfg(unix)]
use std::io::Write as _;
use std::io::{self, IoSlice};
#[cfg(unix)]
use std::net::{Ipv4Addr, SocketAddrV4};
use std::net::{SocketAddr, TcpStream};
#[cfg(unix)]
use std::os::unix::net::UnixStream;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll, Waker};
use std::thread;

use bytes::{Buf, Bytes, BytesMut};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::sync::oneshot;

use crate::bufpool::{BufPoolConfig, OwnedBuf};
#[cfg(windows)]
use crate::reactor::ReactorWaker;
use crate::reactor::{
    Completion, CompletionKind, ConnId, IoError, OpId, OwnedStream, ReactorConfig, UringReactor,
};

#[cfg(unix)]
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

struct ConnectReply {
    sender: oneshot::Sender<Result<UringTcp, IoError>>,
    driver: UringDriver,
}

enum Command {
    Connect {
        addr: SocketAddr,
        reply: ConnectReply,
    },
    Adopt {
        fd: OwnedStream,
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
    data: Bytes,
    op: Option<OpId>,
    queued: bool,
}

#[derive(Default)]
enum ReadState {
    #[default]
    Idle,
    Queued,
    Armed(OpId),
}

struct DriverConn {
    shared: Arc<ConnShared>,
    tx_queue: VecDeque<Vec<u8>>,
    send: Option<ConnSend>,
    read: ReadState,
}

impl DriverConn {
    fn new(shared: Arc<ConnShared>) -> Self {
        Self {
            shared,
            tx_queue: VecDeque::new(),
            send: None,
            read: ReadState::Idle,
        }
    }
}

struct DriverShared {
    cmd_tx: Sender<Command>,
    #[cfg(unix)]
    wake_tx: Mutex<UnixStream>,
    #[cfg(windows)]
    waker: ReactorWaker,
    sleeping: Arc<AtomicBool>,
    counters: Arc<Counters>,
    read_high_water: usize,
    write_high_water: usize,
}

impl DriverShared {
    fn dispatch(&self, command: Command) -> io::Result<()> {
        self.dispatch_with_status(command)
            .map_err(|(error, _)| error)
    }

    fn dispatch_with_status(&self, command: Command) -> Result<(), (io::Error, bool)> {
        self.cmd_tx
            .send(command)
            .map_err(|_| (io::Error::from(io::ErrorKind::BrokenPipe), false))?;
        if self.sleeping.swap(false, Ordering::AcqRel)
            && let Err(error) = self.wake()
        {
            self.sleeping.store(true, Ordering::Release);
            return Err((error, true));
        }
        Ok(())
    }

    #[cfg(unix)]
    fn wake(&self) -> io::Result<()> {
        let mut wake = self.wake_tx.lock().unwrap_or_else(PoisonError::into_inner);
        match wake.write_all(&[1]) {
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => Ok(()),
            result => result,
        }
    }

    #[cfg(windows)]
    fn wake(&self) -> io::Result<()> {
        self.waker.wake()
    }
}

impl Drop for DriverShared {
    fn drop(&mut self) {
        drop(std::mem::replace(&mut self.cmd_tx, channel().0));
        drop(self.wake());
    }
}

#[derive(Clone)]
pub struct UringDriver {
    shared: Arc<DriverShared>,
}

impl UringDriver {
    pub fn start(config: DriverConfig) -> Result<Self, IoError> {
        let (cmd_tx, cmd_rx) = channel::<Command>();
        #[cfg(unix)]
        let (wake_tx, wake_rx) = UnixStream::pair()?;
        #[cfg(unix)]
        wake_tx.set_nonblocking(true)?;
        #[cfg(unix)]
        let wake_fd: OwnedStream = wake_rx.into();
        let counters = Arc::new(Counters {
            connects: AtomicU64::new(0),
            bytes_sent: AtomicU64::new(0),
            bytes_received: AtomicU64::new(0),
            wakes: AtomicU64::new(0),
        });
        let sleeping = Arc::new(AtomicBool::new(false));
        let (startup_tx, startup_rx) = channel::<Result<Startup, IoError>>();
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
                    #[cfg(unix)]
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
        #[cfg(unix)]
        startup?;
        #[cfg(windows)]
        let waker = startup?;

        Ok(Self {
            shared: Arc::new(DriverShared {
                cmd_tx,
                #[cfg(unix)]
                wake_tx: Mutex::new(wake_tx),
                #[cfg(windows)]
                waker,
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
            reply: ConnectReply {
                sender: reply_tx,
                driver: self.clone(),
            },
        })?;
        reply_rx.await.map_err(driver_gone)?
    }

    pub async fn adopt(&self, stream: TcpStream) -> Result<UringTcp, IoError> {
        let peer_addr = stream.peer_addr()?;
        let fd: OwnedStream = stream.into();
        let (reply_tx, reply_rx) = oneshot::channel();
        self.shared.dispatch(Command::Adopt {
            fd,
            peer_addr,
            reply: ConnectReply {
                sender: reply_tx,
                driver: self.clone(),
            },
        })?;
        reply_rx.await.map_err(driver_gone)?
    }

    fn build_tcp(&self, conn: ConnId, conn_shared: Arc<ConnShared>) -> UringTcp {
        UringTcp {
            conn,
            driver: Arc::clone(&self.shared),
            conn_shared,
            read_high_water: self.shared.read_high_water,
            write_high_water: self.shared.write_high_water,
            closed: false,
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
    closed: bool,
}

impl UringTcp {
    #[must_use]
    pub fn peer_addr(&self) -> SocketAddr {
        self.conn_shared.peer_addr
    }

    fn queue_write(
        &self,
        cx: &mut Context<'_>,
        len: usize,
        copy: impl FnOnce(usize) -> Vec<u8>,
    ) -> Poll<io::Result<usize>> {
        if self.closed {
            return Poll::Ready(Err(io::ErrorKind::BrokenPipe.into()));
        }
        if len == 0 {
            return Poll::Ready(Ok(0));
        }
        let mut guard = lock_conn_io(&self.conn_shared.io);
        if let Some(kind) = guard.error {
            return Poll::Ready(Err(io::Error::new(kind, CONN_ERROR)));
        }
        if guard.tx_queued >= self.write_high_water {
            guard.write_waker = Some(cx.waker().clone());
            return Poll::Pending;
        }
        let len = len.min(self.write_high_water.saturating_sub(guard.tx_queued));
        guard.tx_queued = guard.tx_queued.saturating_add(len);
        drop(guard);
        let dispatch = self.driver.dispatch_with_status(Command::Send {
            conn: self.conn,
            data: copy(len),
        });
        if let Err(error) = settle_write_dispatch(
            &mut lock_conn_io(&self.conn_shared.io).tx_queued,
            len,
            dispatch,
        ) {
            let mut guard = lock_conn_io(&self.conn_shared.io);
            if let Some(waker) = guard.write_waker.take() {
                waker.wake();
            }
            return Poll::Ready(Err(error));
        }
        Poll::Ready(Ok(len))
    }

    fn close(&mut self) -> io::Result<()> {
        if !self.closed {
            self.closed = true;
            self.driver.dispatch(Command::Close { conn: self.conn })?;
        }
        Ok(())
    }
}

impl Drop for UringTcp {
    fn drop(&mut self) {
        drop(self.close());
    }
}

impl AsyncRead for UringTcp {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        if buf.remaining() == 0 || this.closed {
            return Poll::Ready(Ok(()));
        }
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
                .dispatch(Command::ResumeRead { conn: this.conn })?;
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
                .dispatch(Command::ResumeRead { conn: this.conn })?;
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
        self.get_mut()
            .queue_write(cx, data.len(), |len| data[..len].to_vec())
    }

    fn poll_write_vectored(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buffers: &[IoSlice<'_>],
    ) -> Poll<io::Result<usize>> {
        let this = self.get_mut();
        let len = buffers
            .iter()
            .fold(0usize, |n, b| n.saturating_add(b.len()));
        this.queue_write(cx, len, |limit| {
            let mut data = Vec::with_capacity(limit);
            for buffer in buffers {
                let left = limit.saturating_sub(data.len());
                if left == 0 {
                    break;
                }
                data.extend_from_slice(&buffer[..left.min(buffer.len())]);
            }
            data
        })
    }

    fn is_write_vectored(&self) -> bool {
        true
    }

    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        let mut guard = lock_conn_io(&self.conn_shared.io);
        if let Some(kind) = guard.error {
            return Poll::Ready(Err(io::Error::new(kind, CONN_ERROR)));
        }
        if guard.tx_queued == 0 {
            return Poll::Ready(Ok(()));
        }
        guard.write_waker = Some(cx.waker().clone());
        Poll::Pending
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        std::task::ready!(self.as_mut().poll_flush(cx))?;
        Poll::Ready(self.get_mut().close())
    }
}

struct DriverState {
    reactor: UringReactor,
    read_high_water: usize,
    write_high_water: usize,
    cmd_rx: Receiver<Command>,
    #[cfg(unix)]
    wake_conn: ConnId,
    conns: HashMap<ConnId, DriverConn>,
    closing: HashMap<ConnId, [Option<OpId>; 2]>,
    pending_replies: HashMap<ConnId, ConnectReply>,
    starved_reads: VecDeque<ConnId>,
    starved_sends: VecDeque<ConnId>,
    counters: Arc<Counters>,
    sleeping: Arc<AtomicBool>,
    fatal: Option<io::ErrorKind>,
}

#[cfg(unix)]
type Startup = ();
#[cfg(windows)]
type Startup = ReactorWaker;

fn driver_loop(
    config: DriverConfig,
    cmd_rx: Receiver<Command>,
    #[cfg(unix)] wake_fd: OwnedStream,
    startup_tx: Sender<Result<Startup, IoError>>,
    counters: Arc<Counters>,
    sleeping: Arc<AtomicBool>,
) {
    let built = build_driver_state(
        config,
        cmd_rx,
        #[cfg(unix)]
        wake_fd,
        counters,
        sleeping,
    );
    match built {
        Ok(mut state) => {
            #[cfg(unix)]
            drop(startup_tx.send(Ok(())));
            #[cfg(windows)]
            drop(startup_tx.send(Ok(state.reactor.create_waker())));
            run_driver(&mut state);
        }
        Err(err) => {
            drop(startup_tx.send(Err(err)));
        }
    }
}

fn build_driver_state(
    config: DriverConfig,
    cmd_rx: Receiver<Command>,
    #[cfg(unix)] wake_fd: OwnedStream,
    counters: Arc<Counters>,
    sleeping: Arc<AtomicBool>,
) -> Result<DriverState, IoError> {
    let read_high_water = config.read_high_water;
    let write_high_water = config.write_high_water;
    if config.reactor.buf_pool.num_buffers < 3 || read_high_water == 0 || write_high_water == 0 {
        return Err(IoError::InvalidConfig(
            "driver needs wake, read and write buffers and positive watermarks".into(),
        ));
    }
    #[cfg_attr(windows, allow(unused_mut))]
    let mut reactor = UringReactor::new(config.reactor)?;
    #[cfg(unix)]
    let wake_conn = reactor.adopt_stream(wake_fd, WAKE_PEER)?;
    #[cfg(unix)]
    {
        let wake = reactor.acquire_buf()?;
        reactor
            .submit_recv(wake_conn, wake)
            .map_err(|(_, err)| err)?;
    }
    Ok(DriverState {
        reactor,
        read_high_water,
        write_high_water,
        cmd_rx,
        #[cfg(unix)]
        wake_conn,
        conns: HashMap::new(),
        closing: HashMap::new(),
        pending_replies: HashMap::new(),
        starved_reads: VecDeque::new(),
        starved_sends: VecDeque::new(),
        counters,
        sleeping,
        fatal: None,
    })
}

fn run_driver(state: &mut DriverState) {
    let mut completions: Vec<Completion> = Vec::new();
    loop {
        state.sleeping.store(true, Ordering::Release);
        if state.fatal.is_some() || state.drain_commands() {
            break;
        }
        match state.reactor.run_once(1, &mut completions) {
            Ok(_) => {}
            Err(IoError::Os(err)) if err.kind() == io::ErrorKind::Interrupted => continue,
            Err(err) => {
                state.fatal = Some(io_error_kind(&err));
                break;
            }
        }
        state.sleeping.store(false, Ordering::Release);
        state.handle_completions(&mut completions);
        state.retry_starved();
    }
    state.sleeping.store(false, Ordering::Release);
    if let Some(kind) = state.fatal {
        for dc in state.conns.values() {
            fail(&dc.shared, kind);
        }
    }
}

fn fail(shared: &ConnShared, kind: io::ErrorKind) {
    let (read, write) = {
        let mut io = lock_conn_io(&shared.io);
        io.error = Some(kind);
        (io.read_waker.take(), io.write_waker.take())
    };
    wake_optional(read);
    wake_optional(write);
}

impl DriverState {
    fn drain_commands(&mut self) -> bool {
        loop {
            match self.cmd_rx.try_recv() {
                Ok(command) => self.handle_command(command),
                Err(TryRecvError::Empty) => return false,
                Err(TryRecvError::Disconnected) => return true,
            }
            if self.fatal.is_some() {
                return true;
            }
        }
    }

    fn handle_command(&mut self, command: Command) {
        match command {
            Command::Connect { ref reply, .. } | Command::Adopt { ref reply, .. }
                if reply.sender.is_closed() => {}
            Command::Connect { addr, reply } => match self.reactor.submit_connect(addr) {
                Ok((conn, _op_id)) => {
                    self.pending_replies.insert(conn, reply);
                }
                Err(err) => {
                    drop(reply.sender.send(Err(err)));
                }
            },
            Command::Adopt {
                fd,
                peer_addr,
                reply,
            } => match self.reactor.adopt_stream(fd, peer_addr) {
                Ok(conn) => {
                    self.register_conn(conn, peer_addr, reply);
                }
                Err(err) => {
                    drop(reply.sender.send(Err(err)));
                }
            },
            Command::Send { conn, data } => {
                if let Some(dc) = self.conns.get_mut(&conn) {
                    dc.tx_queue.push_back(data);
                }
                self.pump_send(conn);
            }
            Command::ResumeRead { conn } => self.arm_recv(conn),
            Command::Close { conn } => self.close_conn(conn),
        }
    }

    fn close_conn(&mut self, conn: ConnId) {
        let Some(dc) = self.conns.remove(&conn) else {
            return;
        };
        let receive = match dc.read {
            ReadState::Armed(op) => Some(op),
            _ => None,
        };
        let pending = [receive, dc.send.and_then(|send| send.op)];
        if pending.iter().all(Option::is_none) {
            self.close_reaped(conn);
            return;
        }
        self.closing.insert(conn, pending);
        for op in pending.into_iter().flatten() {
            if let Err(err) = self.reactor.submit_cancel(op) {
                self.fatal = Some(io_error_kind(&err));
            }
        }
    }

    fn close_reaped(&mut self, conn: ConnId) {
        if let Err(err) = self.reactor.submit_close(conn) {
            self.fatal = Some(io_error_kind(&err));
        }
    }

    fn register_conn(&mut self, conn: ConnId, peer_addr: SocketAddr, reply: ConnectReply) {
        self.counters.connects.fetch_add(1, Ordering::Relaxed);
        let shared = Arc::new(ConnShared::new(peer_addr));
        self.conns
            .insert(conn, DriverConn::new(Arc::clone(&shared)));
        let tcp = reply.driver.build_tcp(conn, shared);
        drop(reply.sender.send(Ok(tcp)));
    }

    fn arm_recv(&mut self, conn: ConnId) {
        let Some(dc) = self.conns.get_mut(&conn) else {
            return;
        };
        if !matches!(dc.read, ReadState::Idle) {
            return;
        }
        if self.reactor.buf_pool().available() >= 2 {
            match self
                .reactor
                .acquire_buf()
                .and_then(|buf| self.reactor.submit_recv(conn, buf).map_err(|(_, err)| err))
            {
                Ok(op) => {
                    dc.read = ReadState::Armed(op);
                    return;
                }
                Err(IoError::RingFull) => {}
                Err(err) => {
                    fail(&dc.shared, io_error_kind(&err));
                    return;
                }
            }
        }
        dc.read = ReadState::Queued;
        self.starved_reads.push_back(conn);
    }

    fn pump_send(&mut self, conn: ConnId) {
        if let Some(dc) = self.conns.get_mut(&conn)
            && dc.send.is_none()
            && let Some(data) = dc.tx_queue.pop_front()
        {
            dc.send = Some(ConnSend {
                data: data.into(),
                op: None,
                queued: false,
            });
        }
        self.submit_send_chunk(conn);
    }

    fn idle_chunk_len(&self, conn: ConnId) -> Option<usize> {
        let dc = self.conns.get(&conn)?;
        let send = dc.send.as_ref()?;
        if send.op.is_some() || send.queued || send.data.is_empty() {
            return None;
        }
        Some(send.data.len().min(self.reactor.buf_pool().buf_size()))
    }

    fn submit_send_chunk(&mut self, conn: ConnId) {
        let Some(chunk_len) = self.idle_chunk_len(conn) else {
            return;
        };
        let Some(dc) = self.conns.get_mut(&conn) else {
            return;
        };
        let Some(send) = dc.send.as_mut() else { return };
        if let Ok(mut buf) = self.reactor.acquire_buf() {
            if buf.extend_from_slice(&send.data[..chunk_len]).is_err() {
                fail(&dc.shared, io::ErrorKind::InvalidData);
                return;
            }
            match self.reactor.submit_send(conn, buf) {
                Ok(op) => {
                    send.op = Some(op);
                    return;
                }
                Err((_, IoError::RingFull)) => {}
                Err((_, err)) => {
                    fail(&dc.shared, io_error_kind(&err));
                    return;
                }
            }
        }
        send.queued = true;
        self.starved_sends.push_back(conn);
    }

    fn handle_completions(&mut self, completions: &mut Vec<Completion>) {
        for completion in completions.drain(..) {
            self.handle_completion(completion);
        }
    }

    fn handle_completion(&mut self, completion: Completion) {
        if let CompletionKind::Recv { conn, .. } | CompletionKind::Send { conn, .. } =
            &completion.kind
            && let Some(pending) = self.closing.get_mut(conn)
        {
            if let Some(op) = pending.iter_mut().find(|op| **op == Some(completion.op_id)) {
                *op = None;
            }
            if pending.iter().all(Option::is_none) {
                self.closing.remove(conn);
                self.close_reaped(*conn);
            }
            return;
        }
        match completion.kind {
            CompletionKind::Connect { conn, result } => self.finish_connect(conn, result),
            CompletionKind::Recv { conn, buf, result } => self.finish_recv(conn, buf, result),
            CompletionKind::Send { conn, buf, result } => self.finish_send(conn, buf, result),
            CompletionKind::Close { .. } => {}
            CompletionKind::Timeout { .. } => {}
            CompletionKind::Cancel {
                result: Err(err), ..
            } => self.fatal = Some(io_error_kind(&err)),
            CompletionKind::Cancel { result: Ok(()), .. } => {}
        }
    }

    fn finish_connect(&mut self, conn: ConnId, result: Result<(), IoError>) {
        let Some(reply) = self.pending_replies.remove(&conn) else {
            return;
        };
        match result {
            Ok(()) if reply.sender.is_closed() => {
                if let Err(err) = self.reactor.submit_close(conn) {
                    self.fatal = Some(io_error_kind(&err));
                }
            }
            Ok(()) => {
                let peer_addr = self
                    .reactor
                    .peer_addr(conn)
                    .unwrap_or_else(|| SocketAddr::from(([0, 0, 0, 1], 0)));
                self.register_conn(conn, peer_addr, reply);
            }
            Err(err) => {
                drop(reply.sender.send(Err(err)));
            }
        }
    }

    fn finish_recv(&mut self, conn: ConnId, buf: OwnedBuf, result: Result<usize, IoError>) {
        #[cfg(unix)]
        if conn == self.wake_conn {
            if !matches!(result, Ok(n) if n > 0) {
                self.fatal = Some(io::ErrorKind::BrokenPipe);
                return;
            }
            self.counters.wakes.fetch_add(1, Ordering::Relaxed);
            let mut wake = buf;
            wake.clear();
            if let Err((_, err)) = self.reactor.submit_recv(conn, wake) {
                self.fatal = Some(io_error_kind(&err));
            }
            return;
        }
        let Some(dc) = self.conns.get_mut(&conn) else {
            return;
        };
        dc.read = ReadState::Idle;
        match result {
            Ok(0) => {
                let waker = {
                    let mut io = lock_conn_io(&dc.shared.io);
                    io.rx_closed = true;
                    io.read_waker.take()
                };
                wake_optional(waker);
            }
            Ok(sent) => {
                let received = buf.readable();
                self.counters
                    .bytes_received
                    .fetch_add(sent as u64, Ordering::Relaxed);
                let waker = {
                    let mut io = lock_conn_io(&dc.shared.io);
                    io.rx.extend_from_slice(received);
                    if io.rx.len() >= self.read_high_water {
                        io.rx_paused = true;
                    }
                    io.read_waker.take()
                };
                wake_optional(waker);
            }
            Err(err) => {
                fail(&dc.shared, io_error_kind(&err));
            }
        }
    }

    fn finish_send(&mut self, conn: ConnId, buf: OwnedBuf, result: Result<usize, IoError>) {
        drop(buf);
        if let Some(dc) = self.conns.get_mut(&conn) {
            match result {
                Ok(0) => {
                    fail(&dc.shared, io::ErrorKind::WriteZero);
                    dc.send = None;
                    dc.tx_queue.clear();
                }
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
                        send.data.advance(cut);
                        send.op = None;
                        if send.data.is_empty() {
                            dc.send = None;
                        }
                    }
                }
                Err(err) => {
                    fail(&dc.shared, io_error_kind(&err));
                    dc.send = None;
                    dc.tx_queue.clear();
                }
            }
        }
        self.pump_send(conn);
    }

    fn retry_starved(&mut self) {
        for _ in 0..self.starved_reads.len() {
            if self.reactor.buf_pool().available() < 2 {
                break;
            }
            let Some(conn) = self.starved_reads.pop_front() else {
                break;
            };
            if let Some(dc) = self.conns.get_mut(&conn)
                && matches!(dc.read, ReadState::Queued)
            {
                dc.read = ReadState::Idle;
                self.arm_recv(conn);
            }
        }
        for _ in 0..self.starved_sends.len() {
            if self.reactor.buf_pool().available() == 0 {
                break;
            }
            let Some(conn) = self.starved_sends.pop_front() else {
                break;
            };
            if let Some(send) = self.conns.get_mut(&conn).and_then(|dc| dc.send.as_mut()) {
                send.queued = false;
                self.submit_send_chunk(conn);
            }
        }
    }
}

fn wake_optional(waker: Option<Waker>) {
    if let Some(waker) = waker {
        waker.wake_by_ref();
    }
}

fn settle_write_dispatch(
    tx_queued: &mut usize,
    len: usize,
    dispatch: Result<(), (io::Error, bool)>,
) -> Result<usize, io::Error> {
    match dispatch {
        Ok(()) => Ok(len),
        Err((_, true)) => Ok(len),
        Err((error, false)) => {
            *tx_queued = tx_queued.saturating_sub(len);
            Err(error)
        }
    }
}

fn io_error_kind(err: &IoError) -> io::ErrorKind {
    match err {
        IoError::Os(io_err) => io_err.kind(),
        _ => io::ErrorKind::ConnectionReset,
    }
}
#[cfg(all(test, any(target_os = "linux", windows)))]
mod tests;

#[cfg(test)]
mod dispatch_tests {
    use super::settle_write_dispatch;
    use std::io;

    #[test]
    fn channel_failure_rolls_back_reserved_bytes() {
        let mut tx_queued = 11;

        let result = settle_write_dispatch(
            &mut tx_queued,
            4,
            Err((io::Error::from(io::ErrorKind::BrokenPipe), false)),
        );

        assert_eq!(
            result.expect_err("send must fail").kind(),
            io::ErrorKind::BrokenPipe
        );
        assert_eq!(tx_queued, 7);
    }

    #[test]
    fn wake_failure_after_enqueue_keeps_reserved_bytes() {
        let mut tx_queued = 11;

        let result = settle_write_dispatch(
            &mut tx_queued,
            4,
            Err((io::Error::from(io::ErrorKind::BrokenPipe), true)),
        );

        assert_eq!(result.expect("enqueued bytes remain accepted"), 4);
        assert_eq!(tx_queued, 11);
    }
}

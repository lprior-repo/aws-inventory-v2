use std::collections::{HashMap, VecDeque};
use std::io;
#[cfg(unix)]
use std::io::Write;
use std::net::SocketAddr;
use std::time::Duration;

use thiserror::Error;
#[cfg(target_os = "linux")]
use tracing::warn;
use tracing::{debug, trace};

use crate::bufpool::{BufPool, BufPoolConfig, BufPoolError, OwnedBuf};

#[cfg(target_os = "linux")]
use std::os::fd::{AsRawFd, IntoRawFd, OwnedFd, RawFd};

#[cfg(target_os = "linux")]
use io_uring::{IoUring, opcode, squeue, types};

#[cfg(windows)]
mod iocp;
#[cfg(windows)]
use windows_sys::Win32::Networking::WinSock::LPFN_CONNECTEX;

/// The stream type [`UringReactor::adopt_stream`] takes ownership of.
#[cfg(unix)]
pub type OwnedStream = std::os::fd::OwnedFd;
/// The stream type [`UringReactor::adopt_stream`] takes ownership of.
#[cfg(windows)]
pub type OwnedStream = std::os::windows::io::OwnedSocket;

/// Wakes a reactor blocked in its completion port, from any thread. Keeps the port open.
#[cfg(windows)]
#[derive(Clone)]
pub(crate) struct ReactorWaker(std::sync::Arc<iocp::Port>);

#[cfg(windows)]
impl ReactorWaker {
    pub(crate) fn wake(&self) -> io::Result<()> {
        self.0.wake()
    }
}

pub const DEFAULT_RING_ENTRIES: u32 = 1024;

pub const DEFAULT_SQ_BATCH_THRESHOLD: usize = 32;

pub const MAX_WAIT_ITERATIONS: usize = 65_536;

/// How long `Drop` waits for cancelled in-flight operations to complete before
/// giving up and leaking their buffers.
#[cfg(any(target_os = "linux", windows))]
const DROP_DRAIN_TIMEOUT: Duration = Duration::from_secs(1);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ConnId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct OpId(pub u64);

pub type CompletionCallback = Box<dyn FnOnce(Completion)>;

#[derive(Debug, Error)]
pub enum IoError {
    #[error("OS I/O error: {0}")]
    Os(#[from] io::Error),

    #[error("buffer pool error: {0}")]
    BufPool(#[from] BufPoolError),

    #[error("io_uring setup failed: {0}")]
    RingSetup(#[source] io::Error),

    #[error("io_uring submission queue is full")]
    RingFull,

    #[error("CPU affinity error: {0}")]
    Affinity(String),

    #[error("unknown connection id: {0:?}")]
    UnknownConn(ConnId),

    #[error("unknown operation id: {0:?}")]
    UnknownOp(OpId),

    #[error("connection closed")]
    Closed,

    #[error("operation timed out")]
    TimedOut,

    #[error("operation cancelled")]
    Cancelled,

    #[error("invalid reactor configuration: {0}")]
    InvalidConfig(String),

    #[error("io_uring reactor is only supported on Linux")]
    UnsupportedPlatform,
}

impl IoError {
    #[must_use]
    pub fn is_would_block(&self) -> bool {
        matches!(self, Self::Os(e) if e.kind() == io::ErrorKind::WouldBlock)
    }

    #[must_use]
    pub fn is_timed_out(&self) -> bool {
        matches!(self, Self::TimedOut)
            || matches!(self, Self::Os(e) if e.kind() == io::ErrorKind::TimedOut)
    }

    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        matches!(self, Self::Cancelled)
    }

    #[must_use]
    pub fn is_closed(&self) -> bool {
        matches!(self, Self::Closed)
            || matches!(
                self,
                Self::Os(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::ConnectionReset
                            | io::ErrorKind::BrokenPipe
                            | io::ErrorKind::NotConnected
                            | io::ErrorKind::UnexpectedEof
                    )
            )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReactorConfig {
    pub ring_entries: u32,
    pub core_id: Option<usize>,
    pub buf_pool: BufPoolConfig,
    pub register_buffers: bool,
    pub allow_unregistered_fallback: bool,
    pub sqpoll_idle_ms: Option<u32>,
    pub coop_taskrun: bool,
    pub single_issuer: bool,
    pub sq_batch_threshold: usize,
    pub tcp_nodelay: bool,
    pub tcp_fastopen_connect: bool,
}

impl Default for ReactorConfig {
    fn default() -> Self {
        Self {
            ring_entries: DEFAULT_RING_ENTRIES,
            core_id: None,
            buf_pool: BufPoolConfig::default(),
            register_buffers: true,
            allow_unregistered_fallback: true,
            sqpoll_idle_ms: None,
            coop_taskrun: true,
            single_issuer: true,
            sq_batch_threshold: DEFAULT_SQ_BATCH_THRESHOLD,
            tcp_nodelay: true,
            tcp_fastopen_connect: true,
        }
    }
}

impl ReactorConfig {
    #[must_use]
    pub const fn with_ring_entries(mut self, entries: u32) -> Self {
        self.ring_entries = entries;
        self
    }

    #[must_use]
    pub const fn with_core_id(mut self, core_id: usize) -> Self {
        self.core_id = Some(core_id);
        self
    }

    #[must_use]
    pub const fn with_buf_pool(mut self, buf_pool: BufPoolConfig) -> Self {
        self.buf_pool = buf_pool;
        self
    }

    #[must_use]
    pub const fn with_register_buffers(mut self, register: bool) -> Self {
        self.register_buffers = register;
        self
    }

    #[must_use]
    pub const fn with_sq_batch_threshold(mut self, threshold: usize) -> Self {
        self.sq_batch_threshold = threshold;
        self
    }

    #[must_use]
    pub const fn with_sqpoll_idle_ms(mut self, idle_ms: u32) -> Self {
        self.sqpoll_idle_ms = Some(idle_ms);
        self
    }

    #[must_use]
    pub const fn with_tcp_nodelay(mut self, enabled: bool) -> Self {
        self.tcp_nodelay = enabled;
        self
    }

    #[must_use]
    pub const fn with_tcp_fastopen_connect(mut self, enabled: bool) -> Self {
        self.tcp_fastopen_connect = enabled;
        self
    }

    fn validate(&self) -> Result<(), IoError> {
        if self.ring_entries == 0 || !self.ring_entries.is_power_of_two() {
            return Err(IoError::InvalidConfig(format!(
                "ring_entries ({}) must be a non-zero power of two",
                self.ring_entries
            )));
        }
        if self.sq_batch_threshold == 0 {
            return Err(IoError::InvalidConfig(
                "sq_batch_threshold must be at least 1".to_owned(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ReactorStats {
    pub submitted: u64,
    pub completed: u64,
    pub sq_flushes: u64,
    pub active_ops: usize,
    pub active_conns: usize,
    pub registered_buffers: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpKind {
    Connect,
    Recv,
    Send,
    Close,
    Timeout,
    Cancel,
}

#[derive(Debug)]
pub enum CompletionKind {
    Connect {
        conn: ConnId,
        result: Result<(), IoError>,
    },
    Recv {
        conn: ConnId,
        buf: OwnedBuf,
        result: Result<usize, IoError>,
    },
    Send {
        conn: ConnId,
        buf: OwnedBuf,
        result: Result<usize, IoError>,
    },
    Close {
        conn: ConnId,
        result: Result<(), IoError>,
    },
    Timeout {
        result: Result<(), IoError>,
    },
    Cancel {
        target: OpId,
        result: Result<(), IoError>,
    },
}

#[derive(Debug)]
pub struct Completion {
    pub op_id: OpId,
    pub kind: CompletionKind,
}

#[must_use]
pub fn available_cores() -> usize {
    std::thread::available_parallelism()
        .map(usize::from)
        .unwrap_or(1)
}

#[cfg(target_os = "linux")]
pub fn pin_current_thread(core_id: usize) -> Result<(), IoError> {
    let mut cpu_set = rustix::thread::CpuSet::new();
    cpu_set.set(core_id);
    rustix::thread::sched_setaffinity(None, &cpu_set)
        .map_err(|e| IoError::Affinity(format!("sched_setaffinity(core={core_id}) failed: {e}")))?;
    debug!(core_id, "pinned reactor thread to CPU core");
    Ok(())
}

#[cfg(windows)]
pub fn pin_current_thread(core_id: usize) -> Result<(), IoError> {
    let mask = u32::try_from(core_id)
        .ok()
        .filter(|&c| c < usize::BITS)
        .map(|c| 1usize << c)
        .ok_or_else(|| IoError::Affinity(format!("core {core_id} exceeds the affinity mask")))?;
    // SAFETY: GetCurrentThread returns a pseudo-handle valid for this thread;
    // SetThreadAffinityMask only reads the mask.
    let previous = unsafe {
        windows_sys::Win32::System::Threading::SetThreadAffinityMask(
            windows_sys::Win32::System::Threading::GetCurrentThread(),
            mask,
        )
    };
    if previous == 0 {
        return Err(IoError::Affinity(format!(
            "SetThreadAffinityMask(core={core_id}) failed: {}",
            io::Error::last_os_error()
        )));
    }
    debug!(core_id, "pinned reactor thread to CPU core");
    Ok(())
}

#[cfg(not(any(target_os = "linux", windows)))]
pub fn pin_current_thread(_core_id: usize) -> Result<(), IoError> {
    Err(IoError::UnsupportedPlatform)
}

#[cfg(any(target_os = "linux", windows))]
struct ConnEntry {
    fd: Option<OwnedStream>,
    peer_addr: SocketAddr,
    connected: bool,
}

#[cfg(any(target_os = "linux", windows))]
enum OpState {
    Connect {
        conn: ConnId,
        #[cfg(target_os = "linux")]
        _addr: Box<libc::sockaddr_storage>,
        #[cfg(windows)]
        _addr: Box<socket2::SockAddr>,
    },
    Recv {
        conn: ConnId,
        buf: OwnedBuf,
    },
    Send {
        conn: ConnId,
        buf: OwnedBuf,
    },
    Close {
        conn: ConnId,
    },
    Timeout {
        #[cfg(target_os = "linux")]
        _ts: Box<types::Timespec>,
        /// Set once the timer fired or was cancelled; its heap entry is skipped when popped.
        #[cfg(windows)]
        cancelled: bool,
    },
    Cancel {
        target: OpId,
    },
}

#[cfg(any(target_os = "linux", windows))]
struct InFlightOp {
    state: OpState,
    callback: Option<CompletionCallback>,
    /// Kernel-visible OVERLAPPED state; boxed so its address is stable while in flight.
    #[cfg(windows)]
    ov: Option<Box<iocp::Overlapped>>,
}

pub struct UringReactor {
    #[cfg(target_os = "linux")]
    ring: IoUring,
    #[cfg(windows)]
    port: std::sync::Arc<iocp::Port>,
    /// A `ReactorWaker` packet arrived since the last wait returned.
    #[cfg(windows)]
    woken: bool,
    #[cfg(windows)]
    connect_ex: LPFN_CONNECTEX,
    /// Min-heap of `(deadline, op)`; entries for cancelled or completed timers are skipped on pop.
    #[cfg(windows)]
    timers: std::collections::BinaryHeap<std::cmp::Reverse<(std::time::Instant, u64)>>,
    config: ReactorConfig,
    buf_pool: BufPool,
    #[cfg(any(target_os = "linux", windows))]
    conns: HashMap<ConnId, ConnEntry>,
    #[cfg(any(target_os = "linux", windows))]
    ops: HashMap<OpId, InFlightOp>,
    ready_queue: VecDeque<Completion>,
    raw_cqes: Vec<(u64, i32)>,
    next_conn_id: u64,
    next_op_id: u64,
    #[cfg(target_os = "linux")]
    pending_sqes: usize,
    submitted_total: u64,
    completed_total: u64,
    sq_flushes: u64,
    /// Fault injection: make the next `push_sqe` fail without queueing.
    #[cfg(all(test, target_os = "linux"))]
    fail_next_push: bool,
}

#[cfg(target_os = "linux")]
impl Drop for UringReactor {
    fn drop(&mut self) {
        // In-flight operations hold buffers (and sockaddr/timespec boxes) the
        // kernel may still read or write. Cancel them and wait for their CQEs
        // before anything is freed; if that cannot be confirmed, leak the
        // operation state so the memory outlives any late kernel access.
        if !self.cancel_and_drain(DROP_DRAIN_TIMEOUT) {
            let stranded = std::mem::take(&mut self.ops);
            warn!(
                ops = stranded.len(),
                "io_uring operations still in flight at reactor drop; leaking their buffers"
            );
            std::mem::forget(stranded);
        }
        // If this fails the pool stays marked registered and `BufPool` leaks
        // the slab instead of freeing memory the ring still references.
        if let Err(err) = self.buf_pool.unregister_from_ring(&self.ring.submitter()) {
            warn!(
                ?err,
                "unregister_buffers during reactor drop failed; buffer slab will be leaked"
            );
        }
    }
}

impl UringReactor {
    #[cfg(target_os = "linux")]
    pub fn new(config: ReactorConfig) -> Result<Self, IoError> {
        config.validate()?;

        if let Some(core_id) = config.core_id {
            pin_current_thread(core_id)?;
        }

        let buf_pool = BufPool::new(config.buf_pool)?;
        let ring = build_ring(&config)?;
        ignore_sigpipe_if_default();

        if config.register_buffers
            && let Err(err) = buf_pool.register_with_ring(&ring.submitter())
        {
            if config.allow_unregistered_fallback {
                warn!(
                    ?err,
                    "IORING_REGISTER_BUFFERS failed; continuing with unregistered buffers"
                );
            } else {
                return Err(IoError::BufPool(err));
            }
        }

        Ok(Self {
            ring,
            config,
            buf_pool,
            conns: HashMap::new(),
            ops: HashMap::new(),
            ready_queue: VecDeque::new(),
            raw_cqes: Vec::new(),
            next_conn_id: 1,
            next_op_id: 1,
            pending_sqes: 0,
            submitted_total: 0,
            completed_total: 0,
            sq_flushes: 0,
            #[cfg(all(test, target_os = "linux"))]
            fail_next_push: false,
        })
    }

    #[cfg(not(any(target_os = "linux", windows)))]
    pub fn new(_config: ReactorConfig) -> Result<Self, IoError> {
        Err(IoError::UnsupportedPlatform)
    }

    pub fn with_defaults() -> Result<Self, IoError> {
        Self::new(ReactorConfig::default())
    }

    #[inline]
    #[must_use]
    pub fn buf_pool(&self) -> &BufPool {
        &self.buf_pool
    }

    #[inline]
    pub fn acquire_buf(&self) -> Result<OwnedBuf, IoError> {
        Ok(self.buf_pool.acquire()?)
    }

    #[cfg(windows)]
    pub fn wake(&self) -> io::Result<()> {
        self.port.wake()
    }

    /// A handle that makes a blocked `run_once` return. Linux callers use a socket pair.
    #[cfg(windows)]
    pub(crate) fn create_waker(&self) -> ReactorWaker {
        ReactorWaker(std::sync::Arc::clone(&self.port))
    }

    #[inline]
    #[must_use]
    pub fn core_id(&self) -> Option<usize> {
        self.config.core_id
    }

    #[inline]
    #[must_use]
    pub fn config(&self) -> &ReactorConfig {
        &self.config
    }

    #[must_use]
    pub fn stats(&self) -> ReactorStats {
        #[cfg(any(target_os = "linux", windows))]
        let (active_ops, active_conns) = (self.ops.len(), self.conns.len());
        #[cfg(not(any(target_os = "linux", windows)))]
        let (active_ops, active_conns) = (0, 0);

        ReactorStats {
            submitted: self.submitted_total,
            completed: self.completed_total,
            sq_flushes: self.sq_flushes,
            active_ops,
            active_conns,
            registered_buffers: self.buf_pool.is_registered(),
        }
    }

    #[cfg(any(target_os = "linux", windows))]
    #[must_use]
    pub fn peer_addr(&self, conn: ConnId) -> Option<SocketAddr> {
        self.conns.get(&conn).map(|c| c.peer_addr)
    }

    #[cfg(not(any(target_os = "linux", windows)))]
    #[must_use]
    pub fn peer_addr(&self, _conn: ConnId) -> Option<SocketAddr> {
        None
    }

    #[cfg(any(target_os = "linux", windows))]
    #[must_use]
    pub fn is_connected(&self, conn: ConnId) -> bool {
        self.conns.get(&conn).is_some_and(|c| c.connected)
    }

    #[cfg(not(any(target_os = "linux", windows)))]
    #[must_use]
    pub fn is_connected(&mut self, _conn: ConnId) -> bool {
        false
    }

    #[cfg(target_os = "linux")]
    pub fn adopt_stream(
        &mut self,
        fd: OwnedStream,
        peer_addr: SocketAddr,
    ) -> Result<ConnId, IoError> {
        let conn_id = self.alloc_conn_id();
        self.conns.insert(
            conn_id,
            ConnEntry {
                fd: Some(fd),
                peer_addr,
                connected: true,
            },
        );
        Ok(conn_id)
    }

    #[cfg(not(any(target_os = "linux", windows)))]
    pub fn adopt_stream(
        &mut self,
        _fd: OwnedStream,
        _peer_addr: SocketAddr,
    ) -> Result<ConnId, IoError> {
        Err(IoError::UnsupportedPlatform)
    }

    fn alloc_conn_id(&mut self) -> ConnId {
        let id = ConnId(self.next_conn_id);
        self.next_conn_id = self.next_conn_id.wrapping_add(1).max(1);
        id
    }

    fn alloc_op_id(&mut self) -> OpId {
        let id = OpId(self.next_op_id);
        self.next_op_id = self.next_op_id.wrapping_add(1).max(1);
        id
    }

    #[cfg(any(target_os = "linux", windows))]
    pub fn set_callback(&mut self, op_id: OpId, cb: CompletionCallback) -> Result<(), IoError> {
        let entry = self.ops.get_mut(&op_id).ok_or(IoError::UnknownOp(op_id))?;
        entry.callback = Some(cb);
        Ok(())
    }

    #[cfg(not(any(target_os = "linux", windows)))]
    pub fn set_callback(&mut self, _op_id: OpId, _cb: CompletionCallback) -> Result<(), IoError> {
        Err(IoError::UnsupportedPlatform)
    }

    #[cfg(any(target_os = "linux", windows))]
    pub fn submit_connect(&mut self, addr: SocketAddr) -> Result<(ConnId, OpId), IoError> {
        self.submit_connect_inner(addr, false, None)
    }

    #[cfg(any(target_os = "linux", windows))]
    pub fn submit_connect_with_cb(
        &mut self,
        addr: SocketAddr,
        cb: CompletionCallback,
    ) -> Result<(ConnId, OpId), IoError> {
        self.submit_connect_inner(addr, false, Some(cb))
    }

    #[cfg(any(target_os = "linux", windows))]
    pub fn submit_connect_udp(&mut self, addr: SocketAddr) -> Result<(ConnId, OpId), IoError> {
        self.submit_connect_inner(addr, true, None)
    }

    #[cfg(target_os = "linux")]
    fn submit_connect_inner(
        &mut self,
        addr: SocketAddr,
        udp: bool,
        callback: Option<CompletionCallback>,
    ) -> Result<(ConnId, OpId), IoError> {
        let fd = create_nonblocking_socket(
            addr,
            udp,
            self.config.tcp_nodelay,
            self.config.tcp_fastopen_connect,
        )?;
        let raw_fd = fd.as_raw_fd();
        let conn_id = self.alloc_conn_id();
        let op_id = self.alloc_op_id();

        let (boxed_addr, addr_len) = socket_addr_to_storage(addr);
        let addr_ptr: *const libc::sockaddr =
            std::ptr::from_ref::<libc::sockaddr_storage>(&*boxed_addr).cast();

        let sqe = opcode::Connect::new(types::Fd(raw_fd), addr_ptr, addr_len)
            .build()
            .user_data(op_id.0);

        self.conns.insert(
            conn_id,
            ConnEntry {
                fd: Some(fd),
                peer_addr: addr,
                connected: false,
            },
        );
        self.ops.insert(
            op_id,
            InFlightOp {
                state: OpState::Connect {
                    conn: conn_id,
                    _addr: boxed_addr,
                },
                callback,
            },
        );

        if let Err(err) = self.push_sqe(sqe) {
            self.ops.remove(&op_id);
            self.conns.remove(&conn_id);
            return Err(err);
        }

        Ok((conn_id, op_id))
    }

    #[cfg(any(target_os = "linux", windows))]
    pub fn submit_recv(
        &mut self,
        conn: ConnId,
        buf: OwnedBuf,
    ) -> Result<OpId, (OwnedBuf, IoError)> {
        self.submit_recv_inner(conn, buf, None)
    }

    #[cfg(any(target_os = "linux", windows))]
    pub fn submit_recv_with_cb(
        &mut self,
        conn: ConnId,
        buf: OwnedBuf,
        cb: CompletionCallback,
    ) -> Result<OpId, (OwnedBuf, IoError)> {
        self.submit_recv_inner(conn, buf, Some(cb))
    }

    #[cfg(target_os = "linux")]
    fn submit_recv_inner(
        &mut self,
        conn: ConnId,
        mut buf: OwnedBuf,
        callback: Option<CompletionCallback>,
    ) -> Result<OpId, (OwnedBuf, IoError)> {
        let raw_fd = match self.conn_raw_fd(conn) {
            Ok(fd) => fd,
            Err(err) => return Err((buf, err)),
        };

        let avail = buf.remaining_capacity();
        if avail == 0 {
            return Err((
                buf,
                IoError::BufPool(BufPoolError::Overflow {
                    requested: 1,
                    available: 0,
                }),
            ));
        }
        let len_u32 = u32::try_from(avail).unwrap_or(u32::MAX);
        let ptr = buf.as_writable_ptr();
        let buf_index = buf.buf_index();
        let use_fixed = buf.is_registered();

        let op_id = self.alloc_op_id();
        let sqe = if use_fixed {
            opcode::ReadFixed::new(types::Fd(raw_fd), ptr, len_u32, buf_index)
                .offset(0)
                .build()
                .user_data(op_id.0)
        } else {
            opcode::Recv::new(types::Fd(raw_fd), ptr, len_u32)
                .build()
                .user_data(op_id.0)
        };

        // Queue first, then track: if the SQE never reaches the ring we still
        // own `buf` and hand it back. Nothing reaps CQEs between the push and
        // the insert (`&mut self`), and moving the `OwnedBuf` does not move the
        // slab memory the SQE points at.
        if let Err(err) = self.push_sqe(sqe) {
            return Err((buf, err));
        }
        self.ops.insert(
            op_id,
            InFlightOp {
                state: OpState::Recv { conn, buf },
                callback,
            },
        );

        Ok(op_id)
    }

    #[cfg(any(target_os = "linux", windows))]
    pub fn submit_send(
        &mut self,
        conn: ConnId,
        buf: OwnedBuf,
    ) -> Result<OpId, (OwnedBuf, IoError)> {
        self.submit_send_inner(conn, buf, None)
    }

    #[cfg(any(target_os = "linux", windows))]
    pub fn submit_send_with_cb(
        &mut self,
        conn: ConnId,
        buf: OwnedBuf,
        cb: CompletionCallback,
    ) -> Result<OpId, (OwnedBuf, IoError)> {
        self.submit_send_inner(conn, buf, Some(cb))
    }

    #[cfg(target_os = "linux")]
    fn submit_send_inner(
        &mut self,
        conn: ConnId,
        buf: OwnedBuf,
        callback: Option<CompletionCallback>,
    ) -> Result<OpId, (OwnedBuf, IoError)> {
        let raw_fd = match self.conn_raw_fd(conn) {
            Ok(fd) => fd,
            Err(err) => return Err((buf, err)),
        };

        let to_send = buf.len();
        let len_u32 = u32::try_from(to_send).unwrap_or(u32::MAX);
        let ptr = buf.as_readable_ptr();
        let buf_index = buf.buf_index();
        let use_fixed = buf.is_registered();

        let op_id = self.alloc_op_id();
        let sqe = if use_fixed {
            opcode::WriteFixed::new(types::Fd(raw_fd), ptr, len_u32, buf_index)
                .offset(0)
                .build()
                .user_data(op_id.0)
        } else {
            opcode::Send::new(types::Fd(raw_fd), ptr, len_u32)
                .flags(libc::MSG_NOSIGNAL)
                .build()
                .user_data(op_id.0)
        };

        // Queue first, then track (see `submit_recv_inner`).
        if let Err(err) = self.push_sqe(sqe) {
            return Err((buf, err));
        }
        self.ops.insert(
            op_id,
            InFlightOp {
                state: OpState::Send { conn, buf },
                callback,
            },
        );

        Ok(op_id)
    }

    #[cfg(any(target_os = "linux", windows))]
    pub fn submit_close(&mut self, conn: ConnId) -> Result<OpId, IoError> {
        self.submit_close_inner(conn, None)
    }

    #[cfg(any(target_os = "linux", windows))]
    pub fn submit_close_with_cb(
        &mut self,
        conn: ConnId,
        cb: CompletionCallback,
    ) -> Result<OpId, IoError> {
        self.submit_close_inner(conn, Some(cb))
    }

    #[cfg(target_os = "linux")]
    fn submit_close_inner(
        &mut self,
        conn: ConnId,
        callback: Option<CompletionCallback>,
    ) -> Result<OpId, IoError> {
        let entry = self
            .conns
            .get_mut(&conn)
            .ok_or(IoError::UnknownConn(conn))?;
        let owned_fd = entry.fd.take().ok_or(IoError::Closed)?;
        entry.connected = false;
        let raw_fd = owned_fd.into_raw_fd();

        let op_id = self.alloc_op_id();
        let sqe = opcode::Close::new(types::Fd(raw_fd))
            .build()
            .user_data(op_id.0);

        self.ops.insert(
            op_id,
            InFlightOp {
                state: OpState::Close { conn },
                callback,
            },
        );

        if let Err(err) = self.push_sqe(sqe) {
            self.ops.remove(&op_id);
            self.conns.remove(&conn);
            unsafe {
                let _ = libc::close(raw_fd);
            }
            return Err(err);
        }

        Ok(op_id)
    }

    #[cfg(any(target_os = "linux", windows))]
    pub fn submit_timeout(&mut self, duration: Duration) -> Result<OpId, IoError> {
        self.submit_timeout_inner(duration, None)
    }

    #[cfg(any(target_os = "linux", windows))]
    pub fn submit_timeout_with_cb(
        &mut self,
        duration: Duration,
        cb: CompletionCallback,
    ) -> Result<OpId, IoError> {
        self.submit_timeout_inner(duration, Some(cb))
    }

    #[cfg(target_os = "linux")]
    fn submit_timeout_inner(
        &mut self,
        duration: Duration,
        callback: Option<CompletionCallback>,
    ) -> Result<OpId, IoError> {
        let ts = Box::new(
            types::Timespec::new()
                .sec(duration.as_secs())
                .nsec(duration.subsec_nanos()),
        );
        let ts_ptr: *const types::Timespec = std::ptr::from_ref(&*ts);

        let op_id = self.alloc_op_id();
        let sqe = opcode::Timeout::new(ts_ptr).build().user_data(op_id.0);

        self.ops.insert(
            op_id,
            InFlightOp {
                state: OpState::Timeout { _ts: ts },
                callback,
            },
        );

        if let Err(err) = self.push_sqe(sqe) {
            self.ops.remove(&op_id);
            return Err(err);
        }

        Ok(op_id)
    }

    #[cfg(any(target_os = "linux", windows))]
    pub fn submit_cancel(&mut self, target: OpId) -> Result<OpId, IoError> {
        self.submit_cancel_inner(target, None)
    }

    #[cfg(any(target_os = "linux", windows))]
    pub fn submit_cancel_with_cb(
        &mut self,
        target: OpId,
        cb: CompletionCallback,
    ) -> Result<OpId, IoError> {
        self.submit_cancel_inner(target, Some(cb))
    }

    #[cfg(target_os = "linux")]
    fn submit_cancel_inner(
        &mut self,
        target: OpId,
        callback: Option<CompletionCallback>,
    ) -> Result<OpId, IoError> {
        let op_id = self.alloc_op_id();
        let sqe = opcode::AsyncCancel::new(target.0)
            .build()
            .user_data(op_id.0);

        self.ops.insert(
            op_id,
            InFlightOp {
                state: OpState::Cancel { target },
                callback,
            },
        );

        if let Err(err) = self.push_sqe(sqe) {
            self.ops.remove(&op_id);
            return Err(err);
        }

        Ok(op_id)
    }

    #[cfg(target_os = "linux")]
    pub fn flush(&mut self) -> Result<usize, IoError> {
        if self.pending_sqes == 0 {
            return Ok(0);
        }
        let n = loop {
            match self.ring.submit() {
                Err(err) if err.kind() == io::ErrorKind::Interrupted => continue,
                result => break result?,
            }
        };
        self.pending_sqes = self.pending_sqes.saturating_sub(n);
        self.sq_flushes = self.sq_flushes.saturating_add(1);
        Ok(n)
    }

    #[cfg(target_os = "linux")]
    pub fn submit_and_wait(&mut self, want: usize) -> Result<usize, IoError> {
        let n = self.ring.submit_and_wait(want)?;
        self.pending_sqes = 0;
        self.sq_flushes = self.sq_flushes.saturating_add(1);
        Ok(n)
    }

    #[cfg(target_os = "linux")]
    pub fn poll_completions(&mut self, out: &mut Vec<Completion>) -> usize {
        let mut raw_cqes = std::mem::take(&mut self.raw_cqes);
        {
            let mut cq = self.ring.completion();
            let cq_bound = cq.len();
            raw_cqes.reserve(cq_bound);
            for cqe in (&mut cq).take(cq_bound) {
                raw_cqes.push((cqe.user_data(), cqe.result()));
            }
        }
        self.raw_cqes = raw_cqes;
        self.dispatch_raw_cqes(out)
    }

    /// Hands queued completions to `out` and runs callbacks. Shared by every backend;
    /// each backend fills `raw_cqes` first.
    #[cfg(any(target_os = "linux", windows))]
    fn dispatch_raw_cqes(&mut self, out: &mut Vec<Completion>) -> usize {
        let mut count: usize = 0;

        let ready_bound = self.ready_queue.len();
        for _ in 0..ready_bound {
            let Some(c) = self.ready_queue.pop_front() else {
                break;
            };
            out.push(c);
            count = count.saturating_add(1);
        }

        let mut raw_cqes = std::mem::take(&mut self.raw_cqes);
        let mut callbacks: Vec<(CompletionCallback, Completion)> = Vec::new();

        for (user_data, res) in raw_cqes.drain(..) {
            let op_id = OpId(user_data);
            self.completed_total = self.completed_total.saturating_add(1);
            if let Some(in_flight) = self.ops.remove(&op_id) {
                let completion = self.finalize_op(op_id, in_flight.state, res);
                count = count.saturating_add(1);
                if let Some(cb) = in_flight.callback {
                    callbacks.push((cb, completion));
                } else {
                    out.push(completion);
                }
            } else {
                trace!(?op_id, res, "reaped CQE for untracked operation");
            }
        }

        self.raw_cqes = raw_cqes;
        for (cb, completion) in callbacks {
            cb(completion);
        }

        count
    }

    #[cfg(any(target_os = "linux", windows))]
    pub fn run_once(&mut self, want: usize, out: &mut Vec<Completion>) -> Result<usize, IoError> {
        if !self.ready_queue.is_empty() && want <= self.ready_queue.len() {
            return Ok(self.poll_completions(out));
        }
        self.submit_and_wait(want)?;
        Ok(self.poll_completions(out))
    }

    #[cfg(any(target_os = "linux", windows))]
    pub fn wait_for_op(&mut self, target: OpId) -> Result<Completion, IoError> {
        if let Some(idx) = self.ready_queue.iter().position(|c| c.op_id == target)
            && let Some(found) = self.ready_queue.remove(idx)
        {
            return Ok(found);
        }

        let mut batch = Vec::with_capacity(16);
        for _ in 0..MAX_WAIT_ITERATIONS {
            batch.clear();
            self.submit_and_wait(1)?;
            self.poll_completions(&mut batch);

            let mut matched = None;
            for item in batch.drain(..) {
                if item.op_id == target && matched.is_none() {
                    matched = Some(item);
                } else {
                    self.ready_queue.push_back(item);
                }
            }
            if let Some(found) = matched {
                return Ok(found);
            }
        }
        Err(IoError::TimedOut)
    }

    #[cfg(any(target_os = "linux", windows))]
    pub fn wait_for_op_timeout(
        &mut self,
        target: OpId,
        timeout: Duration,
    ) -> Result<Completion, IoError> {
        if let Some(idx) = self.ready_queue.iter().position(|c| c.op_id == target)
            && let Some(found) = self.ready_queue.remove(idx)
        {
            return Ok(found);
        }

        let timeout_op = self.submit_timeout(timeout)?;
        let mut batch = Vec::with_capacity(16);

        for _ in 0..MAX_WAIT_ITERATIONS {
            batch.clear();
            self.submit_and_wait(1)?;
            self.poll_completions(&mut batch);

            let mut target_done = None;
            let mut timeout_done = false;

            for item in batch.drain(..) {
                if item.op_id == target && target_done.is_none() {
                    target_done = Some(item);
                } else if item.op_id == timeout_op {
                    timeout_done = true;
                } else {
                    self.ready_queue.push_back(item);
                }
            }

            if let Some(found) = target_done {
                if !timeout_done {
                    if let Ok(cancel_op) = self.submit_cancel_with_cb(timeout_op, Box::new(|_| {}))
                    {
                        let _ = cancel_op;
                    }
                    if let Some(entry) = self.ops.get_mut(&timeout_op) {
                        entry.callback = Some(Box::new(|_| {}));
                    }
                    let _ = self.flush();
                }
                return Ok(found);
            }

            if timeout_done {
                if self.ops.contains_key(&target) {
                    // The target keeps its buffer in `self.ops` until its own
                    // CQE is reaped; cancel it and wait for that CQE so the
                    // caller sees the operation finished. If the cancel cannot
                    // be queued, report that instead of blocking on an
                    // operation that may never complete.
                    self.submit_cancel_with_cb(target, Box::new(|_| {}))?;
                    self.wait_for_op(target)?;
                }
                return Err(IoError::TimedOut);
            }
        }

        self.submit_cancel_with_cb(timeout_op, Box::new(|_| {}))?;
        self.submit_cancel_with_cb(target, Box::new(|_| {}))?;
        self.flush()?;
        Err(IoError::TimedOut)
    }

    /// Cancels every tracked operation and reaps CQEs until none is left or
    /// `limit` elapses. Completed operations are dropped without running their
    /// callbacks. Returns `true` once the kernel has completed every operation,
    /// i.e. no SQE can still touch memory owned by `self.ops`.
    #[cfg(target_os = "linux")]
    fn cancel_and_drain(&mut self, limit: Duration) -> bool {
        if self.ops.is_empty() {
            return true;
        }
        let targets: Vec<OpId> = self
            .ops
            .iter()
            .filter(|(_, op)| !matches!(op.state, OpState::Cancel { .. }))
            .map(|(id, _)| *id)
            .collect();
        for target in targets {
            if self.submit_cancel_inner(target, None).is_err() {
                // Whatever was not cancelled may still finish before the
                // deadline; otherwise the caller leaks it.
                break;
            }
        }
        // Bounds every `submit_and_wait(1)` below.
        let Ok(deadline) = self.submit_timeout_inner(limit, None) else {
            return false;
        };
        let mut deadline_cancelled = false;
        let mut deadline_fired = false;
        for _ in 0..MAX_WAIT_ITERATIONS {
            let deadline_pending = self.ops.contains_key(&deadline);
            let others = self.ops.len() - usize::from(deadline_pending);
            if others == 0 {
                if !deadline_pending {
                    return true;
                }
                if !deadline_cancelled {
                    deadline_cancelled = true;
                    // If this fails the deadline simply fires on its own.
                    let _ = self.submit_cancel_inner(deadline, None);
                }
            } else if deadline_fired {
                return false;
            }
            match self.submit_and_wait(1) {
                Ok(_) => {}
                Err(IoError::Os(err)) if err.kind() == io::ErrorKind::Interrupted => {}
                Err(_) => return false,
            }
            let mut cq = self.ring.completion();
            for cqe in &mut cq {
                let op_id = OpId(cqe.user_data());
                if op_id == deadline {
                    deadline_fired = true;
                }
                self.ops.remove(&op_id);
                self.completed_total = self.completed_total.saturating_add(1);
            }
        }
        false
    }

    #[cfg(target_os = "linux")]
    fn conn_raw_fd(&self, conn: ConnId) -> Result<RawFd, IoError> {
        let entry = self.conns.get(&conn).ok_or(IoError::UnknownConn(conn))?;
        entry
            .fd
            .as_ref()
            .map(AsRawFd::as_raw_fd)
            .ok_or(IoError::Closed)
    }

    #[cfg(target_os = "linux")]
    fn push_sqe(&mut self, sqe: squeue::Entry) -> Result<(), IoError> {
        #[cfg(test)]
        if std::mem::take(&mut self.fail_next_push) {
            return Err(IoError::RingFull);
        }
        if self.pending_sqes >= self.config.sq_batch_threshold {
            self.flush()?;
        }
        let pushed = unsafe { self.ring.submission().push(&sqe) };
        if pushed.is_err() {
            self.flush()?;
            unsafe {
                self.ring
                    .submission()
                    .push(&sqe)
                    .map_err(|_| IoError::RingFull)?;
            }
        }
        self.pending_sqes = self.pending_sqes.saturating_add(1);
        self.submitted_total = self.submitted_total.saturating_add(1);
        Ok(())
    }

    #[cfg(any(target_os = "linux", windows))]
    fn finalize_op(&mut self, op_id: OpId, state: OpState, res: i32) -> Completion {
        let kind = match state {
            OpState::Connect { conn, .. } => {
                if res >= 0 {
                    if let Some(entry) = self.conns.get_mut(&conn) {
                        entry.connected = true;
                    }
                    CompletionKind::Connect {
                        conn,
                        result: Ok(()),
                    }
                } else {
                    self.conns.remove(&conn);
                    CompletionKind::Connect {
                        conn,
                        result: Err(cqe_errno_to_error(res)),
                    }
                }
            }
            OpState::Recv { conn, mut buf } => {
                if res >= 0 {
                    let n = res as usize;
                    let result = buf.commit(n).map(|()| n).map_err(IoError::BufPool);
                    CompletionKind::Recv { conn, buf, result }
                } else {
                    CompletionKind::Recv {
                        conn,
                        buf,
                        result: Err(cqe_errno_to_error(res)),
                    }
                }
            }
            OpState::Send { conn, mut buf } => {
                if res >= 0 {
                    let n = res as usize;
                    buf.advance(n);
                    CompletionKind::Send {
                        conn,
                        buf,
                        result: Ok(n),
                    }
                } else {
                    CompletionKind::Send {
                        conn,
                        buf,
                        result: Err(cqe_errno_to_error(res)),
                    }
                }
            }
            OpState::Close { conn } => {
                self.conns.remove(&conn);
                let result = if res >= 0 {
                    Ok(())
                } else {
                    Err(cqe_errno_to_error(res))
                };
                CompletionKind::Close { conn, result }
            }
            OpState::Timeout { .. } => {
                let result = if res >= 0 || TIMER_EXPIRED.contains(&res) {
                    Ok(())
                } else {
                    Err(cqe_errno_to_error(res))
                };
                CompletionKind::Timeout { result }
            }
            OpState::Cancel { target } => {
                let result = if res >= 0 || CANCEL_ALREADY_DONE.contains(&res) {
                    Ok(())
                } else {
                    Err(cqe_errno_to_error(res))
                };
                CompletionKind::Cancel { target, result }
            }
        };

        Completion { op_id, kind }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UringSocket {
    conn_id: ConnId,
    peer_addr: SocketAddr,
}

impl UringSocket {
    #[inline]
    #[must_use]
    pub const fn from_conn_id(conn_id: ConnId, peer_addr: SocketAddr) -> Self {
        Self { conn_id, peer_addr }
    }

    #[inline]
    #[must_use]
    pub const fn conn_id(&self) -> ConnId {
        self.conn_id
    }

    #[inline]
    #[must_use]
    pub const fn peer_addr(&self) -> SocketAddr {
        self.peer_addr
    }

    #[cfg(any(target_os = "linux", windows))]
    pub fn connect(reactor: &mut UringReactor, addr: SocketAddr) -> Result<Self, IoError> {
        let (conn_id, op_id) = reactor.submit_connect(addr)?;
        let completion = reactor.wait_for_op(op_id)?;
        match completion.kind {
            CompletionKind::Connect { result: Ok(()), .. } => Ok(Self {
                conn_id,
                peer_addr: addr,
            }),
            CompletionKind::Connect {
                result: Err(err), ..
            } => Err(err),
            _ => Err(IoError::Closed),
        }
    }

    #[cfg(any(target_os = "linux", windows))]
    pub fn connect_timeout(
        reactor: &mut UringReactor,
        addr: SocketAddr,
        timeout: Duration,
    ) -> Result<Self, IoError> {
        let (conn_id, op_id) = reactor.submit_connect(addr)?;
        let completion = reactor.wait_for_op_timeout(op_id, timeout)?;
        match completion.kind {
            CompletionKind::Connect { result: Ok(()), .. } => Ok(Self {
                conn_id,
                peer_addr: addr,
            }),
            CompletionKind::Connect {
                result: Err(err), ..
            } => Err(err),
            _ => Err(IoError::Closed),
        }
    }

    #[cfg(any(target_os = "linux", windows))]
    pub fn connect_udp(reactor: &mut UringReactor, addr: SocketAddr) -> Result<Self, IoError> {
        let (conn_id, op_id) = reactor.submit_connect_udp(addr)?;
        let completion = reactor.wait_for_op(op_id)?;
        match completion.kind {
            CompletionKind::Connect { result: Ok(()), .. } => Ok(Self {
                conn_id,
                peer_addr: addr,
            }),
            CompletionKind::Connect {
                result: Err(err), ..
            } => Err(err),
            _ => Err(IoError::Closed),
        }
    }

    #[cfg(any(target_os = "linux", windows))]
    pub fn connect_async(
        reactor: &mut UringReactor,
        addr: SocketAddr,
        cb: impl FnOnce(Result<Self, IoError>) + 'static,
    ) -> Result<OpId, IoError> {
        let (_conn_id, op_id) = reactor.submit_connect_with_cb(
            addr,
            Box::new(move |completion| match completion.kind {
                CompletionKind::Connect {
                    conn,
                    result: Ok(()),
                } => cb(Ok(Self {
                    conn_id: conn,
                    peer_addr: addr,
                })),
                CompletionKind::Connect {
                    result: Err(err), ..
                } => cb(Err(err)),
                _ => cb(Err(IoError::Closed)),
            }),
        )?;
        Ok(op_id)
    }

    #[cfg(any(target_os = "linux", windows))]
    pub fn send_all(
        &self,
        reactor: &mut UringReactor,
        mut buf: OwnedBuf,
    ) -> Result<OwnedBuf, (OwnedBuf, IoError)> {
        let max_steps = buf.len();
        for _ in 0..max_steps {
            if buf.is_empty() {
                break;
            }
            let op_id = reactor.submit_send(self.conn_id, buf)?;
            let completion = match reactor.wait_for_op(op_id) {
                Ok(c) => c,
                Err(err) => match reactor.acquire_buf() {
                    Ok(b) => return Err((b, err)),
                    Err(_) => {
                        return Err((
                            match reactor.buf_pool().try_acquire() {
                                Some(b) => b,
                                None => {
                                    return self.send_all_err_fallback(reactor, err);
                                }
                            },
                            err,
                        ));
                    }
                },
            };

            match completion.kind {
                CompletionKind::Send {
                    buf: returned,
                    result: Ok(0),
                    ..
                } => return Err((returned, IoError::Closed)),
                CompletionKind::Send {
                    buf: returned,
                    result: Ok(_),
                    ..
                } => {
                    buf = returned;
                }
                CompletionKind::Send {
                    buf: returned,
                    result: Err(err),
                    ..
                } => return Err((returned, err)),
                _ => {
                    if let Ok(b) = reactor.acquire_buf() {
                        return Err((b, IoError::Closed));
                    }
                    return self.send_all_err_fallback(reactor, IoError::Closed);
                }
            }
        }
        Ok(buf)
    }

    #[cfg(any(target_os = "linux", windows))]
    pub fn send_all_slice(
        &self,
        reactor: &mut UringReactor,
        mut data: &[u8],
    ) -> Result<(), IoError> {
        let mut buf = reactor.acquire_buf()?;
        let cap = buf.capacity().max(1);
        let max_chunks = data.len().div_ceil(cap);
        for _ in 0..max_chunks {
            if data.is_empty() {
                break;
            }
            buf.clear();
            let chunk_len = data.len().min(buf.capacity());
            let Some(chunk) = data.get(..chunk_len) else {
                break;
            };
            buf.extend_from_slice(chunk)?;
            buf = self.send_all(reactor, buf).map_err(|(_, err)| err)?;
            data = data.get(chunk_len..).unwrap_or(&[]);
        }
        Ok(())
    }

    #[cfg(any(target_os = "linux", windows))]
    pub fn send_async(
        &self,
        reactor: &mut UringReactor,
        buf: OwnedBuf,
        cb: impl FnOnce(OwnedBuf, Result<usize, IoError>) + 'static,
    ) -> Result<OpId, (OwnedBuf, IoError)> {
        reactor.submit_send_with_cb(
            self.conn_id,
            buf,
            Box::new(move |completion| {
                if let CompletionKind::Send { buf, result, .. } = completion.kind {
                    cb(buf, result);
                }
            }),
        )
    }

    #[cfg(any(target_os = "linux", windows))]
    pub fn recv_into(
        &self,
        reactor: &mut UringReactor,
        buf: OwnedBuf,
    ) -> Result<(OwnedBuf, usize), (OwnedBuf, IoError)> {
        let op_id = reactor.submit_recv(self.conn_id, buf)?;
        let completion = match reactor.wait_for_op(op_id) {
            Ok(c) => c,
            Err(err) => return self.recv_err_fallback(reactor, err),
        };
        match completion.kind {
            CompletionKind::Recv {
                buf, result: Ok(n), ..
            } => Ok((buf, n)),
            CompletionKind::Recv {
                buf,
                result: Err(err),
                ..
            } => Err((buf, err)),
            _ => self.recv_err_fallback(reactor, IoError::Closed),
        }
    }

    #[cfg(any(target_os = "linux", windows))]
    pub fn recv_into_timeout(
        &self,
        reactor: &mut UringReactor,
        buf: OwnedBuf,
        timeout: Duration,
    ) -> Result<(OwnedBuf, usize), (OwnedBuf, IoError)> {
        let op_id = reactor.submit_recv(self.conn_id, buf)?;
        match reactor.wait_for_op_timeout(op_id, timeout) {
            Ok(Completion {
                kind:
                    CompletionKind::Recv {
                        buf, result: Ok(n), ..
                    },
                ..
            }) => Ok((buf, n)),
            Ok(Completion {
                kind:
                    CompletionKind::Recv {
                        buf,
                        result: Err(err),
                        ..
                    },
                ..
            }) => Err((buf, err)),
            Ok(_) => self.recv_err_fallback(reactor, IoError::Closed),
            Err(err) => self.recv_err_fallback(reactor, err),
        }
    }

    #[cfg(any(target_os = "linux", windows))]
    pub fn recv_async(
        &self,
        reactor: &mut UringReactor,
        buf: OwnedBuf,
        cb: impl FnOnce(OwnedBuf, Result<usize, IoError>) + 'static,
    ) -> Result<OpId, (OwnedBuf, IoError)> {
        reactor.submit_recv_with_cb(
            self.conn_id,
            buf,
            Box::new(move |completion| {
                if let CompletionKind::Recv { buf, result, .. } = completion.kind {
                    cb(buf, result);
                }
            }),
        )
    }

    #[cfg(any(target_os = "linux", windows))]
    pub fn close(self, reactor: &mut UringReactor) -> Result<(), IoError> {
        let op_id = reactor.submit_close(self.conn_id)?;
        let completion = reactor.wait_for_op(op_id)?;
        match completion.kind {
            CompletionKind::Close { result, .. } => result,
            _ => Ok(()),
        }
    }

    #[cfg(any(target_os = "linux", windows))]
    pub fn close_async(
        self,
        reactor: &mut UringReactor,
        cb: impl FnOnce(Result<(), IoError>) + 'static,
    ) -> Result<OpId, IoError> {
        reactor.submit_close_with_cb(
            self.conn_id,
            Box::new(move |completion| match completion.kind {
                CompletionKind::Close { result, .. } => cb(result),
                _ => cb(Ok(())),
            }),
        )
    }

    #[cfg(any(target_os = "linux", windows))]
    fn send_all_err_fallback(
        &self,
        reactor: &UringReactor,
        err: IoError,
    ) -> Result<OwnedBuf, (OwnedBuf, IoError)> {
        match reactor.buf_pool().acquire() {
            Ok(b) => Err((b, err)),
            Err(_) => {
                match BufPool::new(BufPoolConfig::new(1, 64).with_page_align(false))
                    .and_then(|p| p.acquire())
                {
                    Ok(b) => Err((b, err)),
                    Err(e) => {
                        let _ = e;
                        match reactor.buf_pool().acquire() {
                            Ok(b) => Err((b, err)),
                            Err(_) => {
                                std::process::abort();
                            }
                        }
                    }
                }
            }
        }
    }

    #[cfg(any(target_os = "linux", windows))]
    fn recv_err_fallback(
        &self,
        reactor: &UringReactor,
        err: IoError,
    ) -> Result<(OwnedBuf, usize), (OwnedBuf, IoError)> {
        match self.send_all_err_fallback(reactor, err) {
            Ok(b) => Ok((b, 0)),
            Err(pair) => Err(pair),
        }
    }
}

/// Sends from registered buffers use `IORING_OP_WRITE_FIXED`, which has
/// `write(2)` semantics: unlike `send(MSG_NOSIGNAL)` it raises SIGPIPE when the
/// peer has gone away, and the default disposition kills the process. io-uring
/// 0.7 offers no non-zero-copy fixed-buffer send, so instead make SIGPIPE
/// ignored (the write still fails with EPIPE) — but only when it is still at
/// SIG_DFL. Rust binaries already start with SIGPIPE ignored, so this is a
/// no-op there, and a handler or disposition set by the host is left alone.
#[cfg(target_os = "linux")]
fn ignore_sigpipe_if_default() {
    // SAFETY: plain sigaction(2) calls on zero-initialised `sigaction`
    // structs; querying with a null `act` changes nothing, and installing
    // SIG_IGN runs no code in signal context.
    unsafe {
        let mut current: libc::sigaction = std::mem::zeroed();
        if libc::sigaction(libc::SIGPIPE, std::ptr::null(), &mut current) != 0
            || current.sa_sigaction != libc::SIG_DFL
        {
            return;
        }
        let mut ignore: libc::sigaction = std::mem::zeroed();
        ignore.sa_sigaction = libc::SIG_IGN;
        libc::sigemptyset(&mut ignore.sa_mask);
        if libc::sigaction(libc::SIGPIPE, &ignore, std::ptr::null_mut()) != 0 {
            warn!("failed to ignore SIGPIPE; a send to a closed peer may kill the process");
        }
    }
}

#[cfg(target_os = "linux")]
fn build_ring(config: &ReactorConfig) -> Result<IoUring, IoError> {
    let mut builder = IoUring::builder();
    if config.coop_taskrun {
        builder.setup_coop_taskrun();
    }
    if config.single_issuer {
        builder.setup_single_issuer();
    }
    if let Some(idle_ms) = config.sqpoll_idle_ms {
        builder.setup_sqpoll(idle_ms);
    }

    match builder.build(config.ring_entries) {
        Ok(ring) => Ok(ring),
        Err(err)
            if matches!(
                err.raw_os_error(),
                Some(libc::EINVAL) | Some(libc::EPERM) | Some(libc::EACCES)
            ) =>
        {
            debug!(
                ?err,
                entries = config.ring_entries,
                "optional io_uring setup flags rejected; retrying with standard IoUring::new"
            );
            IoUring::new(config.ring_entries).map_err(IoError::RingSetup)
        }
        Err(err) => Err(IoError::RingSetup(err)),
    }
}

#[cfg(target_os = "linux")]
fn apply_tcp_fastopen_connect(fd: &OwnedFd) {
    let enable: libc::c_int = 1;
    let optlen = libc::socklen_t::try_from(std::mem::size_of::<libc::c_int>()).unwrap_or(4);
    let rc = unsafe {
        libc::setsockopt(
            fd.as_raw_fd(),
            libc::IPPROTO_TCP,
            libc::TCP_FASTOPEN_CONNECT,
            std::ptr::from_ref(&enable).cast::<libc::c_void>(),
            optlen,
        )
    };
    if rc != 0 {
        let err = io::Error::last_os_error();
        if err.raw_os_error() == Some(libc::ENOPROTOOPT) {
            trace!(
                "TCP_FASTOPEN_CONNECT unsupported by kernel (ENOPROTOOPT); continuing without TFO"
            );
        } else {
            trace!(
                ?err,
                "TCP_FASTOPEN_CONNECT setsockopt failed; continuing without TFO"
            );
        }
    }
}

#[cfg(target_os = "linux")]
fn create_nonblocking_socket(
    addr: SocketAddr,
    udp: bool,
    tcp_nodelay: bool,
    tcp_fastopen_connect: bool,
) -> Result<OwnedFd, IoError> {
    use rustix::net::{AddressFamily, SocketFlags, SocketType, ipproto, socket_with, sockopt};

    let domain = match addr {
        SocketAddr::V4(_) => AddressFamily::INET,
        SocketAddr::V6(_) => AddressFamily::INET6,
    };
    let (sock_type, proto) = if udp {
        (SocketType::DGRAM, Some(ipproto::UDP))
    } else {
        (SocketType::STREAM, Some(ipproto::TCP))
    };

    let fd = socket_with(
        domain,
        sock_type,
        SocketFlags::NONBLOCK | SocketFlags::CLOEXEC,
        proto,
    )
    .map_err(|e| IoError::Os(io::Error::from_raw_os_error(e.raw_os_error())))?;

    if !udp {
        if let Err(e) = sockopt::set_tcp_nodelay(&fd, tcp_nodelay) {
            trace!(?e, tcp_nodelay, "set_tcp_nodelay failed");
        }
        if tcp_fastopen_connect {
            apply_tcp_fastopen_connect(&fd);
        }
        if let Err(e) = sockopt::set_socket_keepalive(&fd, true) {
            trace!(?e, "set_socket_keepalive failed");
        }
    }

    Ok(fd)
}

#[cfg(target_os = "linux")]
fn socket_addr_to_storage(addr: SocketAddr) -> (Box<libc::sockaddr_storage>, libc::socklen_t) {
    let mut storage: Box<libc::sockaddr_storage> = Box::new(unsafe { std::mem::zeroed() });
    match addr {
        SocketAddr::V4(v4) => {
            let sin = libc::sockaddr_in {
                sin_family: libc::AF_INET as libc::sa_family_t,
                sin_port: v4.port().to_be(),
                sin_addr: libc::in_addr {
                    s_addr: u32::from_ne_bytes(v4.ip().octets()),
                },
                sin_zero: [0; 8],
            };
            unsafe {
                std::ptr::write(
                    std::ptr::from_mut(&mut *storage).cast::<libc::sockaddr_in>(),
                    sin,
                );
            }
            (
                storage,
                std::mem::size_of::<libc::sockaddr_in>() as libc::socklen_t,
            )
        }
        SocketAddr::V6(v6) => {
            let sin6 = libc::sockaddr_in6 {
                sin6_family: libc::AF_INET6 as libc::sa_family_t,
                sin6_port: v6.port().to_be(),
                sin6_flowinfo: v6.flowinfo(),
                sin6_addr: libc::in6_addr {
                    s6_addr: v6.ip().octets(),
                },
                sin6_scope_id: v6.scope_id(),
            };
            unsafe {
                std::ptr::write(
                    std::ptr::from_mut(&mut *storage).cast::<libc::sockaddr_in6>(),
                    sin6,
                );
            }
            (
                storage,
                std::mem::size_of::<libc::sockaddr_in6>() as libc::socklen_t,
            )
        }
    }
}

/// Completion result codes that mean a timer already expired.
#[cfg(target_os = "linux")]
const TIMER_EXPIRED: &[i32] = &[-libc::ETIME];
/// Timers complete with `res >= 0` on Windows, so no error code means "expired".
#[cfg(windows)]
const TIMER_EXPIRED: &[i32] = &[];

/// Cancel results that mean the target was already finished (treated as success).
#[cfg(target_os = "linux")]
const CANCEL_ALREADY_DONE: &[i32] = &[-libc::ENOENT, -libc::EALREADY];
#[cfg(windows)]
const CANCEL_ALREADY_DONE: &[i32] = &[-(windows_sys::Win32::Foundation::ERROR_NOT_FOUND as i32)];

#[cfg(target_os = "linux")]
fn cqe_errno_to_error(res: i32) -> IoError {
    let errno = res.saturating_neg();
    match errno {
        libc::ECANCELED => IoError::Cancelled,
        libc::ETIMEDOUT | libc::ETIME => IoError::TimedOut,
        _ => IoError::Os(io::Error::from_raw_os_error(errno)),
    }
}

/// Maps a negated Win32 error code (as stored in `raw_cqes`) to an `IoError`.
#[cfg(windows)]
fn cqe_errno_to_error(res: i32) -> IoError {
    use windows_sys::Win32::Foundation::{ERROR_OPERATION_ABORTED, ERROR_TIMEOUT, WAIT_TIMEOUT};
    let code = res.saturating_neg();
    match u32::try_from(code) {
        Ok(ERROR_OPERATION_ABORTED) => IoError::Cancelled,
        Ok(ERROR_TIMEOUT | WAIT_TIMEOUT) => IoError::TimedOut,
        _ => IoError::Os(io::Error::from_raw_os_error(code)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_validation_rejects_bad_values() {
        let bad_zero = ReactorConfig::default().with_ring_entries(0);
        assert!(bad_zero.validate().is_err());

        let bad_non_pow2 = ReactorConfig::default().with_ring_entries(100);
        assert!(bad_non_pow2.validate().is_err());

        let bad_batch = ReactorConfig::default().with_sq_batch_threshold(0);
        assert!(bad_batch.validate().is_err());

        let good = ReactorConfig::default()
            .with_ring_entries(64)
            .with_sq_batch_threshold(8);
        assert!(good.validate().is_ok());
    }

    #[test]
    fn available_cores_is_positive() {
        assert!(available_cores() >= 1);
    }

    #[test]
    fn reactor_config_tcp_option_defaults_and_builders() {
        let cfg = ReactorConfig::default();
        assert!(cfg.tcp_nodelay);
        assert!(cfg.tcp_fastopen_connect);

        let custom = cfg.with_tcp_nodelay(false).with_tcp_fastopen_connect(false);
        assert!(!custom.tcp_nodelay);
        assert!(!custom.tcp_fastopen_connect);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn outbound_tcp_socket_applies_nodelay_and_handles_tfo_gracefully() {
        use rustix::net::sockopt;

        let addr: SocketAddr = "127.0.0.1:443".parse().expect("valid SocketAddr");

        let fd_enabled =
            create_nonblocking_socket(addr, false, true, true).expect("create tcp socket");
        assert!(
            sockopt::tcp_nodelay(&fd_enabled).expect("get tcp_nodelay"),
            "TCP_NODELAY should be enabled when configured true"
        );

        let fd_disabled =
            create_nonblocking_socket(addr, false, false, false).expect("create tcp socket");
        assert!(
            !sockopt::tcp_nodelay(&fd_disabled).expect("get tcp_nodelay"),
            "TCP_NODELAY should be disabled when configured false"
        );
    }

    #[cfg(any(target_os = "linux", windows))]
    fn try_create_test_reactor() -> Option<UringReactor> {
        let cfg = ReactorConfig::default()
            .with_ring_entries(64)
            .with_buf_pool(BufPoolConfig::new(16, 4096))
            .with_sq_batch_threshold(8);
        match UringReactor::new(cfg) {
            Ok(r) => Some(r),
            Err(IoError::RingSetup(ref e))
                if matches!(
                    e.raw_os_error(),
                    Some(libc::ENOSYS) | Some(libc::EPERM) | Some(libc::EACCES)
                ) =>
            {
                None
            }
            Err(err) => panic!("unexpected reactor creation failure: {err}"),
        }
    }

    #[cfg(target_os = "linux")]
    fn adopt_socketpair(reactor: &mut UringReactor) -> (ConnId, std::os::unix::net::UnixStream) {
        let (ours, peer) = std::os::unix::net::UnixStream::pair().expect("socketpair");
        ours.set_nonblocking(true).expect("nonblocking");
        let addr: SocketAddr = "127.0.0.1:9".parse().expect("addr");
        let conn = reactor
            .adopt_stream(OwnedFd::from(ours), addr)
            .expect("adopt_stream");
        (conn, peer)
    }

    /// Adopts one end of a loopback TCP pair; the peer end is returned for the test to use.
    #[cfg(windows)]
    fn adopt_socketpair(reactor: &mut UringReactor) -> (ConnId, std::net::TcpStream) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        let addr = listener.local_addr().expect("local_addr");
        let ours = std::net::TcpStream::connect(addr).expect("connect");
        let (peer, _) = listener.accept().expect("accept");
        ours.set_nonblocking(true).expect("nonblocking");
        let conn = reactor
            .adopt_stream(ours.into(), addr)
            .expect("adopt_stream");
        (conn, peer)
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn failed_recv_push_returns_buffer_and_tracks_nothing() {
        let Some(mut reactor) = try_create_test_reactor() else {
            return;
        };
        let (conn, _peer) = adopt_socketpair(&mut reactor);
        let buf = reactor.acquire_buf().expect("buf");
        let idx = buf.buf_index();
        reactor.fail_next_push = true;
        match reactor.submit_recv(conn, buf) {
            Err((returned, IoError::RingFull)) => assert_eq!(returned.buf_index(), idx),
            Err((_, err)) => panic!("unexpected error: {err}"),
            Ok(op) => panic!("unsubmitted recv reported as {op:?}"),
        }
        assert_eq!(reactor.stats().active_ops, 0);
        assert_eq!(reactor.buf_pool().in_use(), 0);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn failed_send_push_returns_buffer_and_tracks_nothing() {
        let Some(mut reactor) = try_create_test_reactor() else {
            return;
        };
        let (conn, _peer) = adopt_socketpair(&mut reactor);
        let mut buf = reactor.acquire_buf().expect("buf");
        buf.extend_from_slice(b"payload").expect("fill");
        reactor.fail_next_push = true;
        match reactor.submit_send(conn, buf) {
            Err((returned, IoError::RingFull)) => assert_eq!(returned.as_slice(), b"payload"),
            Err((_, err)) => panic!("unexpected error: {err}"),
            Ok(op) => panic!("unsubmitted send reported as {op:?}"),
        }
        assert_eq!(reactor.stats().active_ops, 0);
        assert_eq!(reactor.buf_pool().in_use(), 0);
    }

    /// A fixed-buffer send to a peer that has gone away must surface as an
    /// error, not kill the process with SIGPIPE, even when the host left
    /// SIGPIPE at its default disposition (Rust's std ignores it for Rust
    /// binaries, so the check runs in a child that restores the default).
    #[cfg(target_os = "linux")]
    #[test]
    fn fixed_send_to_closed_peer_reports_error_without_sigpipe() {
        const CHILD: &str = "URING_NET_SIGPIPE_CHILD";
        const NAME: &str =
            "reactor::tests::fixed_send_to_closed_peer_reports_error_without_sigpipe";
        if std::env::var_os(CHILD).is_none() {
            let exe = std::env::current_exe().expect("test binary path");
            let out = std::process::Command::new(exe)
                .args(["--exact", NAME, "--test-threads=1", "--nocapture"])
                .env(CHILD, "1")
                .output()
                .expect("spawn child test");
            assert!(
                out.status.success(),
                "child test failed ({:?}):\n{}{}",
                out.status,
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            );
            return;
        }

        // SAFETY: restores the default disposition before any reactor exists;
        // no handler is installed.
        unsafe {
            libc::signal(libc::SIGPIPE, libc::SIG_DFL);
        }
        let Some(mut reactor) = try_create_test_reactor() else {
            return;
        };
        assert!(
            reactor.buf_pool().is_registered(),
            "test needs the WRITE_FIXED path"
        );
        let (conn, peer) = adopt_socketpair(&mut reactor);
        drop(peer);
        let mut buf = reactor.acquire_buf().expect("buf");
        buf.extend_from_slice(b"x").expect("fill");
        let op = reactor
            .submit_send(conn, buf)
            .map_err(|(_, e)| e)
            .expect("submit");
        let done = reactor.wait_for_op(op).expect("wait send");
        match done.kind {
            CompletionKind::Send {
                result: Err(err), ..
            } => {
                assert!(err.is_closed(), "unexpected send error: {err}");
            }
            CompletionKind::Send { result: Ok(n), .. } => panic!("send to closed peer wrote {n}"),
            other => panic!("unexpected completion {other:?}"),
        }
    }

    #[cfg(any(target_os = "linux", windows))]
    #[test]
    fn cancel_and_drain_reaps_inflight_ops_before_buffers_are_released() {
        let Some(mut reactor) = try_create_test_reactor() else {
            return;
        };
        let (conn, _peer) = adopt_socketpair(&mut reactor);
        let rx = reactor.acquire_buf().expect("rx");
        reactor
            .submit_recv(conn, rx)
            .map_err(|(_, e)| e)
            .expect("recv");
        reactor
            .submit_timeout(Duration::from_secs(30))
            .expect("timeout");
        reactor.flush().expect("flush");
        assert_eq!(reactor.stats().active_ops, 2);
        assert_eq!(reactor.buf_pool().in_use(), 1);

        assert!(reactor.cancel_and_drain(Duration::from_secs(5)));
        assert_eq!(reactor.stats().active_ops, 0);
        assert_eq!(reactor.buf_pool().in_use(), 0);
        let mut out = Vec::new();
        assert_eq!(reactor.poll_completions(&mut out), 0, "no stray CQEs left");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn drop_with_inflight_registered_recv_frees_slab_after_drain() {
        let before = crate::bufpool::slab_frees_for_test();
        {
            let Some(mut reactor) = try_create_test_reactor() else {
                return;
            };
            assert!(reactor.buf_pool().is_registered());
            let (conn, _peer) = adopt_socketpair(&mut reactor);
            let rx = reactor.acquire_buf().expect("rx");
            reactor
                .submit_recv(conn, rx)
                .map_err(|(_, e)| e)
                .expect("recv");
            reactor.flush().expect("flush");
            assert_eq!(reactor.stats().active_ops, 1);
        }
        assert_eq!(crate::bufpool::slab_frees_for_test(), before + 1);
    }

    #[cfg(any(target_os = "linux", windows))]
    #[test]
    fn timeout_and_cancel_ops() {
        let Some(mut reactor) = try_create_test_reactor() else {
            return;
        };

        let t_op = reactor
            .submit_timeout(Duration::from_millis(15))
            .expect("submit_timeout");
        let comp = reactor.wait_for_op(t_op).expect("wait_for_op");
        assert!(matches!(
            comp.kind,
            CompletionKind::Timeout { result: Ok(()) }
        ));

        let long_op = reactor
            .submit_timeout(Duration::from_secs(30))
            .expect("submit long timeout");
        let cancel_op = reactor.submit_cancel(long_op).expect("submit_cancel");
        let _ = reactor.wait_for_op(cancel_op).expect("wait cancel");
        let long_comp = reactor.wait_for_op(long_op).expect("wait cancelled op");
        assert!(matches!(
            long_comp.kind,
            CompletionKind::Timeout {
                result: Err(IoError::Cancelled)
            }
        ));
    }

    #[cfg(any(target_os = "linux", windows))]
    #[test]
    fn loopback_tcp_connect_send_recv_close() {
        use std::io::{Read, Write};
        use std::net::TcpListener;
        use std::thread;

        let Some(mut reactor) = try_create_test_reactor() else {
            return;
        };

        let listener = TcpListener::bind("127.0.0.1:0").expect("bind loopback");
        let addr = listener.local_addr().expect("local_addr");

        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept");
            let mut buf = [0u8; 64];
            let n = stream.read(&mut buf).expect("server read");
            stream.write_all(&buf[..n]).expect("server write");
        });

        let sock = UringSocket::connect(&mut reactor, addr).expect("connect");
        assert!(reactor.is_connected(sock.conn_id()));
        assert_eq!(sock.peer_addr(), addr);

        let mut tx = reactor.acquire_buf().expect("tx buf");
        tx.extend_from_slice(b"ping-uring").expect("fill tx");
        let tx = sock.send_all(&mut reactor, tx).expect("send_all");
        assert!(tx.is_empty());
        drop(tx);

        let rx = reactor.acquire_buf().expect("rx buf");
        let (rx, n) = sock.recv_into(&mut reactor, rx).expect("recv_into");
        assert_eq!(n, b"ping-uring".len());
        assert_eq!(rx.as_slice(), b"ping-uring");
        drop(rx);

        sock.close(&mut reactor).expect("close");
        server.join().expect("server thread");

        let stats = reactor.stats();
        assert_eq!(stats.active_ops, 0);
        assert_eq!(stats.active_conns, 0);
        assert!(stats.submitted >= 4);
        assert!(stats.completed >= 4);
    }

    #[cfg(any(target_os = "linux", windows))]
    #[test]
    fn callback_driven_echo() {
        use std::cell::Cell;
        use std::io::{Read, Write};
        use std::net::TcpListener;
        use std::rc::Rc;
        use std::thread;

        let Some(mut reactor) = try_create_test_reactor() else {
            return;
        };

        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let addr = listener.local_addr().expect("local_addr");
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept");
            let mut buf = [0u8; 32];
            let n = stream.read(&mut buf).expect("read");
            stream.write_all(&buf[..n]).expect("write");
        });

        let connected_sock: Rc<Cell<Option<UringSocket>>> = Rc::new(Cell::new(None));
        let slot = Rc::clone(&connected_sock);
        UringSocket::connect_async(&mut reactor, addr, move |res| {
            slot.set(res.ok());
        })
        .expect("connect_async");

        let mut scratch = Vec::new();
        while connected_sock.get().is_none() {
            reactor.run_once(1, &mut scratch).expect("run_once");
        }
        let sock = connected_sock.get().expect("connected");
        sock.send_all_slice(&mut reactor, b"cb-test")
            .expect("send_all_slice");

        let rx = reactor.acquire_buf().expect("rx");
        let (rx, n) = sock
            .recv_into_timeout(&mut reactor, rx, Duration::from_secs(2))
            .expect("recv_into_timeout");
        assert_eq!(&rx.as_slice()[..n], b"cb-test");
        drop(rx);

        sock.close(&mut reactor).expect("close");
        server.join().expect("join");
    }
}

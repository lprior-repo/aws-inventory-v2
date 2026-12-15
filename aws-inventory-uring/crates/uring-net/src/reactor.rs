use std::collections::{HashMap, VecDeque};
use std::io;
use std::net::SocketAddr;
use std::time::Duration;

use thiserror::Error;
use tracing::{debug, trace, warn};

use crate::bufpool::{BufPool, BufPoolConfig, BufPoolError, OwnedBuf};

#[cfg(target_os = "linux")]
use std::os::fd::{AsRawFd, IntoRawFd, OwnedFd, RawFd};

#[cfg(target_os = "linux")]
use io_uring::{IoUring, opcode, squeue, types};

pub const DEFAULT_RING_ENTRIES: u32 = 1024;

pub const DEFAULT_SQ_BATCH_THRESHOLD: usize = 32;

pub const MAX_WAIT_ITERATIONS: usize = 65_536;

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

#[cfg(not(target_os = "linux"))]
pub fn pin_current_thread(_core_id: usize) -> Result<(), IoError> {
    Err(IoError::UnsupportedPlatform)
}

#[cfg(target_os = "linux")]
struct ConnEntry {
    fd: Option<OwnedFd>,
    peer_addr: SocketAddr,
    connected: bool,
}

#[cfg(target_os = "linux")]
enum OpState {
    Connect {
        conn: ConnId,
        _addr: Box<libc::sockaddr_storage>,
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
        _ts: Box<types::Timespec>,
    },
    Cancel {
        target: OpId,
    },
}

#[cfg(target_os = "linux")]
struct InFlightOp {
    state: OpState,
    callback: Option<CompletionCallback>,
}

pub struct UringReactor {
    #[cfg(target_os = "linux")]
    ring: IoUring,
    config: ReactorConfig,
    buf_pool: BufPool,
    #[cfg(target_os = "linux")]
    conns: HashMap<ConnId, ConnEntry>,
    #[cfg(target_os = "linux")]
    ops: HashMap<OpId, InFlightOp>,
    ready_queue: VecDeque<Completion>,
    raw_cqes: Vec<(u64, i32)>,
    next_conn_id: u64,
    next_op_id: u64,
    pending_sqes: usize,
    submitted_total: u64,
    completed_total: u64,
    sq_flushes: u64,
}

#[cfg(target_os = "linux")]
impl Drop for UringReactor {
    fn drop(&mut self) {
        if let Err(err) = self.buf_pool.unregister_from_ring(&self.ring.submitter()) {
            trace!(
                ?err,
                "unregister_buffers during reactor drop returned error"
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
        })
    }

    #[cfg(not(target_os = "linux"))]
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
        #[cfg(target_os = "linux")]
        let (active_ops, active_conns) = (self.ops.len(), self.conns.len());
        #[cfg(not(target_os = "linux"))]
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

    #[cfg(target_os = "linux")]
    #[must_use]
    pub fn peer_addr(&self, conn: ConnId) -> Option<SocketAddr> {
        self.conns.get(&conn).map(|c| c.peer_addr)
    }

    #[cfg(not(target_os = "linux"))]
    #[must_use]
    pub fn peer_addr(&self, _conn: ConnId) -> Option<SocketAddr> {
        None
    }

    #[cfg(target_os = "linux")]
    #[must_use]
    pub fn is_connected(&self, conn: ConnId) -> bool {
        self.conns.get(&conn).is_some_and(|c| c.connected)
    }

    #[cfg(not(target_os = "linux"))]
    #[must_use]
    pub fn is_connected(&mut self, _conn: ConnId) -> bool {
        false
    }

    #[cfg(target_os = "linux")]
    pub fn adopt_stream(&mut self, fd: OwnedFd, peer_addr: SocketAddr) -> Result<ConnId, IoError> {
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

    #[cfg(not(target_os = "linux"))]
    pub fn adopt_stream(
        &mut self,
        _fd: std::os::fd::OwnedFd,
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

    #[cfg(target_os = "linux")]
    pub fn set_callback(&mut self, op_id: OpId, cb: CompletionCallback) -> Result<(), IoError> {
        let entry = self.ops.get_mut(&op_id).ok_or(IoError::UnknownOp(op_id))?;
        entry.callback = Some(cb);
        Ok(())
    }

    #[cfg(not(target_os = "linux"))]
    pub fn set_callback(&mut self, _op_id: OpId, _cb: CompletionCallback) -> Result<(), IoError> {
        Err(IoError::UnsupportedPlatform)
    }

    #[cfg(target_os = "linux")]
    pub fn submit_connect(&mut self, addr: SocketAddr) -> Result<(ConnId, OpId), IoError> {
        self.submit_connect_inner(addr, false, None)
    }

    #[cfg(target_os = "linux")]
    pub fn submit_connect_with_cb(
        &mut self,
        addr: SocketAddr,
        cb: CompletionCallback,
    ) -> Result<(ConnId, OpId), IoError> {
        self.submit_connect_inner(addr, false, Some(cb))
    }

    #[cfg(target_os = "linux")]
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

    #[cfg(target_os = "linux")]
    pub fn submit_recv(
        &mut self,
        conn: ConnId,
        buf: OwnedBuf,
    ) -> Result<OpId, (OwnedBuf, IoError)> {
        self.submit_recv_inner(conn, buf, None)
    }

    #[cfg(target_os = "linux")]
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

        self.ops.insert(
            op_id,
            InFlightOp {
                state: OpState::Recv { conn, buf },
                callback,
            },
        );

        if let Err(err) = self.push_sqe(sqe) {
            let recovered = self.ops.remove(&op_id);
            if let Some(InFlightOp {
                state: OpState::Recv { buf, .. },
                ..
            }) = recovered
            {
                return Err((buf, err));
            }
            match self.buf_pool.acquire() {
                Ok(fallback) => return Err((fallback, err)),
                Err(pool_err) => {
                    let _ = pool_err;
                }
            }
        }

        Ok(op_id)
    }

    #[cfg(target_os = "linux")]
    pub fn submit_send(
        &mut self,
        conn: ConnId,
        buf: OwnedBuf,
    ) -> Result<OpId, (OwnedBuf, IoError)> {
        self.submit_send_inner(conn, buf, None)
    }

    #[cfg(target_os = "linux")]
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

        self.ops.insert(
            op_id,
            InFlightOp {
                state: OpState::Send { conn, buf },
                callback,
            },
        );

        if let Err(err) = self.push_sqe(sqe) {
            let recovered = self.ops.remove(&op_id);
            if let Some(InFlightOp {
                state: OpState::Send { buf, .. },
                ..
            }) = recovered
            {
                return Err((buf, err));
            }
        }

        Ok(op_id)
    }

    #[cfg(target_os = "linux")]
    pub fn submit_close(&mut self, conn: ConnId) -> Result<OpId, IoError> {
        self.submit_close_inner(conn, None)
    }

    #[cfg(target_os = "linux")]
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

    #[cfg(target_os = "linux")]
    pub fn submit_timeout(&mut self, duration: Duration) -> Result<OpId, IoError> {
        self.submit_timeout_inner(duration, None)
    }

    #[cfg(target_os = "linux")]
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

    #[cfg(target_os = "linux")]
    pub fn submit_cancel(&mut self, target: OpId) -> Result<OpId, IoError> {
        self.submit_cancel_inner(target, None)
    }

    #[cfg(target_os = "linux")]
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
        {
            let mut cq = self.ring.completion();
            let cq_bound = cq.len();
            raw_cqes.reserve(cq_bound);
            for cqe in (&mut cq).take(cq_bound) {
                raw_cqes.push((cqe.user_data(), cqe.result()));
            }
        }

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

    #[cfg(target_os = "linux")]
    pub fn run_once(&mut self, want: usize, out: &mut Vec<Completion>) -> Result<usize, IoError> {
        if !self.ready_queue.is_empty() && want <= self.ready_queue.len() {
            return Ok(self.poll_completions(out));
        }
        self.submit_and_wait(want)?;
        Ok(self.poll_completions(out))
    }

    #[cfg(target_os = "linux")]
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

    #[cfg(target_os = "linux")]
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
                let _ = self.submit_cancel_with_cb(target, Box::new(|_| {}));
                let _ = self.flush();
                if self.ops.contains_key(&target) {
                    let _ = self.wait_for_op(target);
                }
                return Err(IoError::TimedOut);
            }
        }

        let _ = self.submit_cancel_with_cb(timeout_op, Box::new(|_| {}));
        let _ = self.submit_cancel_with_cb(target, Box::new(|_| {}));
        let _ = self.flush();
        Err(IoError::TimedOut)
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

    #[cfg(target_os = "linux")]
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
                let result = if res == -libc::ETIME || res >= 0 {
                    Ok(())
                } else {
                    Err(cqe_errno_to_error(res))
                };
                CompletionKind::Timeout { result }
            }
            OpState::Cancel { target } => {
                let result = if res >= 0 || res == -libc::ENOENT || res == -libc::EALREADY {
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

    #[cfg(target_os = "linux")]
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

    #[cfg(target_os = "linux")]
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

    #[cfg(target_os = "linux")]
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

    #[cfg(target_os = "linux")]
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

    #[cfg(target_os = "linux")]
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

    #[cfg(target_os = "linux")]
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

    #[cfg(target_os = "linux")]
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

    #[cfg(target_os = "linux")]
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

    #[cfg(target_os = "linux")]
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

    #[cfg(target_os = "linux")]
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

    #[cfg(target_os = "linux")]
    pub fn close(self, reactor: &mut UringReactor) -> Result<(), IoError> {
        let op_id = reactor.submit_close(self.conn_id)?;
        let completion = reactor.wait_for_op(op_id)?;
        match completion.kind {
            CompletionKind::Close { result, .. } => result,
            _ => Ok(()),
        }
    }

    #[cfg(target_os = "linux")]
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

    #[cfg(target_os = "linux")]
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

    #[cfg(target_os = "linux")]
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

#[cfg(target_os = "linux")]
fn cqe_errno_to_error(res: i32) -> IoError {
    let errno = res.saturating_neg();
    match errno {
        libc::ECANCELED => IoError::Cancelled,
        libc::ETIMEDOUT | libc::ETIME => IoError::TimedOut,
        _ => IoError::Os(io::Error::from_raw_os_error(errno)),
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

    #[cfg(target_os = "linux")]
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

    #[cfg(target_os = "linux")]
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

    #[cfg(target_os = "linux")]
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

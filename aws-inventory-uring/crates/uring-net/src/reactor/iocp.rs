//!

use std::cmp::Reverse;
use std::io;
use std::mem;
use std::net::{Ipv6Addr, SocketAddr};
use std::os::windows::io::{AsRawSocket, IntoRawSocket, OwnedSocket};
use std::ptr;
use std::time::{Duration, Instant};

use socket2::{Domain, Protocol, SockAddr, Socket, Type};
use tracing::{trace, warn};
use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_GEN_FAILURE, ERROR_IO_PENDING, ERROR_NOT_FOUND, ERROR_OPERATION_ABORTED,
    HANDLE, INVALID_HANDLE_VALUE, RtlNtStatusToDosError, WAIT_TIMEOUT,
};
use windows_sys::Win32::Networking::WinSock::{
    LPFN_CONNECTEX, SIO_GET_EXTENSION_FUNCTION_POINTER, SO_UPDATE_CONNECT_CONTEXT, SOCKADDR,
    SOCKET, SOL_SOCKET, WSABUF, WSAID_CONNECTEX, WSAIoctl, WSARecv, WSASend, closesocket,
    setsockopt,
};
use windows_sys::Win32::System::IO::{
    CancelIoEx, CreateIoCompletionPort, GetQueuedCompletionStatusEx, OVERLAPPED, OVERLAPPED_ENTRY,
    PostQueuedCompletionStatus,
};
use windows_sys::Win32::System::Threading::INFINITE;
use windows_sys::core::GUID;

use std::sync::Arc;

use super::{
    Completion, CompletionCallback, ConnEntry, ConnId, DROP_DRAIN_TIMEOUT, InFlightOp, IoError,
    OpId, OpState, OwnedStream, ReactorConfig, UringReactor, pin_current_thread,
};
use crate::bufpool::{BufPool, BufPoolError, OwnedBuf};

const PORT_BATCH: usize = 64;

pub(super) struct Port(HANDLE);

unsafe impl Send for Port {}
unsafe impl Sync for Port {}

impl Port {
    fn new() -> io::Result<Self> {
        let handle = unsafe { CreateIoCompletionPort(INVALID_HANDLE_VALUE, ptr::null_mut(), 0, 1) };
        if handle.is_null() {
            Err(io::Error::last_os_error())
        } else {
            Ok(Self(handle))
        }
    }

    fn associate(&self, sock: usize) -> io::Result<()> {
        let handle = unsafe { CreateIoCompletionPort(sock as HANDLE, self.0, 0, 0) };
        if handle.is_null() {
            Err(io::Error::last_os_error())
        } else {
            Ok(())
        }
    }

    pub(super) fn wake(&self) -> io::Result<()> {
        let ok = unsafe { PostQueuedCompletionStatus(self.0, 0, 0, ptr::null_mut()) };
        if ok == 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(())
        }
    }
}

impl Drop for Port {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0) };
    }
}

#[repr(C)]
pub(super) struct Overlapped {
    ov: OVERLAPPED,
    op_id: u64,
    sock: usize,
    wsabuf: WSABUF,
    flags: u32,
}

impl Overlapped {
    fn boxed(op_id: OpId, sock: usize) -> Box<Self> {
        Box::new(Self {
            ov: unsafe { mem::zeroed() },
            op_id: op_id.0,
            sock,
            wsabuf: WSABUF {
                len: 0,
                buf: ptr::null_mut(),
            },
            flags: 0,
        })
    }
}

fn os_code(e: &io::Error) -> i32 {
    e.raw_os_error()
        .filter(|code| *code != 0)
        .unwrap_or(ERROR_GEN_FAILURE as i32)
}

fn immediate_failure(succeeded: bool) -> Option<i32> {
    if succeeded {
        return None;
    }
    let err = io::Error::last_os_error();
    if err.raw_os_error() == Some(ERROR_IO_PENDING as i32) {
        None
    } else {
        Some(os_code(&err))
    }
}

fn load_connect_ex() -> Result<LPFN_CONNECTEX, IoError> {
    let probe = Socket::new(Domain::IPV4, Type::STREAM, Some(Protocol::TCP))?;
    let guid: GUID = WSAID_CONNECTEX;
    let mut func: LPFN_CONNECTEX = None;
    let mut bytes: u32 = 0;
    let rc = unsafe {
        WSAIoctl(
            probe.as_raw_socket() as SOCKET,
            SIO_GET_EXTENSION_FUNCTION_POINTER,
            ptr::from_ref(&guid).cast(),
            u32::try_from(mem::size_of::<GUID>()).unwrap_or(u32::MAX),
            ptr::from_mut(&mut func).cast(),
            u32::try_from(mem::size_of::<LPFN_CONNECTEX>()).unwrap_or(u32::MAX),
            &mut bytes,
            ptr::null_mut(),
            None,
        )
    };
    if rc != 0 {
        return Err(IoError::Os(io::Error::last_os_error()));
    }
    if func.is_none() {
        return Err(IoError::Os(io::Error::other("ConnectEx is unavailable")));
    }
    Ok(func)
}

impl UringReactor {
    pub fn new(config: ReactorConfig) -> Result<Self, IoError> {
        config.validate()?;

        if let Some(core_id) = config.core_id {
            pin_current_thread(core_id)?;
        }

        let buf_pool = BufPool::new(config.buf_pool)?;
        let port = Port::new()?;
        let connect_ex = load_connect_ex()?;

        Ok(Self {
            port: Arc::new(port),
            woken: false,
            connect_ex,
            timers: std::collections::BinaryHeap::new(),
            config,
            buf_pool,
            conns: std::collections::HashMap::new(),
            ops: std::collections::HashMap::new(),
            ready_queue: std::collections::VecDeque::new(),
            raw_cqes: Vec::new(),
            next_conn_id: 1,
            next_op_id: 1,
            submitted_total: 0,
            completed_total: 0,
            sq_flushes: 0,
        })
    }

    pub fn adopt_stream(
        &mut self,
        fd: OwnedStream,
        peer_addr: SocketAddr,
    ) -> Result<ConnId, IoError> {
        self.port.associate(fd.as_raw_socket() as usize)?;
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

    fn conn_raw_socket(&self, conn: ConnId) -> Result<usize, IoError> {
        let entry = self.conns.get(&conn).ok_or(IoError::UnknownConn(conn))?;
        entry
            .fd
            .as_ref()
            .map(|fd| fd.as_raw_socket() as usize)
            .ok_or(IoError::Closed)
    }

    fn track_io(
        &mut self,
        op_id: OpId,
        state: OpState,
        callback: Option<CompletionCallback>,
        ov: Box<Overlapped>,
        succeeded: bool,
    ) {
        let failed = immediate_failure(succeeded);
        self.ops.insert(
            op_id,
            InFlightOp {
                state,
                callback,
                ov: Some(ov),
            },
        );
        if let Some(code) = failed {
            self.raw_cqes.push((op_id.0, -code));
        }
    }

    pub(super) fn submit_connect_inner(
        &mut self,
        addr: SocketAddr,
        udp: bool,
        callback: Option<CompletionCallback>,
    ) -> Result<(ConnId, OpId), IoError> {
        let domain = match addr {
            SocketAddr::V4(_) => Domain::IPV4,
            SocketAddr::V6(_) => Domain::IPV6,
        };
        let (sock_type, proto) = if udp {
            (Type::DGRAM, Protocol::UDP)
        } else {
            (Type::STREAM, Protocol::TCP)
        };
        let sock = Socket::new(domain, sock_type, Some(proto))?;
        if !udp {
            if let Err(e) = sock.set_tcp_nodelay(self.config.tcp_nodelay) {
                trace!(?e, "set_nodelay failed");
            }
            if let Err(e) = sock.set_keepalive(true) {
                trace!(?e, "set_keepalive failed");
            }
            let any = match addr {
                SocketAddr::V4(_) => SocketAddr::from(([0, 0, 0, 0], 0)),
                SocketAddr::V6(_) => SocketAddr::from((Ipv6Addr::UNSPECIFIED, 0)),
            };
            sock.bind(&SockAddr::from(any))?;
        }

        let sock_addr = SockAddr::from(addr);
        let sock_raw = sock.as_raw_socket() as usize;
        self.port.associate(sock_raw)?;
        let conn_id = self.alloc_conn_id();
        let op_id = self.alloc_op_id();
        self.submitted_total = self.submitted_total.saturating_add(1);

        if udp {
            let res = match sock.connect(&sock_addr) {
                Ok(()) => 0,
                Err(e) => -os_code(&e),
            };
            self.conns.insert(
                conn_id,
                ConnEntry {
                    fd: Some(OwnedSocket::from(sock)),
                    peer_addr: addr,
                    connected: false,
                },
            );
            self.ops.insert(
                op_id,
                InFlightOp {
                    state: OpState::Connect {
                        conn: conn_id,
                        _addr: Box::new(sock_addr),
                    },
                    callback,
                    ov: None,
                },
            );
            self.raw_cqes.push((op_id.0, res));
            return Ok((conn_id, op_id));
        }

        let Some(connect_ex) = self.connect_ex else {
            return Err(IoError::Os(io::Error::other("ConnectEx is unavailable")));
        };
        let addr_box = Box::new(sock_addr);
        let mut ov = Overlapped::boxed(op_id, sock_raw);
        let ov_ptr: *mut Overlapped = ptr::from_mut(&mut *ov);
        self.conns.insert(
            conn_id,
            ConnEntry {
                fd: Some(OwnedSocket::from(sock)),
                peer_addr: addr,
                connected: false,
            },
        );
        let rc = unsafe {
            connect_ex(
                sock_raw as SOCKET,
                addr_box.as_ptr().cast::<SOCKADDR>(),
                addr_box.len() as i32,
                ptr::null(),
                0,
                ptr::null_mut(),
                ov_ptr.cast::<OVERLAPPED>(),
            )
        };
        self.track_io(
            op_id,
            OpState::Connect {
                conn: conn_id,
                _addr: addr_box,
            },
            callback,
            ov,
            rc != 0,
        );
        Ok((conn_id, op_id))
    }

    pub(super) fn submit_recv_inner(
        &mut self,
        conn: ConnId,
        mut buf: OwnedBuf,
        callback: Option<CompletionCallback>,
    ) -> Result<OpId, (OwnedBuf, IoError)> {
        let sock = match self.conn_raw_socket(conn) {
            Ok(sock) => sock,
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
        let len = u32::try_from(avail).unwrap_or(u32::MAX);
        let data = buf.as_writable_ptr();

        let op_id = self.alloc_op_id();
        self.submitted_total = self.submitted_total.saturating_add(1);
        let mut ov = Overlapped::boxed(op_id, sock);
        let p: *mut Overlapped = ptr::from_mut(&mut *ov);
        let rc = unsafe {
            (*p).wsabuf = WSABUF { len, buf: data };
            WSARecv(
                sock as SOCKET,
                &raw const (*p).wsabuf,
                1,
                ptr::null_mut(),
                &raw mut (*p).flags,
                p.cast::<OVERLAPPED>(),
                None,
            )
        };
        self.track_io(op_id, OpState::Recv { conn, buf }, callback, ov, rc == 0);
        Ok(op_id)
    }

    pub(super) fn submit_send_inner(
        &mut self,
        conn: ConnId,
        buf: OwnedBuf,
        callback: Option<CompletionCallback>,
    ) -> Result<OpId, (OwnedBuf, IoError)> {
        let sock = match self.conn_raw_socket(conn) {
            Ok(sock) => sock,
            Err(err) => return Err((buf, err)),
        };

        let len = u32::try_from(buf.len()).unwrap_or(u32::MAX);
        let data = buf.as_readable_ptr().cast_mut();

        let op_id = self.alloc_op_id();
        self.submitted_total = self.submitted_total.saturating_add(1);
        let mut ov = Overlapped::boxed(op_id, sock);
        let p: *mut Overlapped = ptr::from_mut(&mut *ov);
        let rc = unsafe {
            (*p).wsabuf = WSABUF { len, buf: data };
            WSASend(
                sock as SOCKET,
                &raw const (*p).wsabuf,
                1,
                ptr::null_mut(),
                0,
                p.cast::<OVERLAPPED>(),
                None,
            )
        };
        self.track_io(op_id, OpState::Send { conn, buf }, callback, ov, rc == 0);
        Ok(op_id)
    }

    pub(super) fn submit_close_inner(
        &mut self,
        conn: ConnId,
        callback: Option<CompletionCallback>,
    ) -> Result<OpId, IoError> {
        let entry = self
            .conns
            .get_mut(&conn)
            .ok_or(IoError::UnknownConn(conn))?;
        let fd = entry.fd.take().ok_or(IoError::Closed)?;
        let op_id = self.alloc_op_id();
        self.submitted_total = self.submitted_total.saturating_add(1);
        let sock = fd.into_raw_socket() as SOCKET;
        let rc = unsafe { closesocket(sock) };
        let res = if rc == 0 {
            0
        } else {
            -os_code(&io::Error::last_os_error())
        };
        self.ops.insert(
            op_id,
            InFlightOp {
                state: OpState::Close { conn },
                callback,
                ov: None,
            },
        );
        self.raw_cqes.push((op_id.0, res));
        Ok(op_id)
    }

    pub(super) fn submit_timeout_inner(
        &mut self,
        duration: Duration,
        callback: Option<CompletionCallback>,
    ) -> Result<OpId, IoError> {
        let deadline = Instant::now()
            .checked_add(duration)
            .ok_or_else(|| IoError::InvalidConfig(format!("timeout {duration:?} overflows")))?;
        let op_id = self.alloc_op_id();
        self.submitted_total = self.submitted_total.saturating_add(1);
        self.timers.push(Reverse((deadline, op_id.0)));
        self.ops.insert(
            op_id,
            InFlightOp {
                state: OpState::Timeout { cancelled: false },
                callback,
                ov: None,
            },
        );
        Ok(op_id)
    }

    pub(super) fn submit_cancel_inner(
        &mut self,
        target: OpId,
        callback: Option<CompletionCallback>,
    ) -> Result<OpId, IoError> {
        let op_id = self.alloc_op_id();
        self.submitted_total = self.submitted_total.saturating_add(1);
        let res = self.cancel_target(target);
        self.ops.insert(
            op_id,
            InFlightOp {
                state: OpState::Cancel { target },
                callback,
                ov: None,
            },
        );
        self.raw_cqes.push((op_id.0, res));
        Ok(op_id)
    }

    fn cancel_target(&mut self, target: OpId) -> i32 {
        let Some(op) = self.ops.get_mut(&target) else {
            return -(ERROR_NOT_FOUND as i32);
        };
        if let OpState::Timeout { cancelled, .. } = &mut op.state {
            if !*cancelled {
                *cancelled = true;
                self.raw_cqes
                    .push((target.0, -(ERROR_OPERATION_ABORTED as i32)));
            }
            return 0;
        }
        let Some(ov) = op.ov.as_deref() else {
            return -(ERROR_NOT_FOUND as i32);
        };
        let ok = unsafe { CancelIoEx(ov.sock as HANDLE, ptr::from_ref(&ov.ov)) };
        if ok != 0 {
            0
        } else {
            -os_code(&io::Error::last_os_error())
        }
    }

    fn fire_timers(&mut self) {
        let now = Instant::now();
        while let Some(Reverse((deadline, op))) = self.timers.peek().copied() {
            if deadline > now {
                break;
            }
            self.timers.pop();
            if let Some(InFlightOp {
                state: OpState::Timeout { cancelled, .. },
                ..
            }) = self.ops.get_mut(&OpId(op))
            {
                if !*cancelled {
                    *cancelled = true;
                    self.raw_cqes.push((op, 0));
                }
            }
        }
    }

    fn next_timeout_ms(&self) -> u32 {
        let Some(Reverse((deadline, _))) = self.timers.peek() else {
            return INFINITE;
        };
        let ms = deadline
            .saturating_duration_since(Instant::now())
            .as_nanos()
            .div_ceil(1_000_000);
        u32::try_from(ms).unwrap_or(INFINITE - 1).min(INFINITE - 1)
    }

    fn wait_port(&mut self, timeout_ms: u32) -> Result<usize, IoError> {
        let mut entries: [OVERLAPPED_ENTRY; PORT_BATCH] = unsafe { mem::zeroed() };
        let mut removed: u32 = 0;
        let ok = unsafe {
            GetQueuedCompletionStatusEx(
                self.port.0,
                entries.as_mut_ptr(),
                PORT_BATCH as u32,
                &mut removed,
                timeout_ms,
                0,
            )
        };
        if ok == 0 {
            let err = io::Error::last_os_error();
            if err.raw_os_error() == Some(WAIT_TIMEOUT as i32) {
                return Ok(0);
            }
            return Err(IoError::Os(err));
        }
        let n = removed as usize;
        for entry in &entries[..n] {
            if entry.lpOverlapped.is_null() {
                self.woken = true;
                continue;
            }
            let ov = entry.lpOverlapped.cast::<Overlapped>();
            let (op_id, sock) = unsafe { ((*ov).op_id, (*ov).sock) };
            let status = entry.Internal as i32;
            let res = if status == 0 {
                entry.dwNumberOfBytesTransferred as i32
            } else {
                -(unsafe { RtlNtStatusToDosError(status) } as i32)
            };
            if res >= 0
                && matches!(
                    self.ops.get(&OpId(op_id)),
                    Some(InFlightOp {
                        state: OpState::Connect { .. },
                        ..
                    })
                )
            {
                unsafe {
                    setsockopt(
                        sock as SOCKET,
                        SOL_SOCKET as i32,
                        SO_UPDATE_CONNECT_CONTEXT as i32,
                        ptr::null(),
                        0,
                    )
                };
            }
            self.raw_cqes.push((op_id, res));
        }
        Ok(n)
    }

    pub fn flush(&mut self) -> Result<usize, IoError> {
        Ok(0)
    }

    pub fn submit_and_wait(&mut self, want: usize) -> Result<usize, IoError> {
        loop {
            self.fire_timers();
            if self.raw_cqes.len() >= want || std::mem::take(&mut self.woken) {
                break;
            }
            let timeout = self.next_timeout_ms();
            self.wait_port(timeout)?;
        }
        Ok(self.raw_cqes.len())
    }

    pub fn poll_completions(&mut self, out: &mut Vec<Completion>) -> usize {
        self.fire_timers();
        loop {
            match self.wait_port(0) {
                Ok(PORT_BATCH) => {}
                Ok(_) => break,
                Err(err) => {
                    warn!(?err, "completion port poll failed");
                    break;
                }
            }
        }
        self.dispatch_raw_cqes(out)
    }

    pub(super) fn cancel_and_drain(&mut self, limit: Duration) -> bool {
        self.timers.clear();
        self.ops
            .retain(|_, op| !matches!(op.state, OpState::Timeout { .. }));

        let ids: Vec<OpId> = self.ops.keys().copied().collect();
        for id in ids {
            let _ = self.cancel_target(id);
        }

        let deadline = Instant::now() + limit;
        loop {
            for (op_id, _) in mem::take(&mut self.raw_cqes) {
                self.ops.remove(&OpId(op_id));
            }
            if self.ops.is_empty() {
                return true;
            }
            let now = Instant::now();
            if now >= deadline {
                return false;
            }
            let remaining = u32::try_from((deadline - now).as_millis().saturating_add(1))
                .unwrap_or(INFINITE - 1)
                .min(INFINITE - 1);
            if self.wait_port(remaining).is_err() {
                return false;
            }
        }
    }
}

impl Drop for UringReactor {
    fn drop(&mut self) {
        if !self.cancel_and_drain(DROP_DRAIN_TIMEOUT) {
            let stranded = mem::take(&mut self.ops);
            warn!(
                ops = stranded.len(),
                "IOCP operations still in flight at reactor drop; leaking their buffers"
            );
            mem::forget(stranded);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drop_with_inflight_ops_handles_gracefully() {
        let config = ReactorConfig::default();
        let mut reactor = match UringReactor::new(config) {
            Ok(r) => r,
            Err(_) => return,
        };

        let _result = reactor.submit_timeout_inner(Duration::from_secs(10), None);

        drop(reactor);
    }

    #[test]
    fn reactor_cancel_and_drain_timeout() {
        let config = ReactorConfig::default();
        let mut reactor = match UringReactor::new(config) {
            Ok(r) => r,
            Err(_) => return,
        };

        let _result = reactor.submit_timeout_inner(Duration::from_millis(100), None);

        let success = reactor.cancel_and_drain(Duration::from_secs(1));

        let _ = success;
        drop(reactor);
    }
}

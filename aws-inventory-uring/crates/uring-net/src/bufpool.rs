use std::alloc::{Layout, alloc_zeroed, dealloc};
use std::cell::{Cell, RefCell};
use std::fmt;
use std::io::{self, Read, Write};
use std::ops::Deref;
use std::ptr::NonNull;
use std::rc::Rc;

use thiserror::Error;
use tracing::warn;

pub const DEFAULT_NUM_BUFFERS: usize = 256;

pub const DEFAULT_BUF_SIZE: usize = 16 * 1024;

const PAGE_ALIGN: usize = 4096;

const CACHELINE_ALIGN: usize = 64;

#[derive(Debug, Error)]
pub enum BufPoolError {
    #[error("invalid buffer pool configuration: {0}")]
    InvalidConfig(String),

    #[error("failed to allocate buffer slab ({total_bytes} bytes, align {align})")]
    AllocationFailed { total_bytes: usize, align: usize },

    #[error("buffer pool exhausted")]
    Exhausted,

    #[error("buffer capacity overflow: requested {requested} bytes, available {available} bytes")]
    Overflow { requested: usize, available: usize },

    #[error("failed to register fixed buffers with io_uring: {0}")]
    RegisterFailed(#[source] io::Error),

    #[error("failed to unregister fixed buffers from io_uring: {0}")]
    UnregisterFailed(#[source] io::Error),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BufPoolConfig {
    pub num_buffers: usize,
    pub buf_size: usize,
    pub page_align: bool,
}

impl Default for BufPoolConfig {
    fn default() -> Self {
        Self {
            num_buffers: DEFAULT_NUM_BUFFERS,
            buf_size: DEFAULT_BUF_SIZE,
            page_align: true,
        }
    }
}

impl BufPoolConfig {
    #[must_use]
    pub const fn new(num_buffers: usize, buf_size: usize) -> Self {
        Self {
            num_buffers,
            buf_size,
            page_align: true,
        }
    }

    #[must_use]
    pub const fn with_page_align(mut self, page_align: bool) -> Self {
        self.page_align = page_align;
        self
    }
}

pub const MAX_PROVIDED_RING_ENTRIES: usize = 32_768;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProvidedBufRingConfig {
    pub ring_entries: usize,
    pub buf_size: usize,
}

impl Default for ProvidedBufRingConfig {
    fn default() -> Self {
        Self {
            ring_entries: DEFAULT_NUM_BUFFERS,
            buf_size: DEFAULT_BUF_SIZE,
        }
    }
}

impl ProvidedBufRingConfig {
    #[must_use]
    pub const fn new(ring_entries: usize, buf_size: usize) -> Self {
        Self {
            ring_entries,
            buf_size,
        }
    }

    #[inline]
    #[must_use]
    pub const fn total_bytes(&self) -> Option<usize> {
        self.ring_entries.checked_mul(self.buf_size)
    }

    pub fn validate(&self) -> Result<(), BufPoolError> {
        if self.ring_entries == 0 || !self.ring_entries.is_power_of_two() {
            return Err(BufPoolError::InvalidConfig(format!(
                "ring_entries ({}) must be a non-zero power of two",
                self.ring_entries
            )));
        }
        if self.ring_entries > MAX_PROVIDED_RING_ENTRIES {
            return Err(BufPoolError::InvalidConfig(format!(
                "ring_entries ({}) exceeds io_uring limit ({})",
                self.ring_entries, MAX_PROVIDED_RING_ENTRIES
            )));
        }
        if self.buf_size == 0 {
            return Err(BufPoolError::InvalidConfig(
                "buf_size must be at least 1".to_owned(),
            ));
        }
        if self.total_bytes().is_none() {
            return Err(BufPoolError::InvalidConfig(
                "ring_entries * buf_size overflowed usize".to_owned(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BufPoolStats {
    pub total_buffers: usize,
    pub buf_size: usize,
    pub available: usize,
    pub in_use: usize,
    pub high_water_mark: usize,
    pub registered: bool,
}

struct BufPoolInner {
    slab_ptr: NonNull<u8>,
    layout: Layout,
    num_buffers: usize,
    buf_size: usize,
    free_list: RefCell<Vec<u16>>,
    high_water_mark: Cell<usize>,
    registered: Cell<bool>,
}

impl fmt::Debug for BufPoolInner {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let available = self.free_list.borrow().len();
        f.debug_struct("BufPoolInner")
            .field("num_buffers", &self.num_buffers)
            .field("buf_size", &self.buf_size)
            .field("available", &available)
            .field("high_water_mark", &self.high_water_mark.get())
            .field("registered", &self.registered.get())
            .finish()
    }
}

impl BufPoolInner {
    #[inline]
    unsafe fn slot_ptr(&self, idx: u16) -> *mut u8 {
        let offset = usize::from(idx) * self.buf_size;
        unsafe { self.slab_ptr.as_ptr().add(offset) }
    }

    fn release(&self, idx: u16) {
        self.free_list.borrow_mut().push(idx);
    }
}

#[cfg(test)]
thread_local! {
    /// Slabs this thread returned to the allocator.
    static SLAB_FREES: Cell<usize> = const { Cell::new(0) };
}

/// Number of slabs this thread has returned to the allocator (tests only).
#[cfg(test)]
pub(crate) fn slab_frees_for_test() -> usize {
    SLAB_FREES.with(Cell::get)
}

impl Drop for BufPoolInner {
    fn drop(&mut self) {
        if self.registered.get() {
            // The slab is still registered as fixed buffers with an io_uring
            // instance (unregistration was never done or failed, e.g. -EBUSY).
            // The kernel keeps those pages pinned and fixed-buffer operations
            // may still target them, so handing the memory back to the
            // allocator would let the kernel write into whatever reuses it.
            // Leak it instead: bounded, and only on this error path.
            warn!(
                bytes = self.layout.size(),
                "buffer pool dropped while still registered with io_uring; leaking slab"
            );
            return;
        }
        #[cfg(test)]
        SLAB_FREES.with(|n| n.set(n.get() + 1));
        // SAFETY: `slab_ptr` came from `alloc_zeroed(self.layout)` in
        // `BufPool::new`, is freed only here, and no `OwnedBuf` (each holds an
        // `Rc` to this inner) or kernel registration refers to it any more.
        unsafe {
            dealloc(self.slab_ptr.as_ptr(), self.layout);
        }
    }
}

#[derive(Clone, Debug)]
pub struct BufPool {
    inner: Rc<BufPoolInner>,
}

impl BufPool {
    pub fn new(config: BufPoolConfig) -> Result<Self, BufPoolError> {
        if config.num_buffers == 0 {
            return Err(BufPoolError::InvalidConfig(
                "num_buffers must be at least 1".to_owned(),
            ));
        }
        if config.num_buffers > usize::from(u16::MAX) {
            return Err(BufPoolError::InvalidConfig(format!(
                "num_buffers ({}) exceeds u16::MAX ({})",
                config.num_buffers,
                u16::MAX
            )));
        }
        if config.buf_size == 0 {
            return Err(BufPoolError::InvalidConfig(
                "buf_size must be at least 1".to_owned(),
            ));
        }

        let total_bytes = config
            .num_buffers
            .checked_mul(config.buf_size)
            .ok_or_else(|| {
                BufPoolError::InvalidConfig("num_buffers * buf_size overflowed usize".to_owned())
            })?;

        if total_bytes > isize::MAX as usize {
            return Err(BufPoolError::InvalidConfig(
                "total slab size exceeds isize::MAX".to_owned(),
            ));
        }

        let align = if config.page_align {
            PAGE_ALIGN
        } else {
            CACHELINE_ALIGN
        };

        let layout = Layout::from_size_align(total_bytes, align)
            .map_err(|e| BufPoolError::InvalidConfig(format!("invalid slab layout: {e}")))?;

        let raw = unsafe { alloc_zeroed(layout) };
        let slab_ptr =
            NonNull::new(raw).ok_or(BufPoolError::AllocationFailed { total_bytes, align })?;

        let mut free_list = Vec::with_capacity(config.num_buffers);
        for idx in (0..config.num_buffers).rev() {
            free_list.push(idx as u16);
        }

        Ok(Self {
            inner: Rc::new(BufPoolInner {
                slab_ptr,
                layout,
                num_buffers: config.num_buffers,
                buf_size: config.buf_size,
                free_list: RefCell::new(free_list),
                high_water_mark: Cell::new(0),
                registered: Cell::new(false),
            }),
        })
    }

    pub fn with_defaults() -> Result<Self, BufPoolError> {
        Self::new(BufPoolConfig::default())
    }

    pub fn acquire(&self) -> Result<OwnedBuf, BufPoolError> {
        self.try_acquire().ok_or(BufPoolError::Exhausted)
    }

    pub fn try_acquire(&self) -> Option<OwnedBuf> {
        let idx = self.inner.free_list.borrow_mut().pop()?;
        let in_use = self
            .inner
            .num_buffers
            .saturating_sub(self.inner.free_list.borrow().len());
        if in_use > self.inner.high_water_mark.get() {
            self.inner.high_water_mark.set(in_use);
        }
        Some(OwnedBuf {
            pool: Rc::clone(&self.inner),
            buf_index: idx,
            pos: 0,
            len: 0,
        })
    }

    #[inline]
    #[must_use]
    pub fn buf_size(&self) -> usize {
        self.inner.buf_size
    }

    #[inline]
    #[must_use]
    pub fn capacity(&self) -> usize {
        self.inner.num_buffers
    }

    #[inline]
    #[must_use]
    pub fn memory_bytes(&self) -> usize {
        self.inner.layout.size()
    }

    #[inline]
    #[must_use]
    pub fn available(&self) -> usize {
        self.inner.free_list.borrow().len()
    }

    #[inline]
    #[must_use]
    pub fn in_use(&self) -> usize {
        self.inner.num_buffers.saturating_sub(self.available())
    }

    #[inline]
    #[must_use]
    pub fn is_registered(&self) -> bool {
        self.inner.registered.get()
    }

    #[must_use]
    pub fn stats(&self) -> BufPoolStats {
        let available = self.available();
        BufPoolStats {
            total_buffers: self.inner.num_buffers,
            buf_size: self.inner.buf_size,
            available,
            in_use: self.inner.num_buffers.saturating_sub(available),
            high_water_mark: self.inner.high_water_mark.get(),
            registered: self.inner.registered.get(),
        }
    }

    #[cfg(not(windows))]
    #[must_use]
    pub fn iovecs(&self) -> Vec<libc::iovec> {
        let mut vecs = Vec::with_capacity(self.inner.num_buffers);
        for idx in 0..self.inner.num_buffers {
            let ptr = unsafe { self.inner.slot_ptr(idx as u16) };
            vecs.push(libc::iovec {
                iov_base: ptr.cast::<libc::c_void>(),
                iov_len: self.inner.buf_size,
            });
        }
        vecs
    }

    /// Registers the slab as fixed buffers with `submitter`'s ring.
    ///
    /// Call [`Self::unregister_from_ring`] on the same ring before the last
    /// handle to the pool goes away: a pool dropped while still registered
    /// leaks its slab rather than freeing memory the kernel has pinned.
    #[cfg(target_os = "linux")]
    pub fn register_with_ring(
        &self,
        submitter: &io_uring::Submitter<'_>,
    ) -> Result<(), BufPoolError> {
        if self.inner.registered.get() {
            return Ok(());
        }
        let iovecs = self.iovecs();
        unsafe {
            submitter
                .register_buffers(&iovecs)
                .map_err(BufPoolError::RegisterFailed)?;
        }
        self.inner.registered.set(true);
        Ok(())
    }

    #[cfg(target_os = "linux")]
    pub fn unregister_from_ring(
        &self,
        submitter: &io_uring::Submitter<'_>,
    ) -> Result<(), BufPoolError> {
        if !self.inner.registered.get() {
            return Ok(());
        }
        submitter
            .unregister_buffers()
            .map_err(BufPoolError::UnregisterFailed)?;
        self.inner.registered.set(false);
        Ok(())
    }
}

pub struct OwnedBuf {
    pool: Rc<BufPoolInner>,
    buf_index: u16,
    pos: usize,
    len: usize,
}

impl OwnedBuf {
    #[inline]
    #[must_use]
    pub const fn buf_index(&self) -> u16 {
        self.buf_index
    }

    #[inline]
    #[must_use]
    pub fn is_registered(&self) -> bool {
        self.pool.registered.get()
    }

    #[inline]
    #[must_use]
    pub fn capacity(&self) -> usize {
        self.pool.buf_size
    }

    #[inline]
    #[must_use]
    pub const fn len(&self) -> usize {
        self.len.saturating_sub(self.pos)
    }

    #[inline]
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.len == self.pos
    }

    #[inline]
    #[must_use]
    pub fn remaining_capacity(&self) -> usize {
        self.pool.buf_size.saturating_sub(self.len)
    }

    #[inline]
    #[must_use]
    pub const fn read_pos(&self) -> usize {
        self.pos
    }

    #[inline]
    #[must_use]
    pub const fn write_pos(&self) -> usize {
        self.len
    }

    #[inline]
    #[must_use]
    pub fn readable(&self) -> &[u8] {
        unsafe {
            let base = self.pool.slot_ptr(self.buf_index);
            std::slice::from_raw_parts(base.add(self.pos), self.len - self.pos)
        }
    }

    #[inline]
    #[must_use]
    pub fn readable_mut(&mut self) -> &mut [u8] {
        unsafe {
            let base = self.pool.slot_ptr(self.buf_index);
            std::slice::from_raw_parts_mut(base.add(self.pos), self.len - self.pos)
        }
    }

    #[inline]
    #[must_use]
    pub fn as_slice(&self) -> &[u8] {
        self.readable()
    }

    #[inline]
    #[must_use]
    pub fn as_mut_slice(&mut self) -> &mut [u8] {
        self.readable_mut()
    }

    #[inline]
    #[must_use]
    pub fn writable_mut(&mut self) -> &mut [u8] {
        unsafe {
            let base = self.pool.slot_ptr(self.buf_index);
            std::slice::from_raw_parts_mut(base.add(self.len), self.pool.buf_size - self.len)
        }
    }

    #[inline]
    #[must_use]
    pub fn as_full_mut(&mut self) -> &mut [u8] {
        unsafe {
            let base = self.pool.slot_ptr(self.buf_index);
            std::slice::from_raw_parts_mut(base, self.pool.buf_size)
        }
    }

    #[inline]
    #[must_use]
    pub fn as_readable_ptr(&self) -> *const u8 {
        unsafe { self.pool.slot_ptr(self.buf_index).add(self.pos) }
    }

    #[inline]
    #[must_use]
    pub fn as_writable_ptr(&mut self) -> *mut u8 {
        unsafe { self.pool.slot_ptr(self.buf_index).add(self.len) }
    }

    #[inline]
    pub fn clear(&mut self) {
        self.pos = 0;
        self.len = 0;
    }

    pub fn compact(&mut self) {
        if self.pos == 0 {
            return;
        }
        let unread = self.len.saturating_sub(self.pos);
        if unread == 0 {
            self.pos = 0;
            self.len = 0;
            return;
        }
        unsafe {
            let base = self.pool.slot_ptr(self.buf_index);
            std::ptr::copy(base.add(self.pos), base, unread);
        }
        self.pos = 0;
        self.len = unread;
    }

    #[inline]
    pub fn advance(&mut self, n: usize) {
        let step = n.min(self.len());
        self.pos = self.pos.saturating_add(step);
        if self.pos == self.len {
            self.pos = 0;
            self.len = 0;
        }
    }

    pub fn commit(&mut self, n: usize) -> Result<(), BufPoolError> {
        let avail = self.remaining_capacity();
        if n > avail {
            return Err(BufPoolError::Overflow {
                requested: n,
                available: avail,
            });
        }
        self.len = self.len.saturating_add(n);
        Ok(())
    }

    /// Reset the read cursor and set the readable length to `new_len`.
    ///
    /// Slots are recycled without being cleared, so growing past the current
    /// length zero-fills the newly exposed bytes rather than revealing data left
    /// by a previous owner of the slot (e.g. another connection's response).
    /// To expose bytes the kernel has just written, use [`Self::commit`].
    pub fn set_len(&mut self, new_len: usize) -> Result<(), BufPoolError> {
        if new_len > self.pool.buf_size {
            return Err(BufPoolError::Overflow {
                requested: new_len,
                available: self.pool.buf_size,
            });
        }
        if new_len > self.len {
            let old_len = self.len;
            // SAFETY: this handle owns slot `buf_index`, and
            // `old_len < new_len <= buf_size`, so the range is in bounds.
            unsafe {
                let base = self.pool.slot_ptr(self.buf_index);
                std::ptr::write_bytes(base.add(old_len), 0, new_len - old_len);
            }
        }
        self.pos = 0;
        self.len = new_len;
        Ok(())
    }

    pub fn extend_from_slice(&mut self, src: &[u8]) -> Result<usize, BufPoolError> {
        let avail = self.remaining_capacity();
        if src.len() > avail {
            return Err(BufPoolError::Overflow {
                requested: src.len(),
                available: avail,
            });
        }
        if let Some(dst) = self.writable_mut().get_mut(..src.len()) {
            dst.copy_from_slice(src);
        }
        self.len = self.len.saturating_add(src.len());
        Ok(src.len())
    }
}

impl Deref for OwnedBuf {
    type Target = [u8];

    #[inline]
    fn deref(&self) -> &Self::Target {
        self.readable()
    }
}

impl AsRef<[u8]> for OwnedBuf {
    #[inline]
    fn as_ref(&self) -> &[u8] {
        self.readable()
    }
}

impl Read for OwnedBuf {
    fn read(&mut self, dst: &mut [u8]) -> io::Result<usize> {
        let src = self.readable();
        let n = src.len().min(dst.len());
        if let (Some(dst_slice), Some(src_slice)) = (dst.get_mut(..n), src.get(..n)) {
            dst_slice.copy_from_slice(src_slice);
        }
        self.advance(n);
        Ok(n)
    }
}

impl Write for OwnedBuf {
    fn write(&mut self, src: &[u8]) -> io::Result<usize> {
        let dst = self.writable_mut();
        if dst.is_empty() && !src.is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::WriteZero,
                "OwnedBuf has no remaining writable capacity",
            ));
        }
        let n = src.len().min(dst.len());
        if let (Some(dst_slice), Some(src_slice)) = (dst.get_mut(..n), src.get(..n)) {
            dst_slice.copy_from_slice(src_slice);
        }
        self.len = self.len.saturating_add(n);
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Drop for OwnedBuf {
    fn drop(&mut self) {
        self.pool.release(self.buf_index);
    }
}

impl fmt::Debug for OwnedBuf {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OwnedBuf")
            .field("buf_index", &self.buf_index)
            .field("pos", &self.pos)
            .field("len", &self.len)
            .field("capacity", &self.pool.buf_size)
            .field("registered", &self.pool.registered.get())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slab_frees() -> usize {
        slab_frees_for_test()
    }

    #[cfg(target_os = "linux")]
    fn try_ring() -> Option<io_uring::IoUring> {
        match io_uring::IoUring::new(8) {
            Ok(ring) => Some(ring),
            Err(e)
                if matches!(
                    e.raw_os_error(),
                    Some(libc::ENOSYS) | Some(libc::EPERM) | Some(libc::EACCES)
                ) =>
            {
                None
            }
            Err(e) => panic!("io_uring setup failed: {e}"),
        }
    }

    #[test]
    fn unregistered_pool_frees_slab_on_drop() {
        let before = slab_frees();
        let pool = BufPool::new(BufPoolConfig::new(4, 1024)).expect("pool");
        let buf = pool.acquire().expect("buf");
        drop(pool);
        assert_eq!(
            slab_frees(),
            before,
            "an outstanding OwnedBuf keeps the slab"
        );
        drop(buf);
        assert_eq!(slab_frees(), before + 1);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn registered_pool_drop_does_not_free_kernel_registered_slab() {
        let Some(ring) = try_ring() else {
            return;
        };
        let before = slab_frees();
        let pool = BufPool::new(BufPoolConfig::new(4, 1024)).expect("pool");
        pool.register_with_ring(&ring.submitter())
            .expect("register buffers");
        assert!(pool.is_registered());
        // The ring still holds the registration (and the kernel the page pins),
        // so the slab must not go back to the allocator.
        drop(pool);
        assert_eq!(slab_frees(), before, "registered slab was deallocated");
        drop(ring);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn pool_unregistered_before_drop_frees_slab() {
        let Some(ring) = try_ring() else {
            return;
        };
        let before = slab_frees();
        let pool = BufPool::new(BufPoolConfig::new(4, 1024)).expect("pool");
        pool.register_with_ring(&ring.submitter())
            .expect("register buffers");
        pool.unregister_from_ring(&ring.submitter())
            .expect("unregister buffers");
        drop(pool);
        assert_eq!(slab_frees(), before + 1);
    }

    #[test]
    fn acquire_release_and_exhaustion() {
        let pool = BufPool::new(BufPoolConfig::new(4, 1024)).expect("pool creation");
        assert_eq!(pool.capacity(), 4);
        assert_eq!(pool.buf_size(), 1024);
        assert_eq!(pool.available(), 4);

        let b0 = pool.acquire().expect("b0");
        let b1 = pool.acquire().expect("b1");
        let b2 = pool.acquire().expect("b2");
        let b3 = pool.acquire().expect("b3");
        assert_eq!(pool.available(), 0);
        assert_eq!(pool.in_use(), 4);
        assert!(matches!(pool.acquire(), Err(BufPoolError::Exhausted)));

        let mut indices = vec![
            b0.buf_index(),
            b1.buf_index(),
            b2.buf_index(),
            b3.buf_index(),
        ];
        indices.sort_unstable();
        assert_eq!(indices, vec![0, 1, 2, 3]);

        drop(b2);
        assert_eq!(pool.available(), 1);
        let b4 = pool.acquire().expect("re-acquire after drop");
        assert_eq!(b4.buf_index(), 2);

        let stats = pool.stats();
        assert_eq!(stats.high_water_mark, 4);
        assert_eq!(stats.in_use, 4);
    }

    #[test]
    fn read_write_compact_and_isolation() {
        let pool = BufPool::new(BufPoolConfig::new(2, 16)).expect("pool");
        let mut a = pool.acquire().expect("a");
        let mut b = pool.acquire().expect("b");

        a.write_all(b"hello world!").expect("write a");
        b.extend_from_slice(b"12345678").expect("write b");

        assert_eq!(a.as_slice(), b"hello world!");
        assert_eq!(b.as_slice(), b"12345678");

        let mut tmp = [0u8; 6];
        let n = a.read(&mut tmp).expect("read a");
        assert_eq!(n, 6);
        assert_eq!(&tmp, b"hello ");
        assert_eq!(a.as_slice(), b"world!");
        assert_eq!(a.remaining_capacity(), 4);

        a.compact();
        assert_eq!(a.read_pos(), 0);
        assert_eq!(a.as_slice(), b"world!");
        assert_eq!(a.remaining_capacity(), 10);

        a.advance(6);
        assert!(a.is_empty());
        assert_eq!(a.read_pos(), 0);
        assert_eq!(a.remaining_capacity(), 16);
    }

    #[cfg(not(windows))]
    #[test]
    fn iovecs_are_page_aligned_and_disjoint() {
        let pool = BufPool::new(BufPoolConfig::new(4, 4096).with_page_align(true)).expect("pool");
        let iovecs = pool.iovecs();
        assert_eq!(iovecs.len(), 4);
        let base0 = iovecs[0].iov_base as usize;
        assert_eq!(base0 % 4096, 0, "first buffer should be 4K page-aligned");
        for (i, iov) in iovecs.iter().enumerate() {
            assert_eq!(iov.iov_len, 4096);
            assert_eq!(iov.iov_base as usize, base0 + i * 4096);
        }
    }

    #[test]
    fn invalid_configs_rejected() {
        assert!(matches!(
            BufPool::new(BufPoolConfig::new(0, 1024)),
            Err(BufPoolError::InvalidConfig(_))
        ));
        assert!(matches!(
            BufPool::new(BufPoolConfig::new(4, 0)),
            Err(BufPoolError::InvalidConfig(_))
        ));
        assert!(matches!(
            BufPool::new(BufPoolConfig::new(usize::from(u16::MAX) + 1, 64)),
            Err(BufPoolError::InvalidConfig(_))
        ));
    }

    #[test]
    fn memory_bytes_reports_exact_slab_budget() {
        let small = BufPool::new(BufPoolConfig::new(4, 1024)).expect("small pool");
        assert_eq!(small.memory_bytes(), 4096);

        let default_pool = BufPool::with_defaults().expect("default pool");
        assert_eq!(default_pool.memory_bytes(), 256 * 16 * 1024);
        assert_eq!(default_pool.memory_bytes(), 4 * 1024 * 1024);
    }

    #[test]
    fn provided_buf_ring_config_defaults_and_checked_arithmetic() {
        let cfg = ProvidedBufRingConfig::default();
        assert_eq!(cfg.ring_entries, 256);
        assert_eq!(cfg.buf_size, 16 * 1024);
        assert_eq!(cfg.total_bytes(), Some(4 * 1024 * 1024));
        assert!(cfg.validate().is_ok());

        let overflow = ProvidedBufRingConfig::new(usize::MAX, 2);
        assert_eq!(overflow.total_bytes(), None);
        assert!(matches!(
            overflow.validate(),
            Err(BufPoolError::InvalidConfig(_))
        ));

        assert!(matches!(
            ProvidedBufRingConfig::new(0, 4096).validate(),
            Err(BufPoolError::InvalidConfig(_))
        ));
        assert!(matches!(
            ProvidedBufRingConfig::new(300, 4096).validate(),
            Err(BufPoolError::InvalidConfig(_))
        ));
        assert!(matches!(
            ProvidedBufRingConfig::new(65_536, 4096).validate(),
            Err(BufPoolError::InvalidConfig(_))
        ));
        assert!(matches!(
            ProvidedBufRingConfig::new(256, 0).validate(),
            Err(BufPoolError::InvalidConfig(_))
        ));
    }

    #[test]
    fn set_len_never_exposes_a_previous_owners_bytes() {
        let pool = BufPool::new(BufPoolConfig::new(1, 32)).expect("pool");
        {
            let mut first = pool.acquire().expect("first");
            first
                .extend_from_slice(b"secret-session-token-0123456789")
                .expect("fill");
        }
        let mut second = pool.acquire().expect("second");
        second.extend_from_slice(b"abc").expect("write");
        second.set_len(16).expect("grow");
        assert_eq!(&second.as_slice()[..3], b"abc");
        assert!(second.as_slice()[3..].iter().all(|&b| b == 0));

        second.set_len(2).expect("shrink");
        assert_eq!(second.as_slice(), b"ab");
        second.set_len(4).expect("regrow");
        assert_eq!(second.as_slice(), b"ab\0\0");
        assert!(second.set_len(33).is_err());
    }
}

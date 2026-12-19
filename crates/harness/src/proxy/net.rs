//! The proxy's socket seam. Production binds and dials kernel sockets through
//! Tokio; deterministic simulations substitute turmoil sockets so the same
//! session, owner and forwarding code runs over a seeded virtual network.
use std::{future::Future, io, net::SocketAddr};
use tokio::io::{AsyncRead, AsyncWrite};

/// A connected byte stream the proxy can serve or forward over.
pub(crate) trait Stream: AsyncRead + AsyncWrite + Unpin + Send + 'static {
    /// Make the eventual close abortive (RST) instead of graceful (FIN).
    fn abort_on_close(&self) -> io::Result<()>;

    /// Send small writes immediately instead of coalescing them.
    fn disable_coalescing(&self) -> io::Result<()>;
}

/// How the proxy binds its front listener and dials its upstream.
pub(crate) trait Network: Send + Sync + 'static {
    type Stream: Stream;
    type Listener: Send + Sync + 'static;

    fn bind(address: SocketAddr) -> impl Future<Output = io::Result<Self::Listener>> + Send;

    fn accept(listener: &Self::Listener) -> impl Future<Output = io::Result<Self::Stream>> + Send;

    fn local_addr(listener: &Self::Listener) -> io::Result<SocketAddr>;

    fn connect(host: &str, port: u16) -> impl Future<Output = io::Result<Self::Stream>> + Send;
}

/// Kernel sockets through Tokio: the only network production uses.
pub(crate) struct Kernel;

impl Network for Kernel {
    type Stream = tokio::net::TcpStream;
    type Listener = tokio::net::TcpListener;

    async fn bind(address: SocketAddr) -> io::Result<Self::Listener> {
        tokio::net::TcpListener::bind(address).await
    }

    async fn accept(listener: &Self::Listener) -> io::Result<Self::Stream> {
        listener.accept().await.map(|(socket, _peer)| socket)
    }

    fn local_addr(listener: &Self::Listener) -> io::Result<SocketAddr> {
        listener.local_addr()
    }

    async fn connect(host: &str, port: u16) -> io::Result<Self::Stream> {
        tokio::net::TcpStream::connect((host, port)).await
    }
}

impl Stream for tokio::net::TcpStream {
    fn abort_on_close(&self) -> io::Result<()> {
        self.set_zero_linger()
    }

    fn disable_coalescing(&self) -> io::Result<()> {
        self.set_nodelay(true)
    }
}

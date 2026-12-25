use std::{
    io,
    net::SocketAddr,
    path::Path,
    pin::Pin,
    task::{Context, Poll},
};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, ReadBuf},
    net::{TcpListener, TcpStream},
};

#[cfg(windows)]
use tokio::net::windows::named_pipe::{NamedPipeClient, NamedPipeServer};

use crate::{AuthToken, Error, Result};

#[derive(Clone, Debug)]
pub struct Endpoint(Inner);

#[derive(Clone, Debug)]
enum Inner {
    #[cfg(unix)]
    Unix(std::path::PathBuf),
    #[cfg(windows)]
    Pipe(std::ffi::OsString),
    Loopback {
        address: SocketAddr,
        token: AuthToken,
    },
}

impl Endpoint {
    #[cfg(unix)]
    pub fn unix(path: &Path) -> Result<Self> {
        if path.as_os_str().is_empty() || path.as_os_str().len() > 100 {
            return Err(Error::Invalid("Unix socket path"));
        }
        Ok(Self(Inner::Unix(path.to_owned())))
    }
    /// Local control endpoint: a Unix socket on Unix, a current-user named pipe on Windows.
    pub fn local(path: &Path) -> Result<Self> {
        #[cfg(unix)]
        return Self::unix(path);
        #[cfg(windows)]
        return Self::pipe(path.as_os_str());
    }
    #[cfg(windows)]
    pub fn pipe(name: &std::ffi::OsStr) -> Result<Self> {
        crate::pipe::validate(name)?;
        Ok(Self(Inner::Pipe(name.to_owned())))
    }
    /// Only numeric loopback addresses. No DNS, wildcard or external interface.
    pub fn loopback(address: SocketAddr, token: AuthToken) -> Result<Self> {
        if !address.ip().is_loopback() {
            return Err(Error::Invalid("control TCP address must be loopback"));
        }
        Ok(Self(Inner::Loopback { address, token }))
    }
    pub(crate) fn token(&self) -> Option<AuthToken> {
        match &self.0 {
            #[cfg(unix)]
            Inner::Unix(_) => None,
            #[cfg(windows)]
            Inner::Pipe(_) => None,
            Inner::Loopback { token, .. } => Some(token.clone()),
        }
    }
    pub(crate) async fn connect(&self) -> Result<Stream> {
        match &self.0 {
            #[cfg(unix)]
            Inner::Unix(path) => {
                let mut stream = tokio::net::UnixStream::connect(path).await?;
                stream.write_all(&[crate::PROTOCOL_VERSION_BYTE]).await?;
                let mut version = [0_u8; 1];
                stream.read_exact(&mut version).await?;
                if version[0] != crate::PROTOCOL_VERSION_BYTE {
                    return Err(Error::Unauthorized);
                }
                Ok(Stream::Unix(stream))
            }
            #[cfg(windows)]
            Inner::Pipe(name) => {
                let mut stream = crate::pipe::connect(name).await?;
                handshake(&mut stream).await?;
                Ok(Stream::PipeClient(stream))
            }
            Inner::Loopback { address, token } => {
                let mut stream = TcpStream::connect(address).await?;
                stream.set_nodelay(true)?;
                token.offer(&mut stream).await?;
                Ok(Stream::Tcp(stream))
            }
        }
    }
    pub(crate) async fn bind(&self) -> Result<Listener> {
        match &self.0 {
            #[cfg(unix)]
            Inner::Unix(path) => {
                let (listener, guard, uid) = crate::socket::bind(path).await?;
                Ok(Listener::Unix {
                    listener,
                    _guard: guard,
                    uid,
                })
            }
            #[cfg(windows)]
            Inner::Pipe(name) => Ok(Listener::Pipe(crate::pipe::Listener::bind(name)?)),
            Inner::Loopback { address, .. } => Ok(Listener::Tcp(TcpListener::bind(address).await?)),
        }
    }
}

#[cfg(windows)]
async fn handshake(stream: &mut (impl AsyncRead + AsyncWrite + Unpin)) -> Result<()> {
    stream.write_all(&[crate::PROTOCOL_VERSION_BYTE]).await?;
    let mut version = [0_u8; 1];
    stream.read_exact(&mut version).await?;
    if version[0] != crate::PROTOCOL_VERSION_BYTE {
        return Err(Error::Unauthorized);
    }
    Ok(())
}

pub(crate) enum Listener {
    #[cfg(unix)]
    Unix {
        listener: tokio::net::UnixListener,
        _guard: crate::socket::SocketGuard,
        uid: u32,
    },
    #[cfg(windows)]
    Pipe(crate::pipe::Listener),
    Tcp(TcpListener),
}

impl Listener {
    pub(crate) fn local_address(&self) -> Result<Option<SocketAddr>> {
        match self {
            #[cfg(unix)]
            Self::Unix { .. } => Ok(None),
            #[cfg(windows)]
            Self::Pipe(_) => Ok(None),
            Self::Tcp(listener) => Ok(Some(listener.local_addr()?)),
        }
    }
    pub(crate) async fn accept(&self) -> Result<Stream> {
        match self {
            #[cfg(unix)]
            Self::Unix { listener, uid, .. } => {
                let (stream, _) = listener.accept().await?;
                if stream.peer_cred()?.uid() != *uid {
                    return Err(Error::Unauthorized);
                }
                Ok(Stream::Unix(stream))
            }
            #[cfg(windows)]
            Self::Pipe(listener) => Ok(Stream::PipeServer(listener.accept().await?)),
            Self::Tcp(listener) => {
                let (stream, address) = listener.accept().await?;
                if !address.ip().is_loopback() {
                    return Err(Error::Unauthorized);
                }
                stream.set_nodelay(true)?;
                Ok(Stream::Tcp(stream))
            }
        }
    }
}

/// Two statically dispatched transport variants; no per-frame boxed future.
pub(crate) enum Stream {
    #[cfg(unix)]
    Unix(tokio::net::UnixStream),
    #[cfg(windows)]
    PipeServer(NamedPipeServer),
    #[cfg(windows)]
    PipeClient(NamedPipeClient),
    Tcp(TcpStream),
}

impl AsyncRead for Stream {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        match self.get_mut() {
            #[cfg(unix)]
            Self::Unix(stream) => Pin::new(stream).poll_read(cx, buf),
            #[cfg(windows)]
            Self::PipeServer(stream) => Pin::new(stream).poll_read(cx, buf),
            #[cfg(windows)]
            Self::PipeClient(stream) => Pin::new(stream).poll_read(cx, buf),
            Self::Tcp(stream) => Pin::new(stream).poll_read(cx, buf),
        }
    }
}
impl AsyncWrite for Stream {
    fn poll_write(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        match self.get_mut() {
            #[cfg(unix)]
            Self::Unix(stream) => Pin::new(stream).poll_write(cx, buf),
            #[cfg(windows)]
            Self::PipeServer(stream) => Pin::new(stream).poll_write(cx, buf),
            #[cfg(windows)]
            Self::PipeClient(stream) => Pin::new(stream).poll_write(cx, buf),
            Self::Tcp(stream) => Pin::new(stream).poll_write(cx, buf),
        }
    }
    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match self.get_mut() {
            #[cfg(unix)]
            Self::Unix(stream) => Pin::new(stream).poll_flush(cx),
            #[cfg(windows)]
            Self::PipeServer(stream) => Pin::new(stream).poll_flush(cx),
            #[cfg(windows)]
            Self::PipeClient(stream) => Pin::new(stream).poll_flush(cx),
            Self::Tcp(stream) => Pin::new(stream).poll_flush(cx),
        }
    }
    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match self.get_mut() {
            #[cfg(unix)]
            Self::Unix(stream) => Pin::new(stream).poll_shutdown(cx),
            #[cfg(windows)]
            Self::PipeServer(stream) => Pin::new(stream).poll_shutdown(cx),
            #[cfg(windows)]
            Self::PipeClient(stream) => Pin::new(stream).poll_shutdown(cx),
            Self::Tcp(stream) => Pin::new(stream).poll_shutdown(cx),
        }
    }
}

use super::{AsyncRead, AsyncWrite, LazyLock, Pin, Poll, ReadBuf, TaskContext, TcpStream, io};
#[cfg(any(target_os = "linux", windows))]
use uring_net::{DriverConfig, IoError, UringDriver, UringTcp};

const URING_VARIABLE: &str = "INVENTORY_URING";

#[cfg(any(target_os = "linux", windows))]
static DRIVER: LazyLock<Option<Result<UringDriver, IoError>>> = LazyLock::new(|| {
    std::env::var_os(URING_VARIABLE)
        .is_some_and(|value| value == "1")
        .then(|| UringDriver::start(DriverConfig::default()))
});

pub(in crate::transport) enum Socket {
    Tokio(TcpStream),
    #[cfg(any(target_os = "linux", windows))]
    Uring(UringTcp),
}

impl Socket {
    pub(super) async fn adopt(stream: TcpStream) -> io::Result<Self> {
        #[cfg(not(any(target_os = "linux", windows)))]
        {
            if std::env::var_os(URING_VARIABLE).is_some_and(|value| value == "1") {
                return Err(io::Error::new(
                    io::ErrorKind::Unsupported,
                    "io_uring unavailable",
                ));
            }
            Ok(Self::Tokio(stream))
        }
        #[cfg(any(target_os = "linux", windows))]
        match DRIVER.as_ref() {
            None => Ok(Self::Tokio(stream)),
            Some(Ok(driver)) => driver
                .adopt(stream.into_std()?)
                .await
                .map(Self::Uring)
                .map_err(io::Error::other),
            Some(Err(error)) => Err(io::Error::other(format!(
                "io_uring driver unavailable: {error}"
            ))),
        }
    }
}

impl From<TcpStream> for Socket {
    fn from(stream: TcpStream) -> Self {
        Self::Tokio(stream)
    }
}

impl AsyncRead for Socket {
    fn poll_read(
        self: Pin<&mut Self>,
        context: &mut TaskContext<'_>,
        buffer: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        match self.get_mut() {
            Self::Tokio(stream) => Pin::new(stream).poll_read(context, buffer),
            #[cfg(any(target_os = "linux", windows))]
            Self::Uring(stream) => Pin::new(stream).poll_read(context, buffer),
        }
    }
}

impl AsyncWrite for Socket {
    fn poll_write(
        self: Pin<&mut Self>,
        context: &mut TaskContext<'_>,
        buffer: &[u8],
    ) -> Poll<io::Result<usize>> {
        match self.get_mut() {
            Self::Tokio(stream) => Pin::new(stream).poll_write(context, buffer),
            #[cfg(any(target_os = "linux", windows))]
            Self::Uring(stream) => Pin::new(stream).poll_write(context, buffer),
        }
    }

    fn is_write_vectored(&self) -> bool {
        match self {
            Self::Tokio(stream) => stream.is_write_vectored(),
            #[cfg(any(target_os = "linux", windows))]
            Self::Uring(stream) => stream.is_write_vectored(),
        }
    }

    fn poll_write_vectored(
        self: Pin<&mut Self>,
        context: &mut TaskContext<'_>,
        buffers: &[io::IoSlice<'_>],
    ) -> Poll<io::Result<usize>> {
        match self.get_mut() {
            Self::Tokio(stream) => Pin::new(stream).poll_write_vectored(context, buffers),
            #[cfg(any(target_os = "linux", windows))]
            Self::Uring(stream) => Pin::new(stream).poll_write_vectored(context, buffers),
        }
    }

    fn poll_flush(self: Pin<&mut Self>, context: &mut TaskContext<'_>) -> Poll<io::Result<()>> {
        match self.get_mut() {
            Self::Tokio(stream) => Pin::new(stream).poll_flush(context),
            #[cfg(any(target_os = "linux", windows))]
            Self::Uring(stream) => Pin::new(stream).poll_flush(context),
        }
    }

    fn poll_shutdown(self: Pin<&mut Self>, context: &mut TaskContext<'_>) -> Poll<io::Result<()>> {
        match self.get_mut() {
            Self::Tokio(stream) => Pin::new(stream).poll_shutdown(context),
            #[cfg(any(target_os = "linux", windows))]
            Self::Uring(stream) => Pin::new(stream).poll_shutdown(context),
        }
    }
}

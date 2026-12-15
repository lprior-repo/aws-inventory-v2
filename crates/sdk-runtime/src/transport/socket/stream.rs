use super::*;
use uring_net::driver::{DriverConfig, UringDriver, UringTcp};

const URING_VARIABLE: &str = "INVENTORY_URING";

static DRIVER: LazyLock<Option<Result<UringDriver, String>>> = LazyLock::new(|| {
    std::env::var_os(URING_VARIABLE)
        .is_some_and(|value| value == "1")
        .then(|| UringDriver::start(DriverConfig::default()).map_err(|error| error.to_string()))
});

pub(in crate::transport) enum Socket {
    Tokio(TcpStream),
    Uring(UringTcp),
}

impl Socket {
    pub(super) async fn adopt(stream: TcpStream) -> io::Result<Self> {
        match DRIVER.as_ref() {
            None => Ok(Self::Tokio(stream)),
            Some(Ok(driver)) => driver
                .adopt(stream.into_std()?)
                .await
                .map(Self::Uring)
                .map_err(io::Error::other),
            Some(Err(reason)) => Err(io::Error::other(format!(
                "io_uring driver unavailable: {reason}"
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
            Self::Uring(stream) => Pin::new(stream).poll_write(context, buffer),
        }
    }

    fn is_write_vectored(&self) -> bool {
        match self {
            Self::Tokio(stream) => stream.is_write_vectored(),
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
            Self::Uring(stream) => Pin::new(stream).poll_write_vectored(context, buffers),
        }
    }

    fn poll_flush(self: Pin<&mut Self>, context: &mut TaskContext<'_>) -> Poll<io::Result<()>> {
        match self.get_mut() {
            Self::Tokio(stream) => Pin::new(stream).poll_flush(context),
            Self::Uring(stream) => Pin::new(stream).poll_flush(context),
        }
    }

    fn poll_shutdown(self: Pin<&mut Self>, context: &mut TaskContext<'_>) -> Poll<io::Result<()>> {
        match self.get_mut() {
            Self::Tokio(stream) => Pin::new(stream).poll_shutdown(context),
            Self::Uring(stream) => Pin::new(stream).poll_shutdown(context),
        }
    }
}

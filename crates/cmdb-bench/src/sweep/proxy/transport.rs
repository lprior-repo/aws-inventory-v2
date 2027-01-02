use crate::error::{BenchResult, text};
use futures_util::{StreamExt, TryStreamExt, stream};
use std::{future::Future, io, net::SocketAddr, path::Path, sync::Arc, time::Duration};
use tokio::{
    io::{AsyncRead, AsyncWrite},
    time::timeout,
};
use tokio_rustls::{TlsAcceptor, rustls::ServerConfig};
use tokio_util::sync::CancellationToken;

pub(crate) trait Network {
    type Stream: AsyncRead + AsyncWrite + Unpin + Send + 'static;
    type Listener: Send + 'static;

    fn accept(listener: &Self::Listener) -> impl Future<Output = io::Result<Self::Stream>> + Send;

    fn connect(address: SocketAddr) -> impl Future<Output = io::Result<Self::Stream>> + Send;
}

pub(crate) struct Kernel;

impl Network for Kernel {
    type Stream = tokio::net::TcpStream;
    type Listener = tokio::net::TcpListener;

    async fn accept(listener: &Self::Listener) -> io::Result<Self::Stream> {
        listener.accept().await.map(|(socket, _peer)| socket)
    }

    async fn connect(address: SocketAddr) -> io::Result<Self::Stream> {
        tokio::net::TcpStream::connect(address).await
    }
}
#[derive(Debug, Default)]
pub(crate) struct Report {
    pub connection_failures: u64,
}
pub(super) async fn certificate(work: &Path) -> BenchResult<TlsAcceptor> {
    let (config, pem) = tokio::task::spawn_blocking(identity)
        .await
        .map_err(text)??;
    tokio::fs::write(work.join("proxy-ca.pem"), pem)
        .await
        .map_err(text)?;
    Ok(TlsAcceptor::from(Arc::new(config)))
}
pub(super) fn identity() -> BenchResult<(ServerConfig, String)> {
    let certificate = rcgen::generate_simple_self_signed(vec!["127.0.0.1".into()]).map_err(text)?;
    let key = rustls_pki_types::PrivatePkcs8KeyDer::from(certificate.signing_key.serialize_der());
    let mut config = ServerConfig::builder_with_provider(Arc::new(
        tokio_rustls::rustls::crypto::aws_lc_rs::default_provider(),
    ))
    .with_safe_default_protocol_versions()
    .map_err(text)?
    .with_no_client_auth()
    .with_single_cert(vec![certificate.cert.der().clone()], key.into())
    .map_err(text)?;
    config.alpn_protocols = vec![b"http/1.1".to_vec()];
    Ok((config, certificate.cert.pem()))
}
pub(super) async fn serve<N: Network>(
    server_listener: N::Listener,
    acceptor: TlsAcceptor,
    upstream: SocketAddr,
    server_cancel: CancellationToken,
) -> BenchResult<Report> {
    let incoming = stream::try_unfold(
        (server_listener, server_cancel.child_token()),
        |(listener, cancel)| async move {
            let mut accepted = None;
            while accepted.is_none() {
                tokio::select! {
                    biased;
                    () = cancel.cancelled() => return Ok(None),
                    attempt = N::accept(&listener) => match attempt {
                        Err(error) if matches!(error.kind(), io::ErrorKind::ConnectionAborted | io::ErrorKind::ConnectionReset | io::ErrorKind::Interrupted | io::ErrorKind::WouldBlock) => tokio::time::sleep(Duration::from_millis(10)).await,
                        Err(error) => return Err(text(error)),
                        Ok(socket) => accepted = Some(socket),
                    }
                }
            }
            match accepted {
                Some(socket) => Ok(Some((socket, (listener, cancel)))),
                None => std::future::pending().await,
            }
        },
    );
    incoming
        .take(1_000_000_000)
        .map_ok(|socket| pipe::<N>(socket, &acceptor, upstream, &server_cancel))
        .try_buffer_unordered(inventory_harness::proxy::MAX_CONNECTIONS)
        .try_fold(Report::default(), |mut report, failed| async move {
            report.connection_failures = report
                .connection_failures
                .checked_add(u64::from(failed))
                .ok_or("connection failure counter overflow")?;
            Ok(report)
        })
        .await
}
async fn pipe<N: Network>(
    socket: N::Stream,
    acceptor: &TlsAcceptor,
    upstream: SocketAddr,
    cancel: &CancellationToken,
) -> BenchResult<bool> {
    tokio::select! {
        biased;
        () = cancel.cancelled() => Ok(false),
        result = relay::<N>(socket, acceptor, upstream) => match result {
            Ok(()) => Ok(false),
            Err(error) => {
                eprintln!("proxy TLS connection failed: {error}");
                Ok(true)
            }
        },
    }
}
async fn relay<N: Network>(
    socket: N::Stream,
    acceptor: &TlsAcceptor,
    upstream: SocketAddr,
) -> Result<(), std::io::Error> {
    let mut tls = timeout(Duration::from_secs(10), acceptor.accept(socket))
        .await
        .map_err(std::io::Error::other)??;
    let mut tcp = timeout(Duration::from_secs(10), N::connect(upstream))
        .await
        .map_err(std::io::Error::other)??;
    match copy_active(&mut tls, &mut tcp).await {
        Ok(_) => {}
        Err(error)
            if matches!(
                error.kind(),
                std::io::ErrorKind::UnexpectedEof
                    | std::io::ErrorKind::ConnectionReset
                    | std::io::ErrorKind::BrokenPipe
            ) => {}
        Err(error) => return Err(error),
    }
    Ok(())
}
async fn copy_active<A, B>(left: &mut A, right: &mut B) -> io::Result<()>
where
    A: AsyncRead + AsyncWrite + Unpin,
    B: AsyncRead + AsyncWrite + Unpin,
{
    let activity = tokio::sync::Notify::new();
    let (lr, lw) = tokio::io::split(left);
    let (rr, rw) = tokio::io::split(right);
    let relay = async { tokio::try_join!(forward(lr, rw, &activity), forward(rr, lw, &activity)) };
    tokio::pin!(relay);
    while let Some(()) = tokio::select! {
        result = &mut relay => return result.map(|_| ()),
        () = activity.notified() => Some(()),
        () = tokio::time::sleep(Duration::from_secs(60)) => return Err(io::ErrorKind::TimedOut.into()),
    } {}
    Ok(())
}

async fn forward(
    mut reader: impl AsyncRead + Unpin,
    mut writer: impl AsyncWrite + Unpin,
    activity: &tokio::sync::Notify,
) -> io::Result<()> {
    use tokio::io::AsyncWriteExt;
    let mut buffer = vec![0; 8192];
    while let Some(len) = read_chunk(&mut reader, &mut buffer).await? {
        writer
            .write_all(buffer.get(..len).ok_or(io::ErrorKind::InvalidData)?)
            .await?;
        writer.flush().await?;
        activity.notify_one();
    }
    writer.shutdown().await
}

async fn read_chunk<R: AsyncRead + Unpin>(
    reader: &mut R,
    buffer: &mut [u8],
) -> io::Result<Option<usize>> {
    use tokio::io::AsyncReadExt;
    let len = reader.read(buffer).await?;
    Ok((len != 0).then_some(len))
}

#[cfg(test)]
#[tokio::test(start_paused = true)]
async fn relay_extends_deadline_on_progress_then_expires() -> io::Result<()> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let (mut source, mut left) = tokio::io::duplex(16);
    let (mut right, mut sink) = tokio::io::duplex(16);
    let start = tokio::time::Instant::now();
    let clients = async {
        for byte in [1, 2] {
            tokio::time::sleep(Duration::from_secs(45)).await;
            source.write_u8(byte).await?;
            assert_eq!(sink.read_u8().await?, byte);
        }
        Ok::<_, io::Error>(())
    };
    let (result, transferred) = tokio::join!(copy_active(&mut left, &mut right), clients);
    transferred?;
    assert_eq!(
        result.err().map(|error| error.kind()),
        Some(io::ErrorKind::TimedOut)
    );
    assert!(start.elapsed() >= Duration::from_secs(150));
    Ok(())
}

//! Loopback request/response latency and throughput: `UringDriver` against a
//! plain tokio client. Both talk to the same echo server.

use std::future::Future;
use std::net::{Ipv4Addr, SocketAddr};
use std::time::{Duration, Instant};

use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use uring_net::driver::{DriverConfig, UringDriver};

const RUN: Duration = Duration::from_secs(3);
const PAYLOAD: [u8; 512] = [7; 512];

type Result<T, E = Box<dyn std::error::Error + Send + Sync>> = std::result::Result<T, E>;

fn main() -> Result<()> {
    let server = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(4)
        .enable_all()
        .build()?;
    let addr = server.block_on(start_echo())?;
    let client = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(4)
        .enable_all()
        .build()?;
    client.block_on(async {
        let driver = UringDriver::start(DriverConfig::default())?;
        for connections in [1, 10, 100] {
            report(
                "tokio",
                connections,
                run(connections, move || async move {
                    let stream = TcpStream::connect(addr).await?;
                    stream.set_nodelay(true)?;
                    Ok(stream)
                })
                .await?,
            );
            let driver = driver.clone();
            report(
                "uring",
                connections,
                run(connections, move || {
                    let driver = driver.clone();
                    async move { Ok(driver.connect(addr).await?) }
                })
                .await?,
            );
        }
        Ok(())
    })
}

async fn start_echo() -> Result<SocketAddr> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
    let addr = listener.local_addr()?;
    tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            tokio::spawn(async move {
                let _ = stream.set_nodelay(true);
                let mut buf = [0; 4096];
                while let Ok(n @ 1..) = stream.read(&mut buf).await {
                    if stream.write_all(&buf[..n]).await.is_err() {
                        break;
                    }
                }
            });
        }
    });
    Ok(addr)
}

/// Round-trip latencies from `connections` concurrent clients over `RUN`.
async fn run<S, C, F>(connections: usize, connect: C) -> Result<Vec<Duration>>
where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
    C: Fn() -> F,
    F: Future<Output = Result<S>>,
{
    let mut clients = Vec::with_capacity(connections);
    for _ in 0..connections {
        let mut stream = connect().await?;
        clients.push(tokio::spawn(async move {
            let mut latencies = Vec::new();
            let mut reply = PAYLOAD;
            let started = Instant::now();
            while started.elapsed() < RUN {
                let sent = Instant::now();
                stream.write_all(&PAYLOAD).await?;
                stream.flush().await?;
                stream.read_exact(&mut reply).await?;
                latencies.push(sent.elapsed());
            }
            Ok::<_, std::io::Error>(latencies)
        }));
    }
    let mut all = Vec::new();
    for client in clients {
        all.extend(client.await??);
    }
    all.sort_unstable();
    Ok(all)
}

fn report(name: &str, connections: usize, latencies: Vec<Duration>) {
    let at = |percent: usize| {
        latencies
            .get(latencies.len().saturating_sub(1) * percent / 100)
            .copied()
            .unwrap_or_default()
    };
    println!(
        "{name:5} conns={connections:3} req/s={:8.0} p50={:?} p99={:?}",
        latencies.len() as f64 / RUN.as_secs_f64(),
        at(50),
        at(99),
    );
}

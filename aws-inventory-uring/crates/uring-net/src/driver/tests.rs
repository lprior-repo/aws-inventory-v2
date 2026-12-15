use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};

use tokio::io::{AsyncReadExt, AsyncWriteExt};

use super::*;

const ECHO_BUF: usize = 16 * 1024;

fn io_error(err: IoError) -> io::Error {
    match err {
        IoError::Os(io_err) => io_err,
        _ => io::Error::other(err.to_string()),
    }
}

fn pattern(len: usize) -> Vec<u8> {
    let mut data = Vec::with_capacity(len);
    for i in 0..len {
        let mixed = (((i as u64).wrapping_mul(2_654_435_761) >> 24) as u8) ^ (i as u8);
        data.push(mixed);
    }
    data
}

fn spawn_echo_server(listener: TcpListener) {
    thread::spawn(move || {
        for accepted in listener.incoming() {
            let Ok(mut stream) = accepted else {
                continue;
            };
            thread::spawn(move || {
                let mut buf = [0u8; ECHO_BUF];
                loop {
                    match stream.read(&mut buf) {
                        Ok(0) => break,
                        Ok(n) => {
                            if stream.write_all(&buf[..n]).is_err() {
                                break;
                            }
                        }
                        Err(err) if err.kind() == io::ErrorKind::Interrupted => continue,
                        Err(_) => break,
                    }
                }
            });
        }
    });
}

async fn echo_round_trip(
    driver: &UringDriver,
    addr: SocketAddr,
    payload: &[u8],
) -> Result<bool, io::Error> {
    let mut tcp = driver.connect(addr).await.map_err(io_error)?;
    let (mut reader, mut writer) = tokio::io::split(&mut tcp);
    let mut echoed = vec![0u8; payload.len()];
    let (read_result, write_result) =
        tokio::join!(reader.read_exact(&mut echoed), writer.write_all(payload));
    read_result?;
    write_result?;
    Ok(echoed == payload)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn echo_round_trips_one_mebibyte() -> Result<(), Box<dyn std::error::Error>> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let addr = listener.local_addr()?;
    spawn_echo_server(listener);

    let driver = UringDriver::start(DriverConfig::default())?;
    let mut tcp = driver.connect(addr).await?;
    assert_eq!(tcp.peer_addr(), addr);

    let payload = pattern(1024 * 1024);
    let (mut reader, mut writer) = tokio::io::split(&mut tcp);
    let mut echoed = vec![0u8; payload.len()];
    let (read_result, write_result) =
        tokio::join!(reader.read_exact(&mut echoed), writer.write_all(&payload));
    read_result?;
    write_result?;
    assert_eq!(echoed, payload);
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn peer_close_reads_end_of_stream() -> Result<(), Box<dyn std::error::Error>> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let addr = listener.local_addr()?;
    thread::spawn(move || {
        if let Ok((mut stream, _peer)) = listener.accept() {
            let _ = stream.write_all(b"hello");
            let _ = stream.shutdown(std::net::Shutdown::Write);
        }
    });

    let driver = UringDriver::start(DriverConfig::default())?;
    let mut tcp = driver.connect(addr).await?;
    let mut head = [0u8; 5];
    tcp.read_exact(&mut head).await?;
    assert_eq!(&head, b"hello");
    let mut tail = [0u8; 16];
    let tail_len = tcp.read(&mut tail).await?;
    assert_eq!(tail_len, 0);
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn refused_connect_reports_error() -> Result<(), Box<dyn std::error::Error>> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let addr = listener.local_addr()?;
    drop(listener);

    let driver = UringDriver::start(DriverConfig::default())?;
    let result = driver.connect(addr).await;
    assert!(result.is_err());
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn two_hundred_connections_echo_concurrently() -> Result<(), Box<dyn std::error::Error>> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let addr = listener.local_addr()?;
    spawn_echo_server(listener);

    let driver = UringDriver::start(DriverConfig::default())?;
    let mut tasks = Vec::with_capacity(200);
    for index in 0..200usize {
        let driver = driver.clone();
        tasks.push(tokio::spawn(async move {
            let mut payload = pattern(4096);
            payload.rotate_left(index % 4096);
            echo_round_trip(&driver, addr, &payload).await
        }));
    }
    for task in tasks {
        assert!(task.await??);
    }
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn slow_reader_applies_backpressure_without_loss() -> Result<(), Box<dyn std::error::Error>> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let addr = listener.local_addr()?;
    let payload = pattern(4 * 1024 * 1024);
    let server_payload = payload.clone();
    thread::spawn(move || {
        if let Ok((mut stream, _peer)) = listener.accept() {
            let _ = stream.write_all(&server_payload);
            let _ = stream.shutdown(std::net::Shutdown::Write);
        }
    });

    let config = DriverConfig {
        reactor: DriverConfig::default().reactor,
        read_high_water: 65_536,
        write_high_water: 262_144,
    };
    let driver = UringDriver::start(config)?;
    let mut tcp = driver.connect(addr).await?;
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    let mut received = Vec::with_capacity(payload.len());
    tcp.read_to_end(&mut received).await?;
    assert_eq!(received, payload);
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn small_pool_still_serves_many_connections() -> Result<(), Box<dyn std::error::Error>> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let addr = listener.local_addr()?;
    spawn_echo_server(listener);

    let config = DriverConfig {
        reactor: ReactorConfig {
            buf_pool: BufPoolConfig::new(8, 16_384),
            register_buffers: false,
            ..ReactorConfig::default()
        },
        read_high_water: 262_144,
        write_high_water: 262_144,
    };
    let driver = UringDriver::start(config)?;
    let mut tasks = Vec::with_capacity(64);
    for _ in 0..64usize {
        let driver = driver.clone();
        tasks.push(tokio::spawn(async move {
            echo_round_trip(&driver, addr, &pattern(64 * 1024)).await
        }));
    }
    for task in tasks {
        assert!(task.await??);
    }
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn adopted_std_stream_echoes() -> Result<(), Box<dyn std::error::Error>> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let addr = listener.local_addr()?;
    spawn_echo_server(listener);

    let driver = UringDriver::start(DriverConfig::default())?;
    let stream = TcpStream::connect(addr)?;
    stream.set_nonblocking(true)?;
    let mut tcp = driver.adopt(stream).await?;
    assert_eq!(tcp.peer_addr(), addr);

    let payload = pattern(64 * 1024);
    let (mut reader, mut writer) = tokio::io::split(&mut tcp);
    let mut echoed = vec![0u8; payload.len()];
    let (read_result, write_result) =
        tokio::join!(reader.read_exact(&mut echoed), writer.write_all(&payload));
    read_result?;
    write_result?;
    assert_eq!(echoed, payload);
    Ok(())
}

fn tiny_driver() -> Result<UringDriver, IoError> {
    let mut config = DriverConfig::default();
    config.reactor.buf_pool = BufPoolConfig::new(3, 256);
    config.write_high_water = 512;
    UringDriver::start(config)
}

#[tokio::test]
async fn cancelled_quiet_receive_releases_the_only_read_slot()
-> Result<(), Box<dyn std::error::Error>> {
    let driver = tiny_driver()?;
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let addr = listener.local_addr()?;
    let mut first = driver.adopt(TcpStream::connect(addr)?).await?;
    let (mut quiet, _) = listener.accept()?;
    let mut next = driver.adopt(TcpStream::connect(addr)?).await?;
    let (mut sender, _) = listener.accept()?;
    let mut byte = [0u8; 1];
    let mut cx = Context::from_waker(Waker::noop());
    assert!(
        Pin::new(&mut first)
            .poll_read(&mut cx, &mut ReadBuf::new(&mut byte))
            .is_pending()
    );
    for _ in 0..4 {
        assert!(
            Pin::new(&mut next)
                .poll_read(&mut cx, &mut ReadBuf::new(&mut byte))
                .is_pending()
        );
    }
    next.write_all(b"ping").await?;
    next.flush().await?;
    drop(first);
    sender.write_all(b"abc")?;
    let mut response = [0u8; 3];
    tokio::time::timeout(
        std::time::Duration::from_secs(2),
        next.read_exact(&mut response),
    )
    .await??;
    assert_eq!(&response, b"abc");
    quiet.set_read_timeout(Some(std::time::Duration::from_secs(2)))?;
    assert_eq!(quiet.read(&mut byte)?, 0);
    Ok(())
}

#[tokio::test]
async fn unread_adoption_reply_closes_the_peer() -> Result<(), Box<dyn std::error::Error>> {
    let driver = tiny_driver()?;
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let peer_addr = listener.local_addr()?;
    let stream = TcpStream::connect(peer_addr)?;
    let (mut peer, _) = listener.accept()?;
    let (sender, receiver) = oneshot::channel();
    driver.shared.dispatch(Command::Adopt {
        fd: stream.into(),
        peer_addr,
        reply: ConnectReply {
            sender,
            driver: driver.clone(),
        },
    })?;
    let barrier = driver.adopt(TcpStream::connect(peer_addr)?).await?;
    drop(receiver);
    peer.set_read_timeout(Some(std::time::Duration::from_secs(2)))?;
    assert_eq!(peer.read(&mut [0; 1])?, 0);
    drop(barrier);
    Ok(())
}

#[tokio::test]
async fn shutdown_drains_partial_writes_before_eof() -> Result<(), Box<dyn std::error::Error>> {
    let driver = tiny_driver()?;
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let mut client = driver
        .adopt(TcpStream::connect(listener.local_addr()?)?)
        .await?;
    let (mut peer, _) = listener.accept()?;
    peer.set_read_timeout(Some(std::time::Duration::from_secs(2)))?;
    let payload = pattern(16385);
    client.write_all(&payload).await?;
    client.shutdown().await?;
    let mut received = Vec::new();
    peer.read_to_end(&mut received)?;
    assert_eq!(received, payload);
    assert_eq!(
        client.write(b"x").await.err().map(|e| e.kind()),
        Some(io::ErrorKind::BrokenPipe)
    );
    Ok(())
}

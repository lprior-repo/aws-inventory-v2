#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use inventory_control::{
    AuthToken, Client, ClientOptions, Endpoint, Error, Id, PROTOCOL_VERSION_BYTE, Request,
    Response,
    protocol::{self, Kind},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
};
use tokio_util::sync::CancellationToken;

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error + Send + Sync>>;

async fn handshake(stream: &mut TcpStream) -> TestResult {
    let mut header = [0_u8; 41];
    stream.read_exact(&mut header).await?;
    assert_eq!(header.get(..8), Some(b"IWCAUTH1".as_slice()));
    assert_eq!(header[40], PROTOCOL_VERSION_BYTE);
    stream.write_all(&[PROTOCOL_VERSION_BYTE]).await?;
    Ok(())
}

#[tokio::test]
async fn corrupt_or_truncated_report_never_returns_success() -> TestResult {
    for truncate in [false, true] {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let address = listener.local_addr()?;
        let mut tasks = tokio::task::JoinSet::new();
        tasks.spawn(async move {
            let (mut stream, _) = listener.accept().await?;
            handshake(&mut stream).await?;
            let request: Request = protocol::read_json(&mut stream).await?;
            assert!(matches!(request, Request::Report { .. }));
            protocol::write_json(
                &mut stream,
                &Response::Report {
                    bytes: 4,
                    sha256: "0".repeat(64),
                },
            )
            .await?;
            protocol::write(
                &mut stream,
                Kind::Data,
                if truncate { b"abc" } else { b"abcd" },
            )
            .await?;
            if !truncate {
                protocol::write(&mut stream, Kind::End, &[]).await?;
            }
            Ok::<_, Box<dyn std::error::Error + Send + Sync>>(())
        });
        let client = Client::with_endpoint(
            Endpoint::loopback(address, AuthToken::generate())?,
            ClientOptions::default(),
        )?;
        let mut output = tokio::io::sink();
        assert!(
            client
                .report_to(&Id::new(), &mut output, &CancellationToken::new())
                .await
                .is_err()
        );
        while let Some(joined) = tasks.join_next().await {
            joined??;
        }
    }
    Ok(())
}

#[tokio::test]
async fn cancelled_request_never_contacts_the_server() -> TestResult {
    let client = Client::with_endpoint(
        Endpoint::loopback("127.0.0.1:9".parse()?, AuthToken::generate())?,
        ClientOptions::default(),
    )?;
    let cancel = CancellationToken::new();
    cancel.cancel();
    assert!(matches!(
        client.request(&Request::Ping {}, &cancel).await,
        Err(Error::Cancelled)
    ));
    Ok(())
}

#[tokio::test]
async fn incomplete_handshake_obeys_the_client_deadline() -> TestResult {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let address = listener.local_addr()?;
    let done = CancellationToken::new();
    let server_done = done.clone();
    let mut tasks = tokio::task::JoinSet::new();
    tasks.spawn(async move {
        tokio::select! {biased;()=server_done.cancelled()=>{},accepted=listener.accept()=>{let (_stream,_)=accepted?;server_done.cancelled().await;}}
        Ok::<_,std::io::Error>(())
    });
    let client = Client::with_endpoint(
        Endpoint::loopback(address, AuthToken::generate())?,
        ClientOptions {
            timeout: std::time::Duration::from_millis(30),
            ..ClientOptions::default()
        },
    )?;
    assert!(matches!(
        client
            .request(&Request::Ping {}, &CancellationToken::new())
            .await,
        Err(Error::Deadline)
    ));
    done.cancel();
    while let Some(joined) = tasks.join_next().await {
        joined??;
    }
    Ok(())
}

#[test]
fn control_never_binds_or_connects_to_a_public_address() -> TestResult {
    for address in [
        "0.0.0.0:1234",
        "192.0.2.1:1234",
        "[::]:1234",
        "[2001:db8::1]:1234",
    ] {
        assert!(Endpoint::loopback(address.parse()?, AuthToken::generate()).is_err());
    }
    Endpoint::loopback("[::1]:1234".parse()?, AuthToken::generate())?;
    Ok(())
}

#[cfg(unix)]
#[test]
fn token_files_are_private_nonreplacing_bounded_and_redacted() -> TestResult {
    use std::os::unix::fs::PermissionsExt;
    let directory = tempfile::tempdir()?;
    let file = directory.path().join("token");
    AuthToken::create_file(&file)?;
    assert!(AuthToken::create_file(&file).is_err());
    let token = AuthToken::load(&file)?;
    assert_eq!(format!("{token:?}"), "AuthToken([REDACTED])");
    assert_eq!(
        std::fs::metadata(&file)?.permissions().mode() & 0o777,
        0o600
    );
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644))?;
    assert!(AuthToken::load(&file).is_err());
    for value in [
        "".to_owned(),
        "0".repeat(64),
        "A".repeat(64),
        "1".repeat(65),
        format!("{}\n\n", "1".repeat(64)),
    ] {
        assert!(AuthToken::parse(&value).is_err());
    }
    assert!(AuthToken::parse(&"1".repeat(64)).is_ok());
    Ok(())
}

#[test]
fn report_bound_must_be_nonzero() -> TestResult {
    let endpoint = Endpoint::loopback("127.0.0.1:9".parse()?, AuthToken::generate())?;
    for maximum_report_bytes in [0, 1, ClientOptions::default().maximum_report_bytes] {
        let result = Client::with_endpoint(
            endpoint.clone(),
            ClientOptions {
                maximum_report_bytes,
                ..ClientOptions::default()
            },
        );
        if maximum_report_bytes == 0 {
            assert!(matches!(
                result,
                Err(Error::Invalid("control client options"))
            ));
        } else {
            result?;
        }
    }
    Ok(())
}

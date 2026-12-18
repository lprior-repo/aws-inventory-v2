//! Deterministic network simulations of the control wire: the token handshake
//! and bounded frames, driven over turmoil sockets with seeded latency.
use std::{net::Ipv4Addr, time::Duration};

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use turmoil::net::{TcpListener, TcpStream};

use crate::{AuthToken, Error, MAX_FRAME_BYTES, Request, Response, protocol};

const PORT: u16 = 4_410;
const SEEDS: u64 = 16;

type SimResult = Result<(), Box<dyn std::error::Error>>;

fn simulation(seed: u64) -> turmoil::Builder {
    let mut builder = turmoil::Builder::new();
    let _configured = builder
        .simulation_duration(Duration::from_secs(60))
        .min_message_latency(Duration::from_millis(1))
        .max_message_latency(Duration::from_millis(80))
        .rng_seed(seed);
    builder
}

async fn listen() -> std::io::Result<TcpListener> {
    TcpListener::bind((Ipv4Addr::UNSPECIFIED, PORT)).await
}

async fn dial() -> std::io::Result<TcpStream> {
    TcpStream::connect(("server", PORT)).await
}

async fn serve_one(listener: &TcpListener, token: &AuthToken) -> crate::Result<()> {
    let (mut stream, _peer) = listener.accept().await?;
    token.accept(&mut stream).await?;
    let request: Request = protocol::read_json(&mut stream).await?;
    let response = match request.validate() {
        Ok(()) => Response::Draining,
        Err(error) => Response::Error {
            code: error.code().to_owned(),
        },
    };
    protocol::write_json(&mut stream, &response).await
}

#[test]
fn authenticated_request_round_trips_under_seeded_latency() -> SimResult {
    for seed in 0..SEEDS {
        let token = AuthToken::generate();
        let mut sim = simulation(seed).build();
        let server_token = token.clone();
        sim.host("server", move || {
            let token = server_token.clone();
            async move {
                let listener = listen().await?;
                serve_one(&listener, &token).await?;
                Ok(())
            }
        });
        sim.client("client", async move {
            let mut stream = dial().await?;
            token.offer(&mut stream).await?;
            protocol::write_json(&mut stream, &Request::Drain {}).await?;
            let response: Response = protocol::read_json(&mut stream).await?;
            if !matches!(response, Response::Draining) {
                return Err(format!("seed {seed}: unexpected response {response:?}").into());
            }
            Ok(())
        });
        sim.run()?;
    }
    Ok(())
}

#[test]
fn invalid_request_gets_an_error_frame_not_a_dropped_connection() -> SimResult {
    let token = AuthToken::generate();
    let mut sim = simulation(3).build();
    let server_token = token.clone();
    sim.host("server", move || {
        let token = server_token.clone();
        async move {
            let listener = listen().await?;
            serve_one(&listener, &token).await?;
            Ok(())
        }
    });
    sim.client("client", async move {
        let mut stream = dial().await?;
        token.offer(&mut stream).await?;
        let request = Request::List { after: 0, limit: 0 };
        protocol::write_json(&mut stream, &request).await?;
        let response: Response = protocol::read_json(&mut stream).await?;
        match response {
            Response::Error { code } if !code.is_empty() => Ok(()),
            other => Err(format!("expected an error frame, got {other:?}").into()),
        }
    });
    sim.run()
}

#[test]
fn wrong_token_is_refused_before_any_frame() -> SimResult {
    let mut sim = simulation(5).build();
    sim.host("server", || async {
        let listener = listen().await?;
        let (mut stream, _peer) = listener.accept().await?;
        match AuthToken::generate().accept(&mut stream).await {
            Err(Error::Unauthorized) => Ok(()),
            other => Err(format!("forged token was not refused: {other:?}").into()),
        }
    });
    sim.client("client", async {
        let mut stream = dial().await?;
        match AuthToken::generate().offer(&mut stream).await {
            Err(_refused) => Ok(()),
            Ok(()) => Err("client was acknowledged with a forged token".into()),
        }
    });
    sim.run()
}

#[test]
fn frame_cut_by_a_crashed_client_fails_the_read_instead_of_hanging() -> SimResult {
    let token = AuthToken::generate();
    let mut sim = simulation(11).build();
    let server_token = token.clone();
    sim.host("server", move || {
        let token = server_token.clone();
        async move {
            let listener = listen().await?;
            let (mut stream, _peer) = listener.accept().await?;
            token.accept(&mut stream).await?;
            let read = tokio::time::timeout(
                Duration::from_secs(30),
                protocol::read_json::<Request>(&mut stream),
            )
            .await;
            match read {
                Ok(Err(Error::Io(_eof))) => Ok(()),
                Ok(other) => Err(format!("cut frame was not an I/O failure: {other:?}").into()),
                Err(_elapsed) => Err("server hung on a cut frame".into()),
            }
        }
    });
    sim.client("client", async move {
        let mut stream = dial().await?;
        token.offer(&mut stream).await?;
        let header = protocol::header(protocol::Kind::Json, 64)?;
        stream.write_all(&header).await?;
        stream.write_all(b"{\"command\":").await?;
        stream.flush().await?;
        drop(stream);
        Ok(())
    });
    sim.run()
}

#[test]
fn oversized_frame_header_is_rejected_before_its_body_arrives() -> SimResult {
    let token = AuthToken::generate();
    let mut sim = simulation(13).build();
    let server_token = token.clone();
    sim.host("server", move || {
        let token = server_token.clone();
        async move {
            let listener = listen().await?;
            let (mut stream, _peer) = listener.accept().await?;
            token.accept(&mut stream).await?;
            match protocol::read(&mut stream).await {
                Err(Error::Protocol(_reason)) => Ok(()),
                Err(other) => Err(format!("oversized frame gave {other}").into()),
                Ok(_frame) => Err("oversized frame was accepted".into()),
            }
        }
    });
    sim.client("client", async move {
        let mut stream = dial().await?;
        token.offer(&mut stream).await?;
        let oversized = u32::try_from(MAX_FRAME_BYTES.saturating_add(1))?;
        let [n0, n1, n2, n3] = oversized.to_be_bytes();
        let header = [b'I', b'W', b'C', b'1', 1, 0, 0, 0, n0, n1, n2, n3];
        stream.write_all(&header).await?;
        stream.flush().await?;
        let mut rest = Vec::new();
        let _closed = stream.read_to_end(&mut rest).await;
        Ok(())
    });
    sim.run()
}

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
            let token_copy = server_token.clone();
            async move {
                let listener = listen().await?;
                serve_one(&listener, &token_copy).await?;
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
        let token_copy = server_token.clone();
        async move {
            let listener = listen().await?;
            serve_one(&listener, &token_copy).await?;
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
        let token_copy = server_token.clone();
        async move {
            let listener = listen().await?;
            let (mut stream, _peer) = listener.accept().await?;
            token_copy.accept(&mut stream).await?;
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
        let token_copy = server_token.clone();
        async move {
            let listener = listen().await?;
            let (mut stream, _peer) = listener.accept().await?;
            token_copy.accept(&mut stream).await?;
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

#[derive(Debug, PartialEq, Eq)]
enum FrameOutcome {
    InvalidJson,
    WrongKind,
    Accepted,
}

fn replay_frame_faults(seed: u64) -> Result<Vec<FrameOutcome>, Box<dyn std::error::Error>> {
    let token = AuthToken::parse(&"ab".repeat(32))?;
    let server_token = token.clone();
    let (events, trace) = std::sync::mpsc::channel();
    let mut sim = simulation(seed).build();
    sim.host("server", move || {
        let token_copy = server_token.clone();
        let events_copy = events.clone();
        async move {
            let listener = listen().await?;
            for _ in 0..SEEDS {
                let outcome = match serve_one(&listener, &token_copy).await {
                    Err(Error::Json(_)) => FrameOutcome::InvalidJson,
                    Err(Error::Protocol("JSON frame required")) => FrameOutcome::WrongKind,
                    other => return Err(format!("unexpected fault result: {other:?}").into()),
                };
                events_copy.send(outcome)?;
                serve_one(&listener, &token_copy).await?;
                events_copy.send(FrameOutcome::Accepted)?;
            }
            Ok(())
        }
    });
    sim.client("client", async move {
        for bit in 0..SEEDS {
            let mut stream = dial().await?;
            token.offer(&mut stream).await?;
            let kind = if (seed >> bit) & 1 == 0 {
                protocol::Kind::Json
            } else {
                protocol::Kind::Data
            };
            protocol::write(&mut stream, kind, b"{").await?;
            let mut reply = [0_u8; 1];
            assert_eq!(stream.read(&mut reply).await?, 0, "fault received a reply");

            let mut retry = dial().await?;
            token.offer(&mut retry).await?;
            protocol::write_json(&mut retry, &Request::Drain {}).await?;
            let response: Response = protocol::read_json(&mut retry).await?;
            assert!(
                matches!(response, Response::Draining),
                "seed {seed}, round {bit}"
            );
        }
        Ok(())
    });
    sim.run()?;
    Ok(trace.try_iter().collect())
}

#[test]
fn seeded_frame_faults_replay_exactly_and_isolate_failed_connections() -> SimResult {
    let first = replay_frame_faults(0xa55a)?;
    assert_eq!(first, replay_frame_faults(0xa55a)?);
    let distinct = replay_frame_faults(0x3cc3)?;
    assert_ne!(first, distinct);
    for (seed, trace) in [(0xa55a_u64, first), (0x3cc3_u64, distinct)] {
        let expected: Vec<_> = (0..SEEDS)
            .flat_map(|bit| {
                let failure = if seed & (1_u64 << bit) == 0 {
                    FrameOutcome::InvalidJson
                } else {
                    FrameOutcome::WrongKind
                };
                [failure, FrameOutcome::Accepted]
            })
            .collect();
        assert_eq!(trace, expected, "seed {seed}");
    }
    Ok(())
}

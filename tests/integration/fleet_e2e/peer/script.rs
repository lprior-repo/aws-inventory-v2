use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
    time::Instant,
};

use anyhow::{Context, Result, ensure};
use tokio_util::sync::CancellationToken;

use super::{Request, Scenario, protocol};
use crate::fleet_e2e::{FIRST, SECOND};

const ATTEMPT_LIMIT: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Phase {
    InitialRetry,
    Unchanged,
    ChangedMissing,
    DeniedMissing,
    SecondMiss,
    Blocked,
    HoldResponse,
    Recovered,
}

impl Phase {
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::InitialRetry => "initial_retry",
            Self::Unchanged => "unchanged",
            Self::ChangedMissing => "changed_missing",
            Self::DeniedMissing => "denied_missing",
            Self::SecondMiss => "second_miss",
            Self::Blocked => "blocked",
            Self::HoldResponse => "hold_response",
            Self::Recovered => "recovered",
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Attempt {
    pub(crate) phase: Phase,
    pub(crate) account: String,
    pub(crate) operation: String,
    pub(crate) page: Option<u16>,
    pub(crate) status: u16,
    pub(crate) at: Instant,
}

#[derive(Debug)]
struct State {
    phase: Phase,
    attempts: BTreeMap<(String, String, String, String, Option<u16>), u16>,
    history: Vec<Attempt>,
}

#[derive(Debug)]
pub(crate) struct Script {
    state: Mutex<State>,
    gate: Arc<Gate>,
}

#[derive(Debug)]
pub(crate) struct Gate {
    entered: CancellationToken,
    released: CancellationToken,
}

impl Gate {
    pub(super) async fn wait(&self) {
        self.entered.cancel();
        self.released.cancelled().await;
    }
}

impl Script {
    pub(crate) fn new(phase: Phase) -> Arc<Self> {
        Arc::new(Self {
            state: Mutex::new(State {
                phase,
                attempts: BTreeMap::new(),
                history: Vec::new(),
            }),
            gate: Arc::new(Gate {
                entered: CancellationToken::new(),
                released: CancellationToken::new(),
            }),
        })
    }

    pub(crate) fn set_phase(&self, phase: Phase) -> Result<()> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| anyhow::anyhow!("script state poisoned"))?;
        state.phase = phase;
        state.attempts.clear();
        Ok(())
    }

    pub(crate) fn history(&self) -> Result<Vec<Attempt>> {
        self.state
            .lock()
            .map(|state| state.history.clone())
            .map_err(|_| anyhow::anyhow!("script history poisoned"))
    }

    pub(crate) async fn blocked(&self) -> Result<()> {
        tokio::time::timeout(crate::fleet_e2e::DEADLINE, self.gate.entered.cancelled()).await?;
        Ok(())
    }

    pub(crate) fn release(&self) {
        self.gate.released.cancel();
    }

    pub(super) fn respond(
        &self,
        request: &Request,
        scenario: &Scenario,
    ) -> Result<protocol::Response> {
        let protocol = protocol::wire_protocol(request.service.as_str())?;
        let (phase, attempt) = self.begin_attempt(request)?;
        let status = reply_status(phase, request, attempt);
        self.record(phase, request, status)?;
        if status == 0 {
            return Ok(protocol::Response::Blocked {
                gate: Arc::clone(&self.gate),
                reply: None,
            });
        }
        let response_status = match status {
            200 => "200 OK",
            429 => "429 Too Many Requests",
            503 => "503 Service Unavailable",
            403 => "403 Forbidden",
            _ => anyhow::bail!("unsupported scripted status"),
        };
        let body = if status == 200 {
            protocol::document(request, scenario, Some(phase))?
        } else {
            protocol::error_document(
                protocol,
                error_code(request.service.as_str(), status),
                "scripted local fixture",
            )
        };
        let retry_after = (status == 429).then_some(1);
        let bytes = protocol::encode(protocol, response_status, &body, retry_after)?;
        if matches!(
            (
                phase,
                request.operation.as_str(),
                request.account.as_str(),
                request.page
            ),
            (Phase::HoldResponse, "DescribeInstances", FIRST, Some(1))
        ) {
            return Ok(protocol::Response::Blocked {
                gate: Arc::clone(&self.gate),
                reply: Some(bytes),
            });
        }
        Ok(protocol::Response::Bytes(bytes))
    }

    fn begin_attempt(&self, request: &Request) -> Result<(Phase, u16)> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| anyhow::anyhow!("script state poisoned"))?;
        ensure!(
            state.history.len() < ATTEMPT_LIMIT,
            "script request budget exhausted"
        );
        let key = (
            request.account.clone(),
            request.region.clone(),
            request.service.clone(),
            request.operation.clone(),
            request.page,
        );
        let count = state.attempts.entry(key).or_insert(0);
        let attempt = *count;
        *count = count.checked_add(1).context("script attempt overflow")?;
        Ok((state.phase, attempt))
    }

    fn record(&self, phase: Phase, request: &Request, status: u16) -> Result<()> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| anyhow::anyhow!("script state poisoned"))?;
        ensure!(
            state.history.len() < ATTEMPT_LIMIT,
            "script request budget exhausted"
        );
        state.history.push(Attempt {
            phase,
            account: request.account.clone(),
            operation: request.operation.clone(),
            page: request.page,
            status,
            at: Instant::now(),
        });
        Ok(())
    }
}

fn reply_status(phase: Phase, request: &Request, attempt: u16) -> u16 {
    if request.operation == "DescribeRegions" {
        return 403;
    }

    if request.operation != "DescribeInstances" || request.region != crate::fleet_e2e::REGION {
        return 200;
    }
    match (phase, request.account.as_str(), request.page, attempt) {
        (Phase::InitialRetry, FIRST, Some(1), 0) => 429,
        (Phase::InitialRetry, SECOND, Some(0), 0) => 503,
        (Phase::DeniedMissing, FIRST, Some(1), _) => 403,
        (Phase::Blocked, FIRST, Some(1), _) => 0,
        _ => 200,
    }
}

fn error_code(service: &str, status: u16) -> &'static str {
    match (service, status) {
        ("s3", 429) => "SlowDown",
        (_, 429) => "Throttling",
        (_, 503) => "ServiceUnavailable",
        (_, 403) => "AccessDenied",
        _ => "InternalError",
    }
}

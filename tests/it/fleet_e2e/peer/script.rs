use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
    time::Instant,
};

use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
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

    fn changes_first(self) -> bool {
        !matches!(self, Self::InitialRetry | Self::Unchanged)
    }

    fn omits_last(self) -> bool {
        matches!(
            self,
            Self::ChangedMissing | Self::DeniedMissing | Self::SecondMiss | Self::Blocked
        )
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Attempt {
    pub(crate) phase: Phase,
    pub(crate) account: String,
    pub(crate) path: String,
    pub(crate) page: Option<u16>,
    pub(crate) status: u16,
    pub(crate) at: Instant,
}

#[derive(Debug)]
struct State {
    phase: Phase,
    attempts: BTreeMap<(String, String, Option<u16>), u16>,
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
        let (phase, attempt) = self.begin_attempt(request)?;
        let status = reply_status(phase, request, attempt);
        self.record(phase, request, status)?;
        if status == 0 {
            return Ok(protocol::Response::Blocked {
                gate: Arc::clone(&self.gate),
                reply: None,
            });
        }
        let bytes = match status {
            200 => protocol::encode("200 OK", &body(phase, request, scenario)?, None, None)?,
            429 => failure("429 Too Many Requests", "ThrottlingException", Some(1))?,
            503 => failure(
                "503 Service Unavailable",
                "ServiceUnavailableException",
                None,
            )?,
            403 => failure("403 Forbidden", "AccessDeniedException", None)?,
            _ => anyhow::bail!("unsupported scripted status"),
        };
        if matches!(
            (
                phase,
                request.path.as_str(),
                request.account.as_str(),
                request.page
            ),
            (Phase::HoldResponse, "/items", FIRST, Some(1))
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
        let key = (request.account.clone(), request.path.clone(), request.page);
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
            path: request.path.clone(),
            page: request.page,
            status,
            at: Instant::now(),
        });
        Ok(())
    }
}

fn reply_status(phase: Phase, request: &Request, attempt: u16) -> u16 {
    if request.path == "/regions" {
        return 403;
    }
    if request.path != "/items" {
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

fn failure(status: &str, code: &str, retry_after: Option<u16>) -> Result<String> {
    protocol::encode(
        status,
        &json!({"__type":code,"message":"scripted local fixture"}),
        Some(code),
        retry_after,
    )
}

fn body(phase: Phase, request: &Request, scenario: &Scenario) -> Result<Value> {
    match request.path.as_str() {
        "/identity" => Ok(json!({"Account":request.account})),
        "/items" => {
            let mut result = protocol::page(request, scenario)?;
            if request.account == FIRST {
                change_items(phase, &mut result)?;
            }
            Ok(result)
        }
        _ => anyhow::bail!("unexpected scripted path {}", request.path),
    }
}

fn change_items(phase: Phase, result: &mut Value) -> Result<()> {
    let items = result
        .get_mut("Items")
        .and_then(Value::as_array_mut)
        .context("script item array")?;
    if phase.omits_last() {
        items.retain(|item| item.get("ItemId").and_then(Value::as_str) != Some("item-000005"));
    }
    if phase.changes_first() {
        for item in items {
            if item.get("ItemId").and_then(Value::as_str) == Some("item-000000") {
                let value = item.get_mut("Value").context("script item value")?;
                *value = Value::String(changed_value());
            }
        }
    }
    Ok(())
}

pub(crate) fn changed_value() -> String {
    format!("account={FIRST} payload=abcdefghijklmnopqrstuvwxyz0123456789 revision=1")
}

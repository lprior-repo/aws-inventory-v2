use super::{CredentialCacheOptions, CredentialError, error::Failure};
use std::sync::RwLock;
use std::time::{Duration, SystemTime};
use tokio::time::Instant;

#[derive(Clone, Copy)]
pub(super) struct Now {
    pub wall: SystemTime,
    pub monotonic: Instant,
}

impl Now {
    pub(super) fn capture() -> Self {
        Self {
            wall: SystemTime::now(),
            monotonic: Instant::now(),
        }
    }
}

pub(super) struct Cached {
    pub raw: aws_credential_types::Credentials,
    refresh_at: Instant,
    wall_refresh_at: Option<SystemTime>,
}

impl Cached {
    pub(super) fn new(
        raw: aws_credential_types::Credentials,
        now: Now,
        options: CredentialCacheOptions,
    ) -> Result<Self, CredentialError> {
        if !valid_identity(&raw) {
            return Err(CredentialError::InvalidCredentials);
        }
        let wall_refresh_at = raw
            .expiry()
            .map(|expiry| {
                expiry
                    .checked_sub(options.refresh_before_expiry)
                    .ok_or(CredentialError::Expired)
            })
            .transpose()?;
        let ttl = match wall_refresh_at {
            Some(expiry) => expiry
                .duration_since(now.wall)
                .ok()
                .filter(|ttl| !ttl.is_zero())
                .ok_or(CredentialError::Expired)?,
            None => options.non_expiring_ttl,
        }
        .min(Duration::from_secs(86_400));
        let refresh_at = now
            .monotonic
            .checked_add(ttl)
            .ok_or(CredentialError::Expired)?;
        Ok(Self {
            raw,
            refresh_at,
            wall_refresh_at,
        })
    }

    fn fresh(&self, now: &Now) -> bool {
        now.monotonic < self.refresh_at && self.wall_refresh_at.is_none_or(|at| now.wall < at)
    }
}

fn valid_identity(raw: &aws_credential_types::Credentials) -> bool {
    let id = raw.access_key_id();
    visible(id, 128)
        && id.bytes().all(|byte| byte.is_ascii_alphanumeric())
        && visible(raw.secret_access_key(), 128)
        && raw
            .session_token()
            .is_none_or(|token| visible(token, 16_384))
}

fn visible(value: &str, max: usize) -> bool {
    !value.is_empty() && value.len() <= max && value.bytes().all(|byte| byte.is_ascii_graphic())
}

#[derive(Default)]
pub(super) struct Cache {
    state: RwLock<State>,
}

#[derive(Default)]
enum State {
    #[default]
    Empty,
    Ready(Cached),
    Failed {
        failure: Failure,
        retry_at: Instant,
    },
}

impl Cache {
    pub(super) fn read<T>(
        &self,
        now: Now,
        select: impl FnOnce(&Cached) -> T,
    ) -> Result<Option<T>, CredentialError> {
        let state = self
            .state
            .read()
            .map_err(|_| CredentialError::CacheUnavailable)?;
        match &*state {
            State::Ready(value) if value.fresh(&now) => Ok(Some(select(value))),
            State::Failed { failure, retry_at } if now.monotonic < *retry_at => {
                Err(failure.error())
            }
            State::Empty | State::Ready(_) | State::Failed { .. } => Ok(None),
        }
    }

    pub(super) fn publish(
        &self,
        result: Result<Cached, CredentialError>,
        now: Now,
        backoff: Duration,
    ) -> Result<aws_credential_types::Credentials, CredentialError> {
        let mut state = self
            .state
            .write()
            .map_err(|_| CredentialError::CacheUnavailable)?;
        let error = match result {
            Ok(value) if value.fresh(&now) => {
                let raw = value.raw.clone();
                *state = State::Ready(value);
                return Ok(raw);
            }
            Ok(_) => CredentialError::Expired,
            Err(error) => error,
        };
        let retry_at = now
            .monotonic
            .checked_add(backoff)
            .ok_or(CredentialError::CacheUnavailable)?;
        *state = State::Failed {
            failure: Failure::capture(&error),
            retry_at,
        };
        Err(error)
    }
}

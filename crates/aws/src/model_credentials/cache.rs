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
    pub wire: aws_wire::sign::Credentials,
    refresh_at: Instant,
    wall_refresh_at: Option<SystemTime>,
}

impl Cached {
    pub(super) fn new(
        raw: aws_credential_types::Credentials,
        now: Now,
        options: CredentialCacheOptions,
    ) -> Result<Self, CredentialError> {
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
        let wire = aws_wire::sign::Credentials::new(
            raw.access_key_id(),
            raw.secret_access_key(),
            raw.session_token(),
        )
        .map_err(CredentialError::Wire)?;
        Ok(Self {
            raw,
            wire,
            refresh_at,
            wall_refresh_at,
        })
    }

    fn fresh(&self, now: Now) -> bool {
        now.monotonic < self.refresh_at && self.wall_refresh_at.is_none_or(|at| now.wall < at)
    }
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
            State::Ready(value) if value.fresh(now) => Ok(Some(select(value))),
            State::Failed { failure, retry_at } if now.monotonic < *retry_at => {
                Err(failure.error())
            }
            _ => Ok(None),
        }
    }

    pub(super) fn publish(
        &self,
        result: Result<Cached, CredentialError>,
        now: Now,
        backoff: Duration,
    ) -> Result<(), CredentialError> {
        let mut state = self
            .state
            .write()
            .map_err(|_| CredentialError::CacheUnavailable)?;
        match result {
            Ok(value) => {
                *state = State::Ready(value);
                Ok(())
            }
            Err(error) => {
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
    }
}

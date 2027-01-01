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

pub(super) trait Clock {
    fn sample(&self) -> Now;
}

pub(super) struct SystemClock;

impl Clock for SystemClock {
    fn sample(&self) -> Now {
        Now::capture()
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
        now: impl std::borrow::Borrow<Now>,
        options: impl std::borrow::Borrow<CredentialCacheOptions>,
    ) -> Result<Self, CredentialError> {
        let timing = now.borrow();
        let policy = options.borrow();
        if !valid_identity(&raw) {
            return Err(CredentialError::InvalidCredentials);
        }
        let wall_refresh_at = raw
            .expiry()
            .map(|expiry| {
                expiry
                    .checked_sub(policy.refresh_before_expiry)
                    .ok_or(CredentialError::Expired)
            })
            .transpose()?;
        let ttl = match wall_refresh_at {
            Some(expiry) => {
                let remaining = expiry
                    .duration_since(timing.wall)
                    .map_err(|_| CredentialError::Expired)?;
                if remaining.is_zero() {
                    return Err(CredentialError::Expired);
                }
                remaining
            }
            None => policy.non_expiring_ttl,
        }
        .min(Duration::from_secs(86_400));
        let refresh_at = timing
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
        clock: impl Clock,
        select: impl FnOnce(&Cached) -> T,
    ) -> Result<Option<T>, CredentialError> {
        let state = self
            .state
            .read()
            .map_err(|_| CredentialError::CacheUnavailable)?;
        let now = clock.sample();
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
        clock: impl Clock,
        backoff: Duration,
    ) -> Result<aws_credential_types::Credentials, CredentialError> {
        let mut state = self
            .state
            .write()
            .map_err(|_| CredentialError::CacheUnavailable)?;
        let now = clock.sample();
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

#[cfg(test)]
mod tests {
    use super::{Cache, Clock, CredentialError, Duration, Now};
    use std::cell::Cell;
    use std::sync::TryLockError;

    impl Clock for Now {
        fn sample(&self) -> Now {
            *self
        }
    }

    struct LockProbe<'a> {
        cache: &'a Cache,
        sampled: &'a Cell<bool>,
        time: Now,
    }

    impl Clock for LockProbe<'_> {
        fn sample(&self) -> Now {
            assert!(matches!(
                self.cache.state.try_write(),
                Err(TryLockError::WouldBlock)
            ));
            assert!(!self.sampled.replace(true));
            self.time
        }
    }

    #[test]
    fn cache_samples_read_and_publication_time_after_acquiring_the_lock() {
        let cache = Cache::default();
        let sampled = Cell::new(false);
        let time = Now::capture();
        let probe = || LockProbe {
            cache: &cache,
            sampled: &sampled,
            time,
        };
        assert!(matches!(
            cache.publish(Err(CredentialError::Busy), probe(), Duration::from_secs(60)),
            Err(CredentialError::Busy)
        ));
        assert!(sampled.replace(false));
        assert!(matches!(
            cache.read(probe(), |_| ()),
            Err(CredentialError::Busy)
        ));
        assert!(sampled.get());
    }
}

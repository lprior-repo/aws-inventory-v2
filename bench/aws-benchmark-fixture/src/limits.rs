use std::{future::Future, time::Duration};

use aws_sdk_sfn::error::{ProvideErrorMetadata, SdkError};
use tokio::{
    sync::Mutex,
    time::{Instant, sleep_until},
};
use tokio_util::sync::CancellationToken;

const BACKOFF_MS: [u64; 8] = [200, 400, 800, 1_600, 3_200, 6_400, 10_000, 10_000];

#[derive(Debug, thiserror::Error)]
pub(crate) enum CallError {
    #[error("stopped before sending the next request")]
    Stopped,
    #[error("request deadline is out of range")]
    Deadline,
    #[error("refusing to touch {arn}: missing matching {owner} tag")]
    Foreign { arn: String, owner: &'static str },
    #[error("{arn} is already present; rerun apply to reconcile")]
    AlreadyPresent { arn: String },
    #[error("{operation}: {code}: {detail}")]
    Aws {
        operation: &'static str,
        code: String,
        detail: String,
    },
}

impl CallError {
    pub(crate) fn is_missing(&self) -> bool {
        matches!(self, Self::Aws { code, .. } if matches!(code.as_str(),
            "ResourceNotFoundException" | "StateMachineDoesNotExist"))
    }

    pub(crate) fn is_code(&self, expected: &str) -> bool {
        matches!(self, Self::Aws { code, .. } if code == expected)
    }
}

#[derive(Clone, Copy)]
pub(crate) enum Retry {
    Read,
    SettlingTableTags,
    Write,
    TableWrite,
    LambdaConcurrency,
}

impl Retry {
    fn permits<E: ProvideErrorMetadata>(self, error: &SdkError<E>) -> bool {
        let code = error
            .as_service_error()
            .and_then(ProvideErrorMetadata::code);
        let status = error
            .raw_response()
            .map(|response| response.status().as_u16());
        if status == Some(429)
            || matches!(
                code,
                Some(
                    "Throttling"
                        | "ThrottlingException"
                        | "TooManyRequestsException"
                        | "RequestLimitExceeded"
                        | "RequestThrottled"
                        | "RequestThrottledException"
                )
            )
        {
            return true;
        }
        match self {
            Self::Read | Self::SettlingTableTags => {
                (matches!(self, Self::SettlingTableTags)
                    && code == Some("ResourceNotFoundException"))
                    || status.is_some_and(|code| (500..=599).contains(&code))
                    || matches!(
                        error,
                        SdkError::TimeoutError(_) | SdkError::DispatchFailure(_)
                    )
            }
            Self::Write => false,
            Self::TableWrite => matches!(
                code,
                Some("ResourceInUseException" | "LimitExceededException")
            ),
            Self::LambdaConcurrency => matches!(code, Some("ResourceConflictException")),
        }
    }
}

/// A request-start token bucket. Reserving the next time under the lock gives
/// waiters FIFO slots; there is no lock or spawned task across a network call.
/// Reservations are not refunded: cancellation ends the entire lifecycle.
pub(crate) struct Rate {
    spacing: Duration,
    burst_window: Duration,
    next: Mutex<Instant>,
}

impl Rate {
    pub(crate) fn new(rps: u32, burst: u32) -> Self {
        let spacing = Duration::from_nanos(1_000_000_000u64.div_ceil(u64::from(rps.max(1))));
        Self {
            spacing,
            burst_window: spacing.saturating_mul(burst.saturating_sub(1)),
            next: Mutex::new(Instant::now()),
        }
    }

    async fn reserve(&self) -> Result<Instant, CallError> {
        let mut next = self.next.lock().await;
        let now = Instant::now();
        let earliest = next
            .checked_sub(self.burst_window)
            .map_or(now, |value| value.max(now));
        // The next nominal slot stays in the future while this bucket is busy.
        *next = (*next)
            .max(now)
            .checked_add(self.spacing)
            .ok_or(CallError::Deadline)?;
        Ok(earliest)
    }
}

pub(crate) async fn pause_until(
    stop: &CancellationToken,
    deadline: Instant,
) -> Result<(), CallError> {
    tokio::select! {
        biased;
        () = stop.cancelled() => Err(CallError::Stopped),
        () = sleep_until(deadline) => Ok(()),
    }
}

pub(crate) async fn call<T, E, F>(
    stop: &CancellationToken,
    rate: Option<&Rate>,
    operation: &'static str,
    retry: Retry,
    send: impl Fn() -> F,
) -> Result<T, CallError>
where
    E: ProvideErrorMetadata + std::error::Error + 'static,
    F: Future<Output = Result<T, SdkError<E>>>,
{
    call_guarded(stop, rate, operation, retry, unguarded, send).await
}

fn unguarded() -> std::future::Ready<Result<(), CallError>> {
    std::future::ready(Ok(()))
}

/// Runs `guard` before every attempt, after pacing and immediately before `send`,
/// so a destructive request is never sent on an ownership read made before a
/// retry wait. Cancellation is checked again after the guard completes. A guard
/// error ends the call without sending and is not retried.
pub(crate) async fn call_guarded<T, E, F, G>(
    stop: &CancellationToken,
    rate: Option<&Rate>,
    operation: &'static str,
    retry: Retry,
    guard: impl Fn() -> G,
    send: impl Fn() -> F,
) -> Result<T, CallError>
where
    E: ProvideErrorMetadata + std::error::Error + 'static,
    F: Future<Output = Result<T, SdkError<E>>>,
    G: Future<Output = Result<(), CallError>>,
{
    let mut delays = BACKOFF_MS.into_iter();
    loop {
        if stop.is_cancelled() {
            return Err(CallError::Stopped);
        }
        if let Some(rate) = rate {
            pause_until(stop, rate.reserve().await?).await?;
        }
        guard().await?;
        if stop.is_cancelled() {
            return Err(CallError::Stopped);
        }
        match send().await {
            Ok(output) => return Ok(output),
            Err(error) => match delays.next().filter(|_| retry.permits(&error)) {
                Some(ms) => {
                    let delay = Duration::from_millis(fastrand::u64(ms.div_ceil(2)..=ms));
                    let deadline = Instant::now()
                        .checked_add(delay)
                        .ok_or(CallError::Deadline)?;
                    pause_until(stop, deadline).await?;
                }
                None => return Err(call_error(operation, &error)),
            },
        }
    }
}

fn call_error<E: ProvideErrorMetadata + std::error::Error + 'static>(
    operation: &'static str,
    error: &SdkError<E>,
) -> CallError {
    let service = error.as_service_error();
    let code = service
        .and_then(ProvideErrorMetadata::code)
        .map_or("SDK error", |value| value);
    let detail = service.and_then(ProvideErrorMetadata::message).map_or_else(
        || std::error::Error::source(error).map_or_else(|| error.to_string(), ToString::to_string),
        ToOwned::to_owned,
    );
    CallError::Aws {
        operation,
        code: code.to_owned(),
        detail,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};

    #[derive(Debug)]
    struct TestAwsError;

    impl std::fmt::Display for TestAwsError {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("test AWS error")
        }
    }

    impl std::error::Error for TestAwsError {}

    impl ProvideErrorMetadata for TestAwsError {
        fn meta(&self) -> &aws_smithy_types::error::ErrorMetadata {
            &aws_smithy_types::error::metadata::EMPTY_ERROR_METADATA
        }
    }

    #[tokio::test(start_paused = true)]
    async fn burst_rate_and_cancellation() -> anyhow::Result<()> {
        let rate = Rate::new(1, 3);
        let start = Instant::now();
        let deadlines = futures_util::future::try_join_all((0..5).map(|_| rate.reserve())).await?;
        assert_eq!(
            deadlines,
            [
                start,
                start,
                start,
                start
                    .checked_add(Duration::from_secs(1))
                    .ok_or(CallError::Deadline)?,
                start
                    .checked_add(Duration::from_secs(2))
                    .ok_or(CallError::Deadline)?,
            ]
        );
        let stop = CancellationToken::new();
        stop.cancel();
        assert!(matches!(
            pause_until(&stop, rate.reserve().await?).await,
            Err(CallError::Stopped)
        ));
        assert_eq!(Instant::now(), start);
        Ok(())
    }

    #[tokio::test]
    async fn cancellation_during_successful_guard_prevents_send() {
        let stop = CancellationToken::new();
        let guard_stop = stop.clone();
        let sent = AtomicBool::new(false);

        let result = call_guarded::<(), TestAwsError, _, _>(
            &stop,
            None,
            "DeleteStateMachine",
            Retry::Write,
            move || {
                let stop = guard_stop.clone();
                async move {
                    tokio::task::yield_now().await;
                    stop.cancel();
                    Ok(())
                }
            },
            || {
                sent.store(true, Ordering::SeqCst);
                async { Ok(()) }
            },
        )
        .await;

        assert!(matches!(result, Err(CallError::Stopped)));
        assert!(!sent.load(Ordering::SeqCst));
    }
}

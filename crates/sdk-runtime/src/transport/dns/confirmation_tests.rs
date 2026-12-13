use super::*;

const NEGATIVE: &str = "Name or service not known";

#[derive(Clone)]
struct NegativeFirst {
    inner: ControlledResolver,
    second_error: Option<&'static str>,
}

impl Service<Name> for NegativeFirst {
    type Response = Vec<SocketAddr>;
    type Error = io::Error;
    type Future = <ControlledResolver as Service<Name>>::Future;

    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        self.inner.poll_ready(cx)
    }

    fn call(&mut self, name: Name) -> Self::Future {
        let planned = match self.inner.calls() {
            0 => Some(NEGATIVE),
            1 => self.second_error,
            _ => None,
        };
        let request = self.inner.call(name);
        Box::pin(async move {
            let response = request.await?;
            if let Some(message) = planned {
                return Err(io::Error::other(message));
            }
            Ok(response)
        })
    }
}

#[tokio::test]
async fn overlapping_callers_share_confirmation_and_get_all_recovered_addresses() -> TestResult {
    let inner = ControlledResolver::new(false);
    let mut resolver = SharedResolver::new(NegativeFirst {
        inner: inner.clone(),
        second_error: None,
    });
    let name: Name = "service.example.test".parse()?;
    inner.release.add_permits(1);
    let mut first = resolver.call(name.clone());
    check(futures_util::poll!(&mut first).is_pending(), true)?;
    check(inner.calls(), 2)?;
    let mut second = resolver.clone().call(name.clone());
    check(futures_util::poll!(&mut second).is_pending(), true)?;
    check(inner.calls(), 2)?;
    inner.release.add_permits(1);
    for response in [first, second] {
        check(
            timeout(DEADLINE, response).await??.collect::<Vec<_>>(),
            addresses(),
        )?;
    }
    inner.release.add_permits(1);
    check(timeout(DEADLINE, resolver.call(name)).await??.count(), 2)?;
    check(inner.calls(), 3)
}

#[tokio::test]
async fn second_result_decides_absence_and_no_third_lookup_is_started() -> TestResult {
    for (message, absent) in [
        (NEGATIVE, true),
        ("temporary failure in name resolution", false),
    ] {
        let inner = ControlledResolver::new(false);
        let mut resolver = SharedResolver::new(NegativeFirst {
            inner: inner.clone(),
            second_error: Some(message),
        });
        inner.release.add_permits(3);
        let error = timeout(DEADLINE, resolver.call("service.example.test".parse()?))
            .await?
            .err()
            .ok_or("missing second DNS failure")?;
        check(error.to_string(), message)?;
        check(crate::error::is_name_resolution_error(&error), absent)?;
        check(inner.calls(), 2)?;
    }
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn pending_confirmation_keeps_original_dns_deadline() -> TestResult {
    use crate::transport::deadline::{Phase, connect};
    let inner = ControlledResolver::new(false);
    let mut resolver = SharedResolver::new(NegativeFirst {
        inner: inner.clone(),
        second_error: None,
    });
    let begin = tokio::time::Instant::now();
    let request = connect(DEADLINE, resolver.call("service.example.test".parse()?));
    let release = async {
        tokio::time::sleep(Duration::from_secs(1)).await;
        inner.release.add_permits(1);
    };
    let (result, ()) = tokio::join!(request, release);
    check(result.err(), Some(Phase::Dns))?;
    check(begin.elapsed(), DEADLINE)?;
    check(inner.calls(), 2)
}

#[tokio::test(start_paused = true)]
async fn dual_stack_negative_confirmation_waits_once_and_shares_the_recovered_result() -> TestResult
{
    use crate::transport::deadline::connect;
    let inner = ControlledResolver::new(false);
    let mut resolver = SharedResolver::new(NegativeFirst {
        inner: inner.clone(),
        second_error: None,
    });
    let name: Name = "example.us-east-1.api.aws".parse()?;
    inner.release.add_permits(2);
    let start = tokio::time::Instant::now();
    let first = resolver.call(name.clone());
    let second = resolver.call(name);
    let budget = Duration::from_secs(25);
    let (a, b) = tokio::join!(connect(budget, first), connect(budget, second));
    for response in [a, b] {
        check(response??.collect::<Vec<_>>(), addresses())?;
    }
    check(inner.calls(), 2)?;
    check(start.elapsed(), Duration::from_millis(5250))
}

#[tokio::test(start_paused = true)]
async fn dual_stack_first_success_and_short_deadline_never_wait() -> TestResult {
    use crate::transport::deadline::connect;
    let start = tokio::time::Instant::now();
    let name: Name = "example.us-east-1.api.aws".parse()?;
    let inner = ControlledResolver::new(false);
    inner.release.add_permits(1);
    let ok = SharedResolver::new(inner.clone()).call(name.clone());
    check(connect(Duration::from_secs(25), ok).await??.count(), 2)?;
    check(inner.calls(), 1)?;
    let inner = ControlledResolver::new(false);
    inner.release.add_permits(2);
    let lookup = SharedResolver::new(NegativeFirst {
        inner: inner.clone(),
        second_error: None,
    })
    .call(name);
    check(connect(Duration::from_secs(3), lookup).await??.count(), 2)?;
    check(inner.calls(), 2)?;
    check(start.elapsed(), Duration::ZERO)
}

#[tokio::test(start_paused = true)]
async fn replacing_a_cancelled_initializer_keeps_the_first_recovery_instant() -> TestResult {
    use crate::transport::deadline::connect;
    let inner = ControlledResolver::new(false);
    let mut resolver = SharedResolver::new(NegativeFirst {
        inner: inner.clone(),
        second_error: Some(NEGATIVE),
    });
    let name: Name = "example.us-east-1.api.aws".parse()?;
    inner.release.add_permits(3);
    let budget = Duration::from_secs(25);
    let start = tokio::time::Instant::now();
    let mut first = Box::pin(connect(budget, resolver.call(name.clone())));
    check(futures_util::poll!(&mut first).is_pending(), true)?;
    check(inner.calls(), 1)?;
    tokio::time::advance(Duration::from_secs(2)).await;
    let mut follower = Box::pin(connect(budget, resolver.call(name)));
    check(futures_util::poll!(&mut follower).is_pending(), true)?;
    check(inner.calls(), 1)?;
    drop(first);
    check(follower.await??.collect::<Vec<_>>(), addresses())?;
    check(inner.calls(), 3)?;
    check(start.elapsed(), Duration::from_millis(5250))
}

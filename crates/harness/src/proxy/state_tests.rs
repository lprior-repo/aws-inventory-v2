use super::{Bucket, RatePolicy, ValidatedConfig};
use crate::proxy::ProxyError;
use std::{num::NonZeroU32, time::Duration};
use tokio::time::Instant;

#[tokio::test(start_paused = true)]
async fn stale_instant_cannot_rewind_bucket_or_mint_another_refill() -> Result<(), ProxyError> {
    let start = Instant::now();
    let later = start
        .checked_add(Duration::from_secs(1))
        .ok_or(ProxyError::Timeout)?;
    let rate = NonZeroU32::MIN;
    let mut bucket = Bucket::new(RatePolicy::Limited(rate), start)?;
    assert!(bucket.admit(rate, start)?);
    assert!(bucket.admit(rate, later)?);
    assert!(!bucket.admit(rate, start)?);
    assert_eq!(bucket.updated, later);
    assert!(!bucket.admit(rate, later)?);
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn independent_front_states_share_quota_refill_and_rate_configuration()
-> Result<(), ProxyError> {
    let admission = crate::proxy::SharedAdmission::new();
    let rate = NonZeroU32::new(2).ok_or(ProxyError::Timeout)?;
    let east_config = config(rate.get(), admission.clone())?;
    let west_config = config(rate.get(), admission.clone())?;
    let east = super::Shared::new(&east_config)?;
    let west = super::Shared::new(&west_config)?;
    let now = Instant::now();
    let scope = crate::proxy::Scope::Unsigned;
    assert_eq!(east.decide_at(&east_config, &scope, now)?.1.fault, None);
    assert_eq!(west.decide_at(&west_config, &scope, now)?.1.fault, None);
    assert_eq!(
        east.decide_at(&east_config, &scope, now)?.1.fault,
        Some(crate::proxy::Fault::Throttle),
    );
    let later = now
        .checked_add(Duration::from_millis(500))
        .ok_or(ProxyError::Timeout)?;
    assert_eq!(west.decide_at(&west_config, &scope, later)?.1.fault, None);
    drop(east);
    assert_eq!(
        west.decide_at(&west_config, &scope, later)?.1.fault,
        Some(crate::proxy::Fault::Throttle),
    );
    assert_eq!(west.snapshot()?.counters.rate_limited, 1);
    let mismatched = config(3, admission)?;
    assert!(matches!(
        super::Shared::new(&mismatched),
        Err(ProxyError::Configuration("shared admission rate mismatch")),
    ));
    let unused_local_bucket =
        crate::proxy::Config::new("http://127.0.0.1:1", 7).with_shared_rate_limit(2);
    let resolved_unused_local_bucket = ValidatedConfig::freeze(unused_local_bucket)?;
    let shared_rate = super::Shared::new(&resolved_unused_local_bucket)?;
    assert!(shared_rate.has_local_bucket()?);
    let shared_only = crate::proxy::Config::new("http://127.0.0.1:1", 7)
        .with_shared_rate_limit(2)
        .with_shared_admission(crate::proxy::SharedAdmission::new());
    let resolved_shared_only = ValidatedConfig::freeze(shared_only)?;
    let shared_state = super::Shared::new(&resolved_shared_only)?;
    assert!(!shared_state.has_local_bucket()?);
    Ok(())
}

fn config(
    rate: u32,
    admission: crate::proxy::SharedAdmission,
) -> Result<ValidatedConfig, ProxyError> {
    let config = crate::proxy::Config::new("http://127.0.0.1:1", 7)
        .with_shared_rate_limit(rate)
        .with_shared_admission(admission);
    config.validate()?;
    ValidatedConfig::freeze(config)
}

use std::time::Duration;

use super::{Options, OptionsSpec};
use crate::Error;

fn base() -> OptionsSpec {
    OptionsSpec {
        queue_capacity: 64,
        retained_jobs: 512,
        max_attempts: 3,
        report_bytes: 67_108_864,
        connections: 4,
        clients: 32,
        request_timeout_ms: 10_000,
        database_timeout_ms: 5_000,
        lease_ms: 60_000,
        poll_ms: 100,
        queue_poll_ms: 1_000,
    }
}

fn extreme_spec() -> OptionsSpec {
    OptionsSpec {
        queue_capacity: 4_096,
        retained_jobs: 65_536,
        max_attempts: 10,
        report_bytes: 134_217_728,
        connections: 16,
        clients: 256,
        request_timeout_ms: 60_000,
        database_timeout_ms: 10_000,
        lease_ms: 300_000,
        poll_ms: 10_000,
        queue_poll_ms: 60_000,
    }
}

fn accepted(spec: &OptionsSpec) -> Result<(), Box<dyn std::error::Error>> {
    let options = Options::new(*spec)?;
    assert_eq!(
        serde_json::to_value(options.spec())?,
        serde_json::to_value(spec)?
    );
    Ok(())
}

fn rejected(spec: &OptionsSpec) {
    assert!(
        matches!(Options::new(*spec), Err(error @ Error::Invalid("control limits")) if error.code()=="invalid_request"),
        "{spec:?}"
    );
}

#[test]
fn capacity_declared_bounds_are_inclusive_at_min_and_max() -> Result<(), Box<dyn std::error::Error>>
{
    for spec in [
        OptionsSpec {
            queue_capacity: 1,
            ..base()
        },
        OptionsSpec {
            queue_capacity: 4_096,
            retained_jobs: 65_536,
            ..base()
        },
        OptionsSpec {
            queue_capacity: 1,
            retained_jobs: 2,
            ..base()
        },
        OptionsSpec {
            retained_jobs: 65_536,
            ..base()
        },
        OptionsSpec {
            max_attempts: 1,
            ..base()
        },
        OptionsSpec {
            max_attempts: 10,
            ..base()
        },
        OptionsSpec {
            report_bytes: 1_024,
            ..base()
        },
        OptionsSpec {
            report_bytes: 134_217_728,
            ..base()
        },
        OptionsSpec {
            connections: 2,
            ..base()
        },
        OptionsSpec {
            connections: 16,
            ..base()
        },
        OptionsSpec {
            clients: 1,
            ..base()
        },
        OptionsSpec {
            clients: 256,
            ..base()
        },
    ] {
        accepted(&spec)?;
    }
    Ok(())
}

#[test]
fn timing_declared_bounds_are_inclusive_at_min_and_max() -> Result<(), Box<dyn std::error::Error>> {
    for spec in [
        OptionsSpec {
            request_timeout_ms: 100,
            ..base()
        },
        OptionsSpec {
            request_timeout_ms: 60_000,
            ..base()
        },
        OptionsSpec {
            database_timeout_ms: 100,
            ..base()
        },
        OptionsSpec {
            database_timeout_ms: 10_000,
            ..base()
        },
        OptionsSpec {
            lease_ms: 5_000,
            database_timeout_ms: 100,
            poll_ms: 10,
            ..base()
        },
        OptionsSpec {
            lease_ms: 300_000,
            ..base()
        },
        OptionsSpec {
            poll_ms: 10,
            ..base()
        },
        OptionsSpec {
            poll_ms: 10_000,
            ..base()
        },
        OptionsSpec {
            queue_poll_ms: 100,
            ..base()
        },
        OptionsSpec {
            queue_poll_ms: 60_000,
            ..base()
        },
    ] {
        accepted(&spec)?;
    }
    Ok(())
}

#[test]
fn capacity_out_of_bounds_values_are_rejected() {
    for spec in [
        OptionsSpec {
            queue_capacity: 0,
            ..base()
        },
        OptionsSpec {
            queue_capacity: 4_097,
            retained_jobs: 4_098,
            ..base()
        },
        OptionsSpec {
            retained_jobs: 1,
            queue_capacity: 1,
            ..base()
        },
        OptionsSpec {
            retained_jobs: 65_537,
            ..base()
        },
        OptionsSpec {
            max_attempts: 0,
            ..base()
        },
        OptionsSpec {
            max_attempts: 11,
            ..base()
        },
        OptionsSpec {
            report_bytes: 1_023,
            ..base()
        },
        OptionsSpec {
            report_bytes: 134_217_729,
            ..base()
        },
        OptionsSpec {
            connections: 1,
            ..base()
        },
        OptionsSpec {
            connections: 17,
            ..base()
        },
        OptionsSpec {
            clients: 0,
            ..base()
        },
        OptionsSpec {
            clients: 257,
            ..base()
        },
    ] {
        rejected(&spec);
    }
}

#[test]
fn timing_out_of_bounds_values_are_rejected() {
    for spec in [
        OptionsSpec {
            request_timeout_ms: 99,
            ..base()
        },
        OptionsSpec {
            request_timeout_ms: 60_001,
            ..base()
        },
        OptionsSpec {
            database_timeout_ms: 99,
            ..base()
        },
        OptionsSpec {
            database_timeout_ms: 10_001,
            ..base()
        },
        OptionsSpec {
            lease_ms: 4_999,
            database_timeout_ms: 100,
            ..base()
        },
        OptionsSpec {
            lease_ms: 300_001,
            ..base()
        },
        OptionsSpec {
            poll_ms: 9,
            ..base()
        },
        OptionsSpec {
            poll_ms: 10_001,
            ..base()
        },
        OptionsSpec {
            queue_poll_ms: 99,
            ..base()
        },
        OptionsSpec {
            queue_poll_ms: 60_001,
            ..base()
        },
    ] {
        rejected(&spec);
    }
}

#[test]
fn cross_field_coupling_boundaries_are_enforced() -> Result<(), Box<dyn std::error::Error>> {
    for retained_jobs in [63, 64] {
        rejected(&OptionsSpec {
            retained_jobs,
            ..base()
        });
    }
    accepted(&OptionsSpec {
        retained_jobs: 65,
        ..base()
    })?;
    for (database_timeout_ms, poll_ms) in [(10_000, 100), (5_000, 10_000), (10_000, 10_000)] {
        let boundary = OptionsSpec {
            database_timeout_ms,
            poll_ms,
            lease_ms: 30_000,
            ..base()
        };
        rejected(&boundary);
        rejected(&OptionsSpec {
            lease_ms: 29_999,
            ..boundary
        });
        accepted(&OptionsSpec {
            lease_ms: 30_001,
            ..boundary
        })?;
    }
    Ok(())
}

#[test]
fn default_and_extreme_specs_convert_to_exact_durations() -> Result<(), Box<dyn std::error::Error>>
{
    let defaults = Options::new(OptionsSpec::default())?;
    assert_eq!(defaults.request_timeout(), Duration::from_millis(10_000));
    assert_eq!(defaults.heartbeat_interval(), Duration::from_millis(20_000));
    assert_eq!(defaults.poll_interval(), Duration::from_millis(100));
    assert_eq!(defaults.queue_poll_interval(), Duration::from_millis(1_000));
    let extremes = Options::new(extreme_spec())?;
    assert_eq!(extremes.request_timeout(), Duration::from_secs(60));
    assert_eq!(extremes.heartbeat_interval(), Duration::from_secs(100));
    assert_eq!(extremes.poll_interval(), Duration::from_secs(10));
    assert_eq!(extremes.queue_poll_interval(), Duration::from_secs(60));
    let truncated = Options::new(OptionsSpec {
        lease_ms: 5_000,
        database_timeout_ms: 100,
        poll_ms: 10,
        ..base()
    })?;
    assert_eq!(truncated.heartbeat_interval(), Duration::from_millis(1_666));
    assert_ne!(truncated.heartbeat_interval(), Duration::from_millis(1_667));
    Ok(())
}

#[test]
fn serde_roundtrip_defaults_and_strict_schema() -> Result<(), Box<dyn std::error::Error>> {
    let empty: OptionsSpec = serde_json::from_str("{}")?;
    assert_eq!(
        serde_json::to_string(&empty)?,
        serde_json::to_string(&base())?
    );
    let partial: OptionsSpec = serde_json::from_str(r#"{"max_attempts":7}"#)?;
    assert_eq!(partial.max_attempts, 7);
    assert_eq!(partial.queue_capacity, 64);
    assert!(serde_json::from_str::<OptionsSpec>(r#"{"max_attempts":7,"nonsense":1}"#).is_err());
    let spec = extreme_spec();
    let encoded = serde_json::to_string(&spec)?;
    let decoded: OptionsSpec = serde_json::from_str(&encoded)?;
    let options = Options::new(decoded)?;
    assert_eq!(encoded, serde_json::to_string(&options.spec())?);
    Ok(())
}

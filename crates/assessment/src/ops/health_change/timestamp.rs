use inventory_core::inventory::EpochMillis;

use super::super::instant::InstantError;
pub(super) use super::decision::ChangeMetadata;
use super::decision::{
    ParsedChange, TimestampRejection, WireError, interval_is_ordered, retain_wire_results,
};

#[cfg(kani)]
mod verification;

type Retention<A, S, R, T> =
    Result<ParsedChange<A, S, R, T, EpochMillis>, TimestampRejection<InstantError>>;

pub(super) fn retain_wire_timestamps<A, S, R, T>(
    metadata: ChangeMetadata<A, S, R, T>,
    start: &str,
    end: Option<&str>,
) -> Retention<A, S, R, T> {
    let change = retain_wire_results(metadata, &(start.as_bytes(), end.map(str::as_bytes)))
        .map_err(wire_rejection)?;
    let resolved_start = epoch_millis(change.start).map_err(TimestampRejection::InvalidStart)?;
    let next_end = change
        .end
        .map(epoch_millis)
        .transpose()
        .map_err(TimestampRejection::InvalidEnd)?;
    Ok(ParsedChange {
        arn: change.arn,
        source: change.source,
        status: change.status,
        region: change.region,
        targets: change.targets,
        start: resolved_start,
        end: next_end,
    })
}

pub(super) fn retain_typed_timestamps<A, S, R, T>(
    metadata: ChangeMetadata<A, S, R, T>,
    start: EpochMillis,
    end: Option<EpochMillis>,
) -> Retention<A, S, R, T> {
    let ChangeMetadata {
        arn,
        source,
        status,
        region,
        targets,
    } = metadata;
    if let Some(present_end) = end
        && !interval_is_ordered(start.value(), present_end.value())
    {
        return Err(TimestampRejection::ReversedInterval);
    }
    Ok(ParsedChange {
        arn,
        source,
        status,
        region,
        targets,
        start,
        end,
    })
}

fn epoch_millis(millis: i64) -> Result<EpochMillis, InstantError> {
    EpochMillis::new(millis).map_err(|_| InstantError::BeforeEpoch)
}

fn wire_rejection(rejection: TimestampRejection<WireError>) -> TimestampRejection<InstantError> {
    match rejection {
        TimestampRejection::InvalidStart(error) => {
            TimestampRejection::InvalidStart(instant_error(error))
        }
        TimestampRejection::InvalidEnd(error) => {
            TimestampRejection::InvalidEnd(instant_error(error))
        }
        TimestampRejection::ReversedInterval => TimestampRejection::ReversedInterval,
    }
}

fn instant_error(error: WireError) -> InstantError {
    match error {
        WireError::Invalid => InstantError::Invalid,
        WireError::TooLong => InstantError::TooLong,
        WireError::Precision => InstantError::Precision,
        WireError::BeforeEpoch => InstantError::BeforeEpoch,
        WireError::OutOfRange => InstantError::OutOfRange,
    }
}

#[cfg(test)]
mod tests {
    use super::super::HealthEventStatus;
    use super::{ChangeMetadata, InstantError, TimestampRejection, retain_wire_timestamps};

    fn retained_start(wire: &str) -> Result<i64, TimestampRejection<InstantError>> {
        retain_wire_timestamps(
            ChangeMetadata {
                arn: (),
                source: (),
                status: (),
                region: (),
                targets: (),
            },
            wire,
            None,
        )
        .map(|change| change.start.value())
    }

    #[test]
    fn both_formats_produce_exact_utc_milliseconds() {
        for (wire, millis) in [
            ("Thu, 27 Aug 2026 13:19:03 GMT", 1_787_836_743_000),
            ("2026-08-27T15:19:03.125+02:00", 1_787_836_743_125),
            ("Tue, 29 Feb 2000 00:00:00 GMT", 951_782_400_000),
            ("Fri, 3 Jun 2022 05:01:10 GMT", 1_654_232_470_000),
            ("Fri, 03 Jun 2022 05:01:10 GMT", 1_654_232_470_000),
            ("Thu, 01 Jan 1970 00:00:00 GMT", 0),
            ("Thu, 1 Jan 1970 00:00:00 GMT", 0),
            ("1969-12-31t23:30:00.00100-00:30", 1),
            ("1970-01-01T00:30:00.010+00:30", 10),
            ("1970-01-01t00:00:00.1z", 100),
            ("2000-03-01T00:00:00Z", 951_868_800_000),
            ("9999-12-31T23:59:59.999Z", 253_402_300_799_999),
        ] {
            assert_eq!(retained_start(wire), Ok(millis), "{wire}");
        }
        for wire in [
            "1900-02-28T00:00:00Z",
            "Sat, 01 Jan 0000 00:00:00 GMT",
            "Wed, 31 Dec 1969 23:59:59 GMT",
            "1970-01-01T00:00:00.999+00:01",
        ] {
            assert_eq!(
                retained_start(wire),
                Err(TimestampRejection::InvalidStart(InstantError::BeforeEpoch)),
                "{wire}"
            );
        }
    }

    #[test]
    fn typed_retention_keeps_unknown_status_and_normalized_interval() {
        let change = retain_wire_timestamps(
            ChangeMetadata {
                arn: "event",
                source: "source",
                status: HealthEventStatus::Unknown,
                region: "region",
                targets: None::<()>,
            },
            "1969-12-31T23:30:00-00:30",
            Some("1970-01-01T00:30:00.001+00:30"),
        )
        .expect("both endpoints normalize at or after the epoch");
        assert_eq!(change.arn, "event");
        assert_eq!(change.source, "source");
        assert_eq!(change.status, HealthEventStatus::Unknown);
        assert_eq!(change.region, "region");
        assert_eq!(change.targets, None);
        assert_eq!(change.start.value(), 0);
        assert_eq!(change.end.map(|end| end.value()), Some(1));
    }

    #[test]
    fn parse_error_evidence_survives_field_attribution() {
        let valid = "1970-01-01T00:00:00Z";
        let submillisecond = "1970-01-01T00:00:00.0001Z";
        for (start, end, expected) in [
            (
                "Wed, 31 Dec 1969 23:59:59 GMT",
                "",
                TimestampRejection::InvalidStart(InstantError::BeforeEpoch),
            ),
            (
                valid,
                submillisecond,
                TimestampRejection::InvalidEnd(InstantError::Precision),
            ),
            (
                valid,
                "",
                TimestampRejection::InvalidEnd(InstantError::Invalid),
            ),
            (
                valid,
                "1970-01-01T00:00:00.999+00:01",
                TimestampRejection::InvalidEnd(InstantError::BeforeEpoch),
            ),
        ] {
            assert_eq!(
                retain_wire_timestamps(
                    ChangeMetadata {
                        arn: (),
                        source: (),
                        status: (),
                        region: (),
                        targets: (),
                    },
                    start,
                    Some(end),
                ),
                Err(expected)
            );
        }
    }

    #[test]
    fn rfc3339_rejects_invalid_components_before_evaluating_precision() {
        for wire in [
            "1900-02-29T00:00:00.0001Z",
            "2031-02-30T12:00:00Z",
            "1970-01-01T00:00:00.0001+24:00",
            "1970-01-01T00:00:00.0001+00:60",
            "2016-12-31T23:59:60.0001Z",
            "1970-01-01T00:00:00.0001éZ",
        ] {
            assert_eq!(
                retained_start(wire),
                Err(TimestampRejection::InvalidStart(InstantError::Invalid)),
                "{wire}"
            );
        }
    }

    #[test]
    fn rfc3339_admits_at_most_256_bytes_without_truncating_precision() {
        let mut wire = String::from("1970-01-01T00:00:00.001");
        wire.extend(std::iter::repeat_n('0', 232));
        wire.push('Z');
        assert_eq!(wire.len(), 256);
        assert_eq!(retained_start(&wire), Ok(1));
        assert_eq!(wire.pop(), Some('Z'));
        wire.push_str("0Z");
        assert_eq!(
            retained_start(&wire),
            Err(TimestampRejection::InvalidStart(InstantError::TooLong))
        );
        assert_eq!(wire.pop(), Some('Z'));
        assert_eq!(wire.pop(), Some('0'));
        assert_eq!(wire.pop(), Some('0'));
        wire.push_str("1Z");
        assert_eq!(
            retained_start(&wire),
            Err(TimestampRejection::InvalidStart(InstantError::Precision))
        );
    }

    #[test]
    fn eventbridge_rejects_invalid_dates_and_noncanonical_forms() {
        for wire in [
            "Fri, 27 Aug 2026 13:19:03 GMT",
            "Thu, 31 Apr 2026 13:19:03 GMT",
            "Thu, 29 Feb 2026 13:19:03 GMT",
            "Thu, 27 Aug 2026 24:19:03 GMT",
            "Sat, 31 Dec 2016 23:59:60 GMT",
            "Thu, 27 Aug 2026 13:19:03 UTC",
            "Thu, 27 Aug 2026 13:19:03 +0000",
            "Thu, 27 Aug 2026 13:19:03.000 GMT",
            "Thu, 27 Aug 2026 13:19:03 GMT ",
            "thu, 27 Aug 2026 13:19:03 GMT",
            "Thu, 27 aug 2026 13:19:03 GMT",
            "Thu,  1 Jan 1970 00:00:00 GMT",
            "Fri, 003 Jun 2022 05:01:10 GMT",
            "Thu, 3 Jun 2022 05:01:10 GMT",
            "Thu, 01 Jan +970 00:00:00 GMT",
        ] {
            assert_eq!(
                retained_start(wire),
                Err(TimestampRejection::InvalidStart(InstantError::Invalid)),
                "{wire}"
            );
        }
    }
}

use super::{
    ChangeMetadata, InstantError, TimestampRejection, epoch_millis, retain_wire_timestamps,
};

#[kani::proof]
fn epoch_constructor_preserves_every_admitted_millisecond() {
    let millis: i64 = kani::any();
    let result = epoch_millis(millis).map(|epoch| epoch.value());
    let expected = if millis < 0 {
        Err(InstantError::BeforeEpoch)
    } else {
        Ok(millis)
    };
    assert_eq!(result, expected);
    kani::cover!(millis == i64::MIN && result.is_err());
    kani::cover!(millis == 0 && result == Ok(0));
    kani::cover!(millis == i64::MAX && result == Ok(i64::MAX));
}

#[kani::proof]
#[kani::unwind(128)]
fn wire_february_dates_preserve_millis_or_reject_the_original_field() {
    const EPOCH: &str = "1970-01-01T00:00:00Z";
    const MILLIS_PER_DAY: i64 = 86_400_000;

    let leap_year: bool = kani::any();
    let day = 28 + (kani::any::<u8>() & 3);
    let is_end: bool = kani::any();
    let mut wire = *b"1970-02-28T00:00:00Z";
    let [_, _, _, year, _, _, _, _, tens, ones, ..] = &mut wire;
    *year = if leap_year { b'2' } else { b'0' };
    *tens = b'0' + day / 10;
    *ones = b'0' + day % 10;
    let wire = core::str::from_utf8(&wire).expect("decimal substitutions are ASCII");
    let (start, end) = if is_end {
        (EPOCH, Some(wire))
    } else {
        (wire, None)
    };
    let actual = retain_wire_timestamps(
        ChangeMetadata {
            arn: (),
            source: (),
            status: (),
            region: (),
            targets: None::<()>,
        },
        start,
        end,
    )
    .map(|change| (change.start.value(), change.end.map(|end| end.value())));
    let expected = if day == 28 || (leap_year && day == 29) {
        let prior_years = if leap_year { 730 } else { 0 };
        let days = prior_years + 31 + i64::from(day) - 1;
        let millis = days * MILLIS_PER_DAY;
        if is_end {
            Ok((0, Some(millis)))
        } else {
            Ok((millis, None))
        }
    } else if is_end {
        Err(TimestampRejection::InvalidEnd(InstantError::Invalid))
    } else {
        Err(TimestampRejection::InvalidStart(InstantError::Invalid))
    };
    assert_eq!(actual, expected);
    kani::cover!(day == 28 && !leap_year && !is_end && actual.is_ok());
    kani::cover!(day == 29 && leap_year && is_end && actual.is_ok());
    kani::cover!(day == 29 && !leap_year && !is_end && actual.is_err());
    kani::cover!(day == 30 && leap_year && is_end && actual.is_err());
}

#[kani::proof]
#[kani::unwind(128)]
fn mixed_wire_formats_retain_exact_utc_values_and_metadata() {
    const GMT: &str = "Thu, 27 Aug 2026 13:19:03 GMT";
    const GMT_MILLIS: i64 = 1_787_836_743_000;

    let positive_offset: bool = kani::any();
    let fraction = kani::any::<u8>() & 3;
    let arn: u8 = kani::any();
    let source: u8 = kani::any();
    let status: u8 = kani::any();
    let region: u8 = kani::any();
    let targets: Option<u8> = kani::any();
    let mut wire = if positive_offset {
        *b"2026-08-27T15:19:03.000+02:00"
    } else {
        *b"2026-08-27T11:19:03.000-02:00"
    };
    let [.., ones, _, _, _, _, _, _] = &mut wire;
    *ones = b'0' + fraction;
    let wire = core::str::from_utf8(&wire).expect("decimal substitution is ASCII");
    let actual = retain_wire_timestamps(
        ChangeMetadata {
            arn,
            source,
            status,
            region,
            targets,
        },
        GMT,
        Some(wire),
    )
    .map(|change| {
        (
            (
                change.arn,
                change.source,
                change.status,
                change.region,
                change.targets,
            ),
            (change.start.value(), change.end.map(|end| end.value())),
        )
    });
    assert_eq!(
        actual,
        Ok((
            (arn, source, status, region, targets),
            (GMT_MILLIS, Some(GMT_MILLIS + i64::from(fraction))),
        ))
    );
    kani::cover!(positive_offset && fraction == 0 && targets.is_none() && actual.is_ok());
    kani::cover!(!positive_offset && fraction == 1 && targets.is_none() && actual.is_ok());
    kani::cover!(fraction == 3 && targets.is_some() && actual.is_ok());
}

use super::*;
use proptest::{prelude::*, test_runner::TestCaseError};

#[test]
fn parsed_certificate_expiry_flows_through_calendar_consumer() -> Result<(), String> {
    let first =
        certificate_expiry::parse_certificate_expiry(evidence(Some("2031-04-05T12:00:00.125Z")))
            .expect("valid certificate evidence");
    let calendar = build_calendar_entries(&[], &[], std::slice::from_ref(&first), &[])
        .expect("valid expiry calendar");

    check_eq!(calendar.dated().len(), 1);
    check!(calendar.undated().is_empty());
    check!(calendar.rejected().is_empty());
    let entry = match calendar.dated().first() {
        Some(entry) => entry,
        None => return Err(String::from("calendar omitted parsed certificate expiry")),
    };
    check_eq!(entry.source_id, "acm:certificate:cert-1");
    check_eq!(entry.date.to_calendar_date(), (2031, time::Month::April, 5));
    check_eq!(
        entry.instant.map(EpochMillis::value),
        Some(1_933_156_800_125)
    );
    check_eq!(&entry.kind, &CalendarSignalKind::CertificateExpiry);
    match &entry.target {
        CalendarTarget::Certificate(certificate_id) => {
            check_eq!(*certificate_id, "cert-1");
        }
        _ => return Err(String::from("calendar changed parsed certificate target")),
    }

    let repeated =
        certificate_expiry::parse_certificate_expiry(evidence(Some("2031-04-05T12:00:00.125Z")))
            .expect("repeated certificate evidence");
    let repeated_calendar = build_calendar_entries(&[], &[], std::slice::from_ref(&repeated), &[])
        .expect("repeated expiry calendar");
    assert_eq!(repeated_calendar, calendar);

    let invalid_publication = match certificate_expiry::parse_certificate_expiry(evidence(Some(
        "2031-02-30T00:00:00Z",
    ))) {
        Err(error) => Err(error),
        Ok(expiry) => {
            let next_calendar =
                build_calendar_entries(&[], &[], std::slice::from_ref(&expiry), &[])
                    .expect("accepted timestamp reaches calendar consumer");
            assert_eq!(next_calendar.dated().len(), 1);
            Ok(())
        }
    };
    assert_eq!(
        invalid_publication,
        Err(certificate_expiry::CertificateEvidenceError::InvalidTimestamp)
    );

    let after_invalid =
        certificate_expiry::parse_certificate_expiry(evidence(Some("2031-04-05T00:30:00+01:00")))
            .expect("fresh valid evidence after invalid timestamp");
    let after_invalid_calendar =
        build_calendar_entries(&[], &[], std::slice::from_ref(&after_invalid), &[])
            .expect("fresh expiry calendar after invalid timestamp");
    check_eq!(after_invalid_calendar.dated().len(), 1);
    check!(after_invalid_calendar.undated().is_empty());
    check!(after_invalid_calendar.rejected().is_empty());
    let next_entry = match after_invalid_calendar.dated().first() {
        Some(present_entry) => present_entry,
        None => return Err(String::from("calendar omitted fresh certificate expiry")),
    };
    check_eq!(next_entry.source_id, "acm:certificate:cert-1");
    check_eq!(
        next_entry.date.to_calendar_date(),
        (2031, time::Month::April, 4)
    );
    check_eq!(
        next_entry.instant.map(EpochMillis::value),
        Some(1_933_111_800_000)
    );
    match &next_entry.target {
        CalendarTarget::Certificate(certificate_id) => {
            check_eq!(*certificate_id, "cert-1");
        }
        _ => return Err(String::from("calendar changed fresh certificate target")),
    }

    let unknown = certificate_expiry::parse_certificate_expiry(evidence(None))
        .map_err(|error| format!("missing certificate expiry rejected: {error:?}"))?;
    let unknown_calendar = build_calendar_entries(&[], &[], std::slice::from_ref(&unknown), &[])
        .map_err(|error| format!("unknown expiry publication failed: {error:?}"))?;
    check_eq!(unknown_calendar.dated().len(), 0);
    check_eq!(unknown_calendar.undated().len(), 1);
    check!(unknown_calendar.rejected().is_empty());
    let signal = match unknown_calendar.undated().first() {
        Some(signal) => signal,
        None => return Err(String::from("calendar omitted unknown certificate expiry")),
    };
    check_eq!(signal.instant, None);
    check_eq!(signal.source_id, "acm:certificate:cert-1");
    check_eq!(
        signal.cause,
        inventory_assessment::ops::maintenance_calendar::UndatedCause::UnknownExpiry
    );
    match &signal.target {
        CalendarTarget::Certificate(certificate_id) => {
            check_eq!(*certificate_id, "cert-1");
        }
        _ => return Err(String::from("calendar changed unknown certificate target")),
    }
    Ok(())
}

#[test]
fn nanosecond_offset_rollover_and_invalid_clock_replay_preserve_identity() {
    let parse = |timestamp: &str| {
        certificate_expiry::parse_certificate_expiry(evidence_with_identity(
            String::from("clock-cert"),
            Some(String::from(timestamp)),
            String::from("acm:certificate:clock"),
        ))
    };
    let initial =
        parse("2031-04-05T00:00:00.123000000+01:00").expect("valid nanosecond offset timestamp");
    let utc_equivalent =
        parse("2031-04-04T23:00:00.123Z").expect("equivalent normalized UTC timestamp");
    assert_eq!(initial, utc_equivalent);
    assert_eq!(initial.certificate_id(), "clock-cert");
    assert_eq!(initial.source().as_str(), "acm:certificate:clock");
    assert_eq!(
        initial.expiry(),
        certificate_expiry::CertificateExpiryValue::Known(
            EpochMillis::new(1_933_110_000_123).expect("rolled-over millisecond instant")
        )
    );
    let initial_calendar = build_calendar_entries(&[], &[], std::slice::from_ref(&initial), &[])
        .expect("rolled-over certificate calendar");
    assert_eq!(initial_calendar.dated().len(), 1);
    assert!(initial_calendar.undated().is_empty());
    assert!(initial_calendar.rejected().is_empty());
    let initial_entry = initial_calendar.dated().first().expect("rolled-over entry");
    assert_eq!(initial_entry.source_id, "acm:certificate:clock");
    assert_eq!(
        initial_entry.date.to_calendar_date(),
        (2031, time::Month::April, 4)
    );
    assert_eq!(
        initial_entry.instant.map(EpochMillis::value),
        Some(1_933_110_000_123)
    );
    assert_eq!(
        initial_entry.target,
        CalendarTarget::Certificate("clock-cert")
    );

    let mut previous = initial;
    for (invalid, replay, expected_millis) in [
        (
            "2031-04-05T24:00:00Z",
            "2031-04-06T00:00:00.000000000Z",
            1_933_200_000_000,
        ),
        (
            "2031-04-05T23:60:00Z",
            "2031-04-06T00:00:00.001000000Z",
            1_933_200_000_001,
        ),
        (
            "2031-04-05T23:59:60Z",
            "2031-04-06T00:00:00.002000000Z",
            1_933_200_000_002,
        ),
    ] {
        assert_eq!(
            parse(invalid),
            Err(certificate_expiry::CertificateEvidenceError::InvalidTimestamp)
        );

        let recovered = parse(replay).expect("fresh clock timestamp after rejection");
        assert_ne!(recovered, previous);
        assert_eq!(recovered.certificate_id(), "clock-cert");
        assert_eq!(recovered.source().as_str(), "acm:certificate:clock");
        assert_eq!(
            recovered.expiry(),
            certificate_expiry::CertificateExpiryValue::Known(
                EpochMillis::new(expected_millis).expect("fresh replay instant")
            )
        );

        let calendar = build_calendar_entries(&[], &[], std::slice::from_ref(&recovered), &[])
            .expect("fresh replay calendar");
        assert_eq!(calendar.dated().len(), 1);
        assert!(calendar.undated().is_empty());
        assert!(calendar.rejected().is_empty());
        let entry = calendar.dated().first().expect("fresh replay entry");
        assert_eq!(entry.source_id, "acm:certificate:clock");
        assert_eq!(entry.date.to_calendar_date(), (2031, time::Month::April, 6));
        assert_eq!(entry.instant.map(EpochMillis::value), Some(expected_millis));
        assert_eq!(entry.target, CalendarTarget::Certificate("clock-cert"));
        previous = recovered;
    }
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 64,
        rng_seed: proptest::test_runner::RngSeed::Fixed(0xA10_10),
        ..ProptestConfig::default()
    })]

    #[test]
    fn generated_equivalent_offsets_preserve_identity_and_calendar(
        certificate_id in "[a-z][a-z0-9-]{0,23}",
        source_id in "acm:[a-z0-9:/-]{1,31}",
        millisecond in 0_u16..1000,
    ) {
        let utc_timestamp = format!("2031-04-05T12:00:00.{millisecond:03}Z");
        let offset_timestamp = format!("2031-04-05T13:30:00.{millisecond:03}+01:30");
        let utc = certificate_expiry::parse_certificate_expiry(evidence_with_identity(
            certificate_id.clone(),
            Some(utc_timestamp),
            source_id.clone(),
        ));
        let offset = certificate_expiry::parse_certificate_expiry(evidence_with_identity(
            certificate_id.clone(),
            Some(offset_timestamp),
            source_id.clone(),
        ));
        let inner_utc = utc.map_err(|error| {
            TestCaseError::fail(format!("generated UTC timestamp rejected: {error:?}"))
        })?;
        let inner_offset = offset.map_err(|error| {
            TestCaseError::fail(format!("generated offset timestamp rejected: {error:?}"))
        })?;
        let expected = EpochMillis::new(1_933_156_800_000 + i64::from(millisecond))
            .expect("generated expiry is in range");
        prop_assert_eq!(inner_utc.certificate_id(), certificate_id.as_str());
        prop_assert_eq!(inner_offset.certificate_id(), certificate_id.as_str());
        prop_assert_eq!(inner_utc.source().as_str(), source_id.as_str());
        prop_assert_eq!(inner_offset.source().as_str(), source_id.as_str());
        prop_assert_eq!(inner_utc.expiry(), certificate_expiry::CertificateExpiryValue::Known(expected));
        prop_assert_eq!(inner_offset.expiry(), certificate_expiry::CertificateExpiryValue::Known(expected));

        let utc_calendar = build_calendar_entries(&[], &[], std::slice::from_ref(&inner_utc), &[])
            .map_err(|error| TestCaseError::fail(format!("UTC expiry calendar rejected: {error:?}")))?;
        let offset_calendar = build_calendar_entries(&[], &[], std::slice::from_ref(&inner_offset), &[])
            .map_err(|error| TestCaseError::fail(format!("offset expiry calendar rejected: {error:?}")))?;
        prop_assert_eq!(&utc_calendar, &offset_calendar);
        prop_assert_eq!(utc_calendar.dated().len(), 1);
        prop_assert!(utc_calendar.undated().is_empty());
        prop_assert!(utc_calendar.rejected().is_empty());
        let entry = utc_calendar
            .dated()
            .first()
            .ok_or_else(|| TestCaseError::fail("consumer omitted generated expiry"))?;
        prop_assert_eq!(entry.source_id, source_id.as_str());
        prop_assert_eq!(entry.date.to_calendar_date(), (2031, time::Month::April, 5));
        prop_assert_eq!(entry.instant, Some(expected));
        prop_assert_eq!(&entry.kind, &CalendarSignalKind::CertificateExpiry);
        match &entry.target {
            CalendarTarget::Certificate(id) => prop_assert_eq!(*id, certificate_id.as_str()),
            _ => prop_assert!(false, "consumer changed generated certificate target"),
        }
    }
}

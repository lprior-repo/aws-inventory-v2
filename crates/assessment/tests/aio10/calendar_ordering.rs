use super::*;

#[test]
fn utc_day_precedes_source_and_identity_for_offset_expiries() {
    for (earlier_source, later_source) in [("same", "same"), ("z", "a")] {
        let expiry = |stamp: &str, source: &str| {
            certificate_expiry::parse_certificate_expiry(evidence_with_identity(
                "cert-1".into(),
                Some(stamp.into()),
                source.into(),
            ))
            .expect("valid offset timestamp")
        };
        let mut expiries = [
            expiry("2031-04-05T00:00:00-01:00", later_source),
            expiry("2031-04-05T00:30:00+01:00", earlier_source),
        ];
        for _ in 0..2 {
            let calendar =
                build_calendar_entries(&[], &[], &expiries, &[]).expect("dated offset expiries");
            let [earlier, later] = calendar.dated() else {
                panic!("expected both certificates on their UTC dates");
            };
            assert_eq!(
                earlier.date.to_calendar_date(),
                (2031, time::Month::April, 4)
            );
            assert_eq!(later.date.to_calendar_date(), (2031, time::Month::April, 5));
            assert_eq!(earlier.source_id, earlier_source);
            assert_eq!(later.source_id, later_source);
            assert_eq!(
                earlier.instant.map(EpochMillis::value),
                Some(1_933_111_800_000)
            );
            assert_eq!(
                later.instant.map(EpochMillis::value),
                Some(1_933_117_200_000)
            );
            expiries.reverse();
        }
    }
}

#[test]
fn same_utc_day_orders_by_instant_before_source() {
    for (input, expected) in [
        (
            [
                ("2031-04-04T23:00:00-02:00", "z"),
                ("2031-04-05T02:30:00+01:00", "a"),
            ],
            [("z", 1_933_117_200_000), ("a", 1_933_119_000_000)],
        ),
        (
            [
                ("2031-04-05T12:00:00.126Z", "same"),
                ("2031-04-05T12:00:00.125Z", "same"),
            ],
            [("same", 1_933_156_800_125), ("same", 1_933_156_800_126)],
        ),
    ] {
        let mut expiries = input.map(|(timestamp, source)| {
            certificate_expiry::parse_certificate_expiry(evidence_with_identity(
                String::from("cert-1"),
                Some(String::from(timestamp)),
                String::from(source),
            ))
            .expect("valid same-day expiry")
        });
        let inner_expected = expected
            .map(|(source, instant)| (source, "cert-1", 2031, time::Month::April, 5, instant));
        for _ in 0..2 {
            let calendar =
                build_calendar_entries(&[], &[], &expiries, &[]).expect("same-day calendar");
            assert_certificate_expiry_calendar(&calendar, &inner_expected);
            expiries.reverse();
        }
    }
}

#[test]
fn tied_certificate_expiries_have_permutation_independent_calendar_order() {
    let expiry = |certificate_id: &str, source: &str, timestamp: &str| {
        certificate_expiry::parse_certificate_expiry(evidence_with_identity(
            String::from(certificate_id),
            Some(String::from(timestamp)),
            String::from(source),
        ))
        .expect("valid tied-day certificate expiry")
    };
    let mut expiries = [
        expiry("cert-z", "same-source", "2031-04-05T12:00:00.125Z"),
        expiry("cert-a", "same-source", "2031-04-05T12:00:00.126Z"),
        expiry("cert-m", "other-source", "2031-04-05T12:00:00.125Z"),
    ];
    let assert_calendar = |next_expiries: &[certificate_expiry::CertificateExpiry]| {
        let calendar = build_calendar_entries(&[], &[], next_expiries, &[])
            .expect("calendar accepts tied expiries");
        assert_eq!(calendar.dated().len(), 3);
        assert!(calendar.undated().is_empty());
        assert!(calendar.rejected().is_empty());
        let expected = [
            ("other-source", "cert-m", 1_933_156_800_125),
            ("same-source", "cert-z", 1_933_156_800_125),
            ("same-source", "cert-a", 1_933_156_800_126),
        ];
        for (entry, (source_id, certificate_id, instant)) in calendar.dated().iter().zip(expected) {
            assert_eq!(entry.source_id, source_id);
            assert_eq!(entry.date.to_calendar_date(), (2031, time::Month::April, 5));
            assert_eq!(entry.instant.map(EpochMillis::value), Some(instant));
            assert_eq!(entry.end_instant, None);
            assert_eq!(entry.kind, CalendarSignalKind::CertificateExpiry);
            assert_eq!(entry.target, CalendarTarget::Certificate(certificate_id));
        }
    };
    assert_calendar(&expiries);
    expiries.reverse();
    assert_calendar(&expiries);
}

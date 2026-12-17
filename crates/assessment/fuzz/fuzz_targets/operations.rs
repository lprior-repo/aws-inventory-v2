#![no_main]
#![forbid(unsafe_code)]

use inventory_assessment::ops::{
    certificate_expiry::{
        CertificateEvidence, CertificateEvidenceError, CertificateExpirySource,
        CertificateExpiryValue, parse_certificate_expiry,
    },
    health_change::{
        HealthEventCategory, HealthEventRecord, HealthEventStatus, HealthEvidenceError,
        TimestampField, parse_health_change,
    },
    instant::parse_utc,
};
use inventory_core::inventory::Region;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let Ok(input) = std::str::from_utf8(data) else {
        return;
    };
    if input.len() > 256 {
        assert!(parse_utc(input).is_err());
        return;
    }
    let expiry = parse_certificate_expiry(CertificateEvidence {
        certificate_id: "cert".into(),
        not_after: Some(input.into()),
        source: CertificateExpirySource::new("acm".into()).expect("valid source"),
    });
    let change = parse_health_change(HealthEventRecord {
        event_arn: "event".into(),
        source_id: "health:record".into(),
        category: HealthEventCategory::ScheduledChange,
        status: HealthEventStatus::Scheduled,
        affected_resources: None,
        region: Region::Global,
        start: input.into(),
        end: Some(input.into()),
    });
    match (expiry, change) {
        (Ok(cert), Ok(Some(event))) => {
            assert_eq!(cert.expiry(), CertificateExpiryValue::Known(event.start()));
            assert_eq!(Some(event.start()), event.end());
            assert!(event.start().value() >= 0);
            assert_eq!(event.affected_resources(), None);
        }
        (
            Err(CertificateEvidenceError::InvalidTimestamp),
            Err(HealthEvidenceError::InvalidTimestamp(TimestampField::Start)),
        ) => {}
        _ => unreachable!("expiry and scheduled event disagree about the same timestamp"),
    }
});

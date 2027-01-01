use std::error::Error;

use inventory_core::inventory::EpochMillis;
use time::{Date, Month};

use super::{
    CertificateBatchError, CertificateEvidence, CertificateEvidenceError, CertificateExpiry,
    CertificateExpirySource, MAX_SOURCE_ID_BYTES, parse_certificate_expiries,
    parse_certificate_expiries_with_reservations, reserve_identity_storage,
};
#[cfg(kani)]
use super::{CertificateExpiryValue, parse_certificate_expiry};
use crate::ops::calendar::MilestoneKind;
use crate::ops::maintenance_calendar::{
    CalendarBuild, CalendarBuildError, CalendarEntry, CalendarSignalKind, CalendarTarget,
    LifecycleSignal, RejectedCause, RejectedSignal, UndatedCause, UndatedSignal,
};

const OVER_LIMIT_CAPACITY: usize = MAX_SOURCE_ID_BYTES + 1;

fn allocated_identity(value: &str, oversized: bool) -> String {
    let capacity = if oversized {
        OVER_LIMIT_CAPACITY
    } else {
        MAX_SOURCE_ID_BYTES
    };
    let mut text = String::with_capacity(capacity);
    text.push_str(value);
    assert_eq!(text.capacity() > MAX_SOURCE_ID_BYTES, oversized);
    text
}

fn allocated_evidence(
    certificate_id: String,
    source_id: String,
    not_after: Option<&str>,
) -> Result<CertificateEvidence, CertificateEvidenceError> {
    Ok(CertificateEvidence {
        certificate_id,
        not_after: not_after.map(String::from),
        source: CertificateExpirySource::new(source_id)?,
    })
}

fn assert_retained_identities(expiry: &CertificateExpiry, certificate_id: &str, source_id: &str) {
    assert_eq!(expiry.certificate_id(), certificate_id);
    assert_eq!(expiry.source().as_str(), source_id);
    assert!(expiry.certificate_id.capacity() <= MAX_SOURCE_ID_BYTES);
    assert!(expiry.source.source_id.capacity() <= MAX_SOURCE_ID_BYTES);
}

#[test]
fn parsed_certificate_discards_oversized_identity_storage() -> Result<(), Box<dyn Error>> {
    const CERTIFICATE_ID: &str = "cert-λ";
    const SOURCE_ID: &str = "source-源";
    let expected = [CalendarEntry {
        date: Date::from_calendar_date(1970, Month::January, 1)?,
        instant: Some(EpochMillis::new(125)?),
        end_instant: None,
        kind: CalendarSignalKind::CertificateExpiry,
        source_id: SOURCE_ID,
        target: CalendarTarget::Certificate(CERTIFICATE_ID),
    }];

    for (oversized_certificate, oversized_source) in
        [(false, false), (true, false), (false, true), (true, true)]
    {
        let evidence = allocated_evidence(
            allocated_identity(CERTIFICATE_ID, oversized_certificate),
            allocated_identity(SOURCE_ID, oversized_source),
            Some("1970-01-01T00:00:00.125Z"),
        )?;
        let expiries = parse_certificate_expiries(vec![evidence])?;
        let [expiry] = expiries.as_slice() else {
            return Err("expected one parsed certificate".into());
        };
        assert_retained_identities(expiry, CERTIFICATE_ID, SOURCE_ID);

        let mut published = CalendarBuild::default();
        published.replace(&[], &[], &expiries, &[])?;
        assert_eq!(published.dated(), &expected);
        assert!(published.undated().is_empty());
        assert!(published.rejected().is_empty());
    }
    Ok(())
}

#[derive(Clone, Copy, Debug)]
enum ReservationRefusal {
    Batch,
    FirstIdentity,
    SecondIdentity,
}

const RETRY_KNOWN: &str = "cert-retry-known";
const RETRY_UNKNOWN: &str = "cert-retry-unknown";

fn retry_evidence() -> Result<Vec<CertificateEvidence>, CertificateEvidenceError> {
    Ok(vec![
        allocated_evidence(
            allocated_identity(RETRY_KNOWN, true),
            String::from("source-retry-dated"),
            Some("1970-01-02T00:00:00.250Z"),
        )?,
        allocated_evidence(
            allocated_identity(RETRY_UNKNOWN, true),
            String::from("source-retry-undated"),
            None,
        )?,
    ])
}

fn parse_with_refusal(
    rows: Vec<CertificateEvidence>,
    refusal: ReservationRefusal,
) -> Result<Vec<CertificateExpiry>, CertificateBatchError> {
    let mut identities = [RETRY_KNOWN.len(), RETRY_UNKNOWN.len()].into_iter();
    let result = parse_certificate_expiries_with_reservations(
        rows,
        |count| {
            assert_eq!(count, 2, "{refusal:?}");
            match refusal {
                ReservationRefusal::Batch => usize::MAX,
                ReservationRefusal::FirstIdentity | ReservationRefusal::SecondIdentity => count,
            }
        },
        |bytes| {
            assert_eq!(identities.next(), Some(bytes), "{refusal:?}");
            let refuse = matches!(
                (refusal, identities.len()),
                (ReservationRefusal::FirstIdentity, 1) | (ReservationRefusal::SecondIdentity, 0)
            );
            reserve_identity_storage(if refuse { usize::MAX } else { bytes })
        },
    );
    let remaining = match refusal {
        ReservationRefusal::Batch => 2,
        ReservationRefusal::FirstIdentity => 1,
        ReservationRefusal::SecondIdentity => 0,
    };
    assert_eq!(identities.len(), remaining, "{refusal:?}");
    result
}

fn publish_certificate_batch<'a>(
    published: &mut CalendarBuild<'a>,
    retained: &'a mut Vec<CertificateExpiry>,
    parsed: Result<Vec<CertificateExpiry>, CertificateBatchError>,
) -> Result<Result<(), CalendarBuildError>, CertificateBatchError> {
    *retained = parsed?;
    Ok(published.replace(&[], &[], retained, &[]))
}

fn assert_certificate_projections(
    published: &CalendarBuild<'_>,
    dated: (&str, &str, u8, i64),
    undated: (&str, &str),
) -> Result<(), Box<dyn Error>> {
    let (source_id, certificate_id, day, millis) = dated;
    assert_eq!(
        published.dated(),
        &[CalendarEntry {
            date: Date::from_calendar_date(1970, Month::January, day)?,
            instant: Some(EpochMillis::new(millis)?),
            end_instant: None,
            kind: CalendarSignalKind::CertificateExpiry,
            source_id,
            target: CalendarTarget::Certificate(certificate_id),
        }],
    );
    let (next_source_id, next_certificate_id) = undated;
    assert_eq!(
        published.undated(),
        &[UndatedSignal {
            instant: None,
            end_instant: None,
            kind: CalendarSignalKind::CertificateExpiry,
            source_id: next_source_id,
            cause: UndatedCause::UnknownExpiry,
            target: CalendarTarget::Certificate(next_certificate_id),
        }],
    );
    Ok(())
}

fn assert_initial_projections(published: &CalendarBuild<'_>) -> Result<(), Box<dyn Error>> {
    assert_certificate_projections(
        published,
        ("source-before-dated", "cert-before-known", 1, 125),
        ("source-before-undated", "cert-before-unknown"),
    )?;
    assert_eq!(
        published.rejected(),
        &[RejectedSignal {
            kind: CalendarSignalKind::UnknownLifecycle(MilestoneKind::Block),
            source_id: "",
            cause: RejectedCause::MissingSourceId,
            target: CalendarTarget::UnknownLifecycle(Some("runtime:missing-source")),
        }],
    );
    Ok(())
}

#[test]
fn batch_allocation_refusals_preserve_publication_and_retry() -> Result<(), Box<dyn Error>> {
    let initial = parse_certificate_expiries(vec![
        allocated_evidence(
            String::from("cert-before-known"),
            String::from("source-before-dated"),
            Some("1970-01-01T00:00:00.125Z"),
        )?,
        allocated_evidence(
            String::from("cert-before-unknown"),
            String::from("source-before-undated"),
            None,
        )?,
    ])?;
    let lifecycle = [LifecycleSignal::Unknown {
        source_id: "",
        kind: MilestoneKind::Block,
        date: None,
        target: Some("runtime:missing-source"),
    }];

    for refusal in [
        ReservationRefusal::Batch,
        ReservationRefusal::FirstIdentity,
        ReservationRefusal::SecondIdentity,
    ] {
        let mut refused = Vec::new();
        let mut recovered = Vec::new();
        let mut published = CalendarBuild::default();
        published.replace(&[], &lifecycle, &initial, &[])?;
        assert_initial_projections(&published)?;
        assert_eq!(
            publish_certificate_batch(
                &mut published,
                &mut refused,
                parse_with_refusal(retry_evidence()?, refusal),
            ),
            Err(CertificateBatchError::Allocation),
            "{refusal:?}",
        );
        assert_initial_projections(&published)?;

        publish_certificate_batch(
            &mut published,
            &mut recovered,
            parse_certificate_expiries(retry_evidence()?),
        )??;
        assert_certificate_projections(
            &published,
            ("source-retry-dated", RETRY_KNOWN, 2, 86_400_250),
            ("source-retry-undated", RETRY_UNKNOWN),
        )?;
        assert!(published.rejected().is_empty());
        drop(published);
        assert!(refused.is_empty());
    }
    Ok(())
}

#[cfg(kani)]
#[kani::proof]
#[kani::unwind(32)]
fn bounded_allocated_identities_survive_unknown_expiry_publication() {
    let oversized_certificate: bool = kani::any();
    let oversized_source: bool = kani::any();
    let certificate_id = if kani::any() { "cert-λ" } else { "cert-other" };
    let source_id = if kani::any() {
        "source-源"
    } else {
        "source-other"
    };
    let parsed = allocated_evidence(
        allocated_identity(certificate_id, oversized_certificate),
        allocated_identity(source_id, oversized_source),
        None,
    )
    .and_then(parse_certificate_expiry);
    let Ok(expiry) = parsed else {
        kani::assert(false, "valid allocated certificate evidence must parse");
        return;
    };
    assert_retained_identities(&expiry, certificate_id, source_id);
    assert_eq!(expiry.expiry(), CertificateExpiryValue::Unknown);

    let expiries = [expiry];
    let mut published = CalendarBuild::default();
    assert_eq!(published.replace(&[], &[], &expiries, &[]), Ok(()));
    assert_eq!(
        published.undated(),
        &[UndatedSignal {
            instant: None,
            end_instant: None,
            kind: CalendarSignalKind::CertificateExpiry,
            source_id,
            cause: UndatedCause::UnknownExpiry,
            target: CalendarTarget::Certificate(certificate_id),
        }]
    );
    assert!(published.dated().is_empty());
    assert!(published.rejected().is_empty());

    kani::cover!(!oversized_certificate && !oversized_source);
    kani::cover!(oversized_certificate && !oversized_source);
    kani::cover!(!oversized_certificate && oversized_source);
    kani::cover!(oversized_certificate && oversized_source);
}

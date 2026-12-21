use std::error::Error;

use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

use crate::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    ReasonCode,
};
use crate::evidence::view::{
    AssessmentView, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator, SectionInput,
    SectionStatus, ViewBuilder,
};
use crate::report::csv::savings::{SAVINGS_CSV_HEADER, SavingsProjectionError, encode_savings_csv};
use crate::report::redaction::{RedactionPolicy, ShareSafeReport, share_view};

use super::savings::{
    SavingsAmountBuffer, recommendation_for_row, render_classified, render_publication,
    render_savings_amount,
};
use super::*;

fn cfg() -> Wec204Config {
    Wec204Config {
        expiry_horizon_days: 30,
        savings_threshold_cents: 250,
        required_lookback_days: 14,
        idle_utilization_threshold_percent: 5,
    }
}

fn observation() -> ObservationEvidence {
    ObservationEvidence {
        lookback_days: Some(14),
        dependency_scope: Some(DependencyScope::AccountRegion),
    }
}

fn reserved() -> Wec204Evidence {
    Wec204Evidence {
        resource_kind: ResourceKind::ReservedCapacityReservation,
        end_days_away: Some(10),
        instance_count: 2,
        reserved_monthly_cents: Some(100),
        on_demand_monthly_cents: Some(300),
        hours_used_over_lookback: None,
        utilization_percent: None,
        utilization_lookback_days: None,
        host_monthly_cents: None,
        observation: observation(),
        exclusion: None,
    }
}

fn host() -> Wec204Evidence {
    Wec204Evidence {
        resource_kind: ResourceKind::DedicatedHost,
        end_days_away: None,
        instance_count: 1,
        reserved_monthly_cents: None,
        on_demand_monthly_cents: None,
        hours_used_over_lookback: Some(0),
        utilization_percent: Some(0),
        utilization_lookback_days: Some(14),
        host_monthly_cents: Some(500),
        observation: observation(),
        exclusion: None,
    }
}

fn csv_resource_key() -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::EC2::Instance")?,
        id: ResourceId::parse("i-0abc1234")?,
    })
}

fn csv_finding_for(
    check: CheckId,
    evidence_source: &[u8],
    subject: &[u8],
    period: u64,
    evidence_reference: EvidenceReference,
) -> Result<Finding, Box<dyn Error>> {
    let envelope = Envelope::new(
        EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?,
        CoverageClass::Fresh,
        ReasonCode::None,
        1_735_689_600_000,
        1000,
        AmountBasis::Gross {
            usd_micros: 4_000_000,
        },
    )?;
    Ok(Finding::new(
        check.as_str().as_bytes(),
        b"1",
        subject,
        evidence_source,
        evidence_reference,
        period,
        envelope,
    )?)
}

fn csv_finding(
    subject: &[u8],
    period: u64,
    evidence_reference: EvidenceReference,
) -> Result<Finding, Box<dyn Error>> {
    csv_finding_for(
        CheckId::ExpiringReservedCapacity,
        b"wec204://reserved",
        subject,
        period,
        evidence_reference,
    )
}

fn csv_view<'a>(
    finding: &'a Finding,
    key: &'a ResourceKey,
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    let source = finding.evidence_source();
    let coverage = [ResourceCoverageEvidence::new(
        key,
        Eligibility::Eligible,
        true,
        source,
    )];
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "wec204",
        status: SectionStatus::Complete,
        findings: &[finding],
        eligible_resources: ResourceDenominator::Known {
            eligible: 1,
            observed: 1,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        resource_coverage: &coverage,
        expected_scopes: ScopeDenominator::Known { expected: 0 },
        scope_outcomes: &[],
        source_links: &[(key, source)],
        scope_explanations: &[],
        observed_at_ms: 1_735_689_600_000,
    })?;
    Ok(builder.finish())
}

fn csv_safe_report<'data>(
    view: &AssessmentView<'data>,
) -> Result<ShareSafeReport<'data>, Box<dyn Error>> {
    let accounts: [AccountId; 0] = [];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let policy = RedactionPolicy::new(&accounts, &resources, &contacts).with_cost_consent();
    Ok(share_view(view, &policy)?)
}

fn encode_row<'data>(
    view: &AssessmentView<'data>,
    safe: &ShareSafeReport<'data>,
    publication: Publication<'_>,
    expected_amount: &str,
    buffer: &mut SavingsAmountBuffer,
) -> Result<String, Box<dyn Error>> {
    let Some(row) = render_publication(publication, buffer) else {
        return Ok(encode_savings_csv(view, safe, &[])?);
    };
    let recommendation = recommendation_for_row(view, &row, expected_amount)
        .ok_or("rendered row did not bind to the exact finding and amount")?;
    Ok(encode_savings_csv(view, safe, &[recommendation])?)
}

#[test]
fn unpriced_signals_never_emit_savings_csv_and_missing_signal_stays_unpriced()
-> Result<(), Box<dyn Error>> {
    let key = csv_resource_key()?;
    let evidence_reference = EvidenceReference::from_bytes([29; 32]);
    let finding = csv_finding(b"csv-consumer", 70, evidence_reference)?;
    let view = csv_view(&finding, &key)?;
    let safe = csv_safe_report(&view)?;
    let mut buffer = SavingsAmountBuffer::new();
    let matching = ClassifiedResource::new(
        b"csv-consumer",
        70,
        CheckId::ExpiringReservedCapacity,
        reserved(),
        evidence_reference,
        cfg(),
    );
    assert_eq!(
        matching.classification(),
        Classification::NotAssessed(NotAssessedReason::UnpricedCost),
    );
    assert_eq!(
        encode_row(&view, &safe, matching.publish(), "400", &mut buffer)?,
        SAVINGS_CSV_HEADER,
    );
    assert_eq!(buffer.as_str(), "");

    let missing_signal = ClassifiedResource::new(
        b"csv-consumer",
        70,
        CheckId::ExpiringReservedCapacity,
        Wec204Evidence { end_days_away: None, ..reserved() },
        evidence_reference,
        cfg(),
    );
    assert_eq!(
        missing_signal.classification(),
        Classification::NotAssessed(NotAssessedReason::MissingSignal),
    );
    assert_eq!(
        encode_row(&view, &safe, missing_signal.publish(), "400", &mut buffer)?,
        SAVINGS_CSV_HEADER,
    );
    assert_eq!(buffer.as_str(), "");
    Ok(())
}

#[test]
fn swapped_reference_cannot_bind_an_otherwise_identical_row_at_csv() -> Result<(), Box<dyn Error>> {
    let key = csv_resource_key()?;
    let reference_a = EvidenceReference::from_bytes([41; 32]);
    let reference_b = EvidenceReference::from_bytes([42; 32]);
    let finding_a = csv_finding(b"swapped-consumer", 80, reference_a)?;
    let finding_b = csv_finding(b"swapped-consumer", 80, reference_b)?;
    let view_a = csv_view(&finding_a, &key)?;
    let view_b = csv_view(&finding_b, &key)?;
    let safe_a = csv_safe_report(&view_a)?;
    let safe_b = csv_safe_report(&view_b)?;
    let publication_a = ClassifiedResource::new(
        b"swapped-consumer",
        80,
        CheckId::ExpiringReservedCapacity,
        reserved(),
        reference_a,
        cfg(),
    )
    .publish();
    let mut buffer = SavingsAmountBuffer::new();
    assert_eq!(
        encode_row(&view_a, &safe_a, publication_a, "400", &mut buffer)?,
        SAVINGS_CSV_HEADER,
    );
    assert_eq!(buffer.as_str(), "");
    assert_eq!(
        encode_row(&view_b, &safe_b, publication_a, "400", &mut buffer)?,
        SAVINGS_CSV_HEADER,
    );
    assert_eq!(encode_savings_csv(&view_b, &safe_b, &[])?, SAVINGS_CSV_HEADER);
    Ok(())
}

#[test]
fn both_policy_ids_preserve_identity_and_reason_when_prices_are_unbound()
-> Result<(), Box<dyn Error>> {
    let cases = [
        (CheckId::ExpiringReservedCapacity, b"reservation-consumer".as_slice(), 70, reserved()),
        (CheckId::IdleDedicatedHost, b"host-consumer".as_slice(), 71, host()),
    ];
    for (check, subject, period, evidence) in cases {
        let reference = EvidenceReference::from_bytes([7; 32]);
        let classified = ClassifiedResource::new(subject, period, check, evidence, reference, cfg());
        assert_eq!(classified.classification(), Classification::NotAssessed(NotAssessedReason::UnpricedCost));
        let accepted = intake_publications(&[classified.publish()]).expect("unpriced outcome retains identity");
        let [Publication::Unpriced(row)] = accepted.as_slice() else { panic!("unpriced result changed in intake"); };
        assert_eq!(row.check(), check);
        assert_eq!(row.subject(), subject);
        assert_eq!(row.period(), period);
        assert_eq!(row.evidence(), evidence);
        assert_eq!(row.evidence_reference(), reference);
        assert_eq!(row.reason(), UnpricedReason::NotAssessed(NotAssessedReason::UnpricedCost));
        let mut buffer = SavingsAmountBuffer::new();
        assert!(render_publication(accepted[0], &mut buffer).is_none());
        assert_eq!(buffer.as_str(), "");

        let finding = csv_finding_for(check, b"wec204://signal", subject, period, reference)?;
        let key = csv_resource_key()?;
        let view = csv_view(&finding, &key)?;
        let safe = csv_safe_report(&view)?;
        assert_eq!(encode_row(&view, &safe, accepted[0], "999999", &mut buffer)?, SAVINGS_CSV_HEADER);
    }
    Ok(())
}

#[test]
fn direct_classified_consumer_rejects_unbound_positive_price_scalars() {
    let classified = ClassifiedResource::new(
        b"direct-consumer",
        72,
        CheckId::ExpiringReservedCapacity,
        Wec204Evidence {
            reserved_monthly_cents: Some(0),
            on_demand_monthly_cents: Some(i128::MAX),
            ..reserved()
        },
        EvidenceReference::from_bytes([7; 32]),
        cfg(),
    );
    let mut buffer = SavingsAmountBuffer::new();
    assert!(render_classified(&classified, &mut buffer).is_none());
    assert_eq!(buffer.as_str(), "");
}

#[test]
fn rejected_case_after_unpriced_has_no_stale_or_partial_publication()
-> Result<(), Box<dyn Error>> {
    let valid = ClassifiedResource::new(
        b"stale-check",
        73,
        CheckId::ExpiringReservedCapacity,
        reserved(),
        EvidenceReference::from_bytes([7; 32]),
        cfg(),
    )
    .publish();
    assert_eq!(
        intake_publications(&[valid]).expect("unpriced first case"),
        vec![valid]
    );

    let rejected = ClassifiedResource::new(
        b"stale-check",
        73,
        CheckId::ExpiringReservedCapacity,
        Wec204Evidence {
            end_days_away: None,
            ..reserved()
        },
        EvidenceReference::from_bytes([7; 32]),
        cfg(),
    )
    .publish();
    let mut buffer = SavingsAmountBuffer::new();
    assert_eq!(
        render_publication(valid, &mut buffer),
        None,
    );
    assert!(render_publication(rejected, &mut buffer).is_none());
    assert_eq!(buffer.as_str(), "");
    let result = intake_publications(&[valid, rejected]);
    assert_eq!(result, Err(IntakeError::ConflictingPublication));
    assert!(
        result
            .expect_err("batch must fail closed")
            .eq(&IntakeError::ConflictingPublication)
    );

    let active = ClassifiedResource::new(
        b"stale-check",
        73,
        CheckId::ExpiringReservedCapacity,
        Wec204Evidence {
            end_days_away: Some(31),
            ..reserved()
        },
        EvidenceReference::from_bytes([7; 32]),
        cfg(),
    )
    .publish();
    assert_eq!(
        intake_publications(&[valid, active]),
        Err(IntakeError::ConflictingPublication),
    );

    let evidence_reference = EvidenceReference::from_bytes([7; 32]);
    let host = ClassifiedResource::new(
        b"stale-host",
        73,
        CheckId::IdleDedicatedHost,
        host(),
        evidence_reference,
        cfg(),
    );
    let finding = csv_finding_for(
        CheckId::IdleDedicatedHost,
        b"wec204://host",
        b"stale-host",
        73,
        evidence_reference,
    )?;
    let key = csv_resource_key()?;
    let view = csv_view(&finding, &key)?;
    let safe = csv_safe_report(&view)?;
    let mut buffer = SavingsAmountBuffer::new();
    assert_eq!(encode_row(&view, &safe, host.publish(), "500", &mut buffer)?, SAVINGS_CSV_HEADER);
    for rejected in [
        Wec204Evidence {
            hours_used_over_lookback: None,
            ..host()
        },
        Wec204Evidence {
            hours_used_over_lookback: Some(1),
            ..host()
        },
    ] {
        let publication = ClassifiedResource::new(
            b"stale-host",
            73,
            CheckId::IdleDedicatedHost,
            rejected,
            evidence_reference,
            cfg(),
        )
        .publish();
        assert_eq!(
            encode_row(&view, &safe, publication, "500", &mut buffer)?,
            SAVINGS_CSV_HEADER
        );
        assert_eq!(buffer.as_str(), "");
    }
    Ok(())
}

#[test]
fn duplicate_unpriced_retry_preserves_identity_and_conflicts_fail_closed() {
    let publication = ClassifiedResource::new(
        b"duplicate-consumer",
        74,
        CheckId::ExpiringReservedCapacity,
        reserved(),
        EvidenceReference::from_bytes([7; 32]),
        cfg(),
    )
    .publish();
    let accepted = intake_publications(&[publication, publication]).expect("exact duplicate");
    assert_eq!(accepted.len(), 1);
    let mut buffer = SavingsAmountBuffer::new();
    assert!(render_publication(accepted[0], &mut buffer).is_none());

    let conflicting = ClassifiedResource::new(
        b"duplicate-consumer",
        74,
        CheckId::ExpiringReservedCapacity,
        Wec204Evidence {
            on_demand_monthly_cents: Some(301),
            ..reserved()
        },
        EvidenceReference::from_bytes([7; 32]),
        cfg(),
    )
    .publish();
    assert_eq!(
        intake_publications(&[publication, conflicting]),
        Err(IntakeError::ConflictingPublication),
    );
}

#[test]
fn missing_cost_then_unbound_scalar_recovery_never_produces_csv_savings() -> Result<(), Box<dyn Error>> {
    let key = csv_resource_key()?;
    let reference = EvidenceReference::from_bytes([53; 32]);
    let finding = csv_finding(b"recovery-consumer", 75, reference)?;
    let view = csv_view(&finding, &key)?;
    let safe = csv_safe_report(&view)?;
    for evidence in [
        Wec204Evidence {
            reserved_monthly_cents: None,
            on_demand_monthly_cents: None,
            ..reserved()
        },
        Wec204Evidence {
            reserved_monthly_cents: Some(0),
            on_demand_monthly_cents: Some(i128::MAX),
            ..reserved()
        },
    ] {
        let publication = ClassifiedResource::new(
            b"recovery-consumer",
            75,
            CheckId::ExpiringReservedCapacity,
            evidence,
            reference,
            cfg(),
        )
        .publish();
        let Publication::Unpriced(row) = publication else {
            panic!("unbound price value became a priced publication");
        };
        assert_eq!(row.reason(), UnpricedReason::NotAssessed(NotAssessedReason::UnpricedCost));
        let mut buffer = SavingsAmountBuffer::new();
        assert_eq!(
            encode_row(&view, &safe, publication, "i128::MAX", &mut buffer)?,
            SAVINGS_CSV_HEADER,
        );
        assert_eq!(buffer.as_str(), "");
    }
    Ok(())
}

fn unpriced_and_excluded_results_never_render_a_savings_amount() {
    for (check, evidence, expected) in [
        (
            CheckId::ExpiringReservedCapacity,
            Wec204Evidence {
                on_demand_monthly_cents: None,
                ..reserved()
            },
            UnpricedReason::NotAssessed(NotAssessedReason::UnpricedCost),
        ),
        (
            CheckId::IdleDedicatedHost,
            Wec204Evidence {
                host_monthly_cents: None,
                ..host()
            },
            UnpricedReason::NotAssessed(NotAssessedReason::UnpricedCost),
        ),
        (
            CheckId::ExpiringReservedCapacity,
            Wec204Evidence {
                exclusion: Some(Exclusion::Protection),
                ..reserved()
            },
            UnpricedReason::Excluded(Exclusion::Protection),
        ),
        (
            CheckId::IdleDedicatedHost,
            Wec204Evidence {
                exclusion: Some(Exclusion::Retention),
                ..host()
            },
            UnpricedReason::Excluded(Exclusion::Retention),
        ),
        (
            CheckId::IdleDedicatedHost,
            Wec204Evidence {
                hours_used_over_lookback: Some(1),
                ..host()
            },
            UnpricedReason::NotEligible,
        ),
    ] {
        let publication = ClassifiedResource::new(
            b"unpriced",
            75,
            check,
            evidence,
            EvidenceReference::from_bytes([7; 32]),
            cfg(),
        )
        .publish();
        let Publication::Unpriced(unpriced) = publication else {
            panic!("unverified evidence became priced");
        };
        assert_eq!(unpriced.reason(), expected);
        let mut buffer = SavingsAmountBuffer::new();
        assert!(render_publication(publication, &mut buffer).is_none());
        assert_eq!(buffer.as_str(), "");
    }
}

#[test]
fn missing_identity_never_crosses_the_consumer_boundary() {
    for (check, evidence) in [
        (CheckId::ExpiringReservedCapacity, reserved()),
        (CheckId::IdleDedicatedHost, host()),
    ] {
        let publication = ClassifiedResource::new(
            b"",
            76,
            check,
            evidence,
            EvidenceReference::from_bytes([7; 32]),
            cfg(),
        )
        .publish();
        let Publication::Unpriced(unpriced) = publication else {
            panic!("missing identity became priced");
        };
        assert_eq!(
            unpriced.reason(),
            UnpricedReason::NotAssessed(NotAssessedReason::MissingResourceIdentity),
        );
        let mut buffer = SavingsAmountBuffer::new();
        assert!(render_publication(publication, &mut buffer).is_none());
        assert_eq!(buffer.as_str(), "");
    }
}

#[test]
fn amount_projection_rejects_non_claims_and_covers_i128_bound() {
    for invalid in [0, -1, i128::MIN] {
        let mut buffer = SavingsAmountBuffer::new();
        assert_eq!(render_savings_amount(invalid, &mut buffer), None);
        assert_eq!(buffer.as_str(), "");
    }
    let mut buffer = SavingsAmountBuffer::new();
    let maximum = render_savings_amount(i128::MAX, &mut buffer).expect("i128 maximum fits buffer");
    assert_eq!(maximum, i128::MAX.to_string());
    assert_eq!(maximum.len(), 39);
}

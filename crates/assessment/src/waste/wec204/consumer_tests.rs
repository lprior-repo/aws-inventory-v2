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
use crate::report::csv::savings::SAVINGS_CSV_HEADER;
use crate::report::redaction::{RedactionPolicy, ShareSafeReport, share_view};

use super::savings::{
    ConsumedBatch, ConsumerError, consume_batch, consume_finding, consume_publications,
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

fn source(check: CheckId) -> &'static [u8] {
    match check {
        CheckId::ExpiringReservedCapacity => b"ec2://DescribeReservedInstances",
        CheckId::IdleDedicatedHost => b"ec2://DescribeHosts",
    }
}

fn key(check: CheckId, subject: &[u8]) -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse(match check {
            CheckId::ExpiringReservedCapacity => "AWS::ApiOnly::Ec2ReservedInstance",
            CheckId::IdleDedicatedHost => "AWS::EC2::Host",
        })?,
        id: ResourceId::parse(std::str::from_utf8(subject)?)?,
    })
}

fn finding(
    check: CheckId,
    subject: &[u8],
    period: u64,
    reference: EvidenceReference,
    scope: &[u8],
) -> Result<Finding, Box<dyn Error>> {
    let envelope = Envelope::new(
        EvidenceContext::known(Eligibility::Eligible, scope)?,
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
        source(check),
        reference,
        period,
        envelope,
    )?)
}

fn view<'a>(
    fact: &'a Finding,
    resource: &'a ResourceKey,
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    let evidence_source = fact.evidence_source();
    let coverage = [ResourceCoverageEvidence::new(
        resource,
        Eligibility::Eligible,
        true,
        evidence_source,
    )];
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "wec204",
        status: SectionStatus::Complete,
        findings: &[fact],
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
        source_links: &[(resource, evidence_source)],
        scope_explanations: &[],
        observed_at_ms: 1_735_689_600_000,
    })?;
    Ok(builder.finish())
}

fn safe<'a>(report: &AssessmentView<'a>) -> Result<ShareSafeReport<'a>, Box<dyn Error>> {
    let accounts: [AccountId; 0] = [];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let policy = RedactionPolicy::new(&accounts, &resources, &contacts).with_cost_consent();
    Ok(share_view(report, &policy)?)
}

fn current_finding(
    check: CheckId,
    subject: &[u8],
    period: u64,
    reference: EvidenceReference,
) -> Result<(Finding, ResourceKey), Box<dyn Error>> {
    let fact = finding(check, subject, period, reference, b"aws/123456789012")?;
    let resource = key(check, subject)?;
    Ok((fact, resource))
}

fn assert_unpriced_bound(
    batch: &ConsumedBatch<'_>,
    check: CheckId,
    subject: &[u8],
    period: u64,
    reference: EvidenceReference,
    evidence: Wec204Evidence,
    reason: UnpricedReason,
) {
    let [Publication::Unpriced(row)] = batch.publications() else {
        panic!("consumer must retain an explicit unpriced outcome");
    };
    assert_eq!(row.check(), check);
    assert_eq!(row.subject(), subject);
    assert_eq!(row.period(), period);
    assert_eq!(row.evidence_reference(), reference);
    assert_eq!(row.evidence(), evidence);
    assert_eq!(row.reason(), reason);
    assert_eq!(batch.savings_csv(), SAVINGS_CSV_HEADER);
}

#[test]
fn both_policy_ids_reach_the_public_batch_consumer_without_inventing_prices()
-> Result<(), Box<dyn Error>> {
    let cases = [
        (
            CheckId::ExpiringReservedCapacity,
            b"ri-0fed1234".as_slice(),
            70,
            reserved(),
        ),
        (
            CheckId::IdleDedicatedHost,
            b"h-0123456789abcdef0".as_slice(),
            71,
            host(),
        ),
    ];
    for (check, subject, period, evidence) in cases {
        let reference = EvidenceReference::from_bytes([period as u8; 32]);
        let (fact, resource) = current_finding(check, subject, period, reference)?;
        let report = view(&fact, &resource)?;
        let safe_report = safe(&report)?;
        let classified =
            ClassifiedResource::new(subject, period, check, evidence, reference, cfg());
        let batch = consume_batch(&report, &safe_report, &[classified])?;
        assert_unpriced_bound(
            &batch,
            check,
            subject,
            period,
            reference,
            evidence,
            UnpricedReason::NotAssessed(NotAssessedReason::UnpricedCost),
        );
    }
    Ok(())
}

#[test]
fn scalar_priced_publications_without_currency_date_and_offer_are_rejected()
-> Result<(), Box<dyn Error>> {
    let cases = [
        (
            CheckId::ExpiringReservedCapacity,
            b"ri-0f00ba12".as_slice(),
            79,
            reserved(),
            200,
        ),
        (
            CheckId::IdleDedicatedHost,
            b"h-0123456789abcdef4".as_slice(),
            80,
            host(),
            500,
        ),
    ];
    for (check, subject, period, evidence, monthly_savings) in cases {
        let reference = EvidenceReference::from_bytes([period as u8; 32]);
        let (fact, resource) = current_finding(check, subject, period, reference)?;
        let report = view(&fact, &resource)?;
        let safe_report = safe(&report)?;
        // This legacy publication shape cannot carry price source, effective date,
        // currency or offer identity, so the boundary must reject every scalar row.
        let publication = Publication::Priced(Wec204SavingsRow {
            subject,
            period,
            check,
            evidence,
            evidence_reference: reference,
            monthly_savings,
        });
        assert!(matches!(
            consume_publications(&report, &safe_report, &[publication]),
            Err(ConsumerError::MissingPriceAuthority),
        ));
    }
    Ok(())
}

#[test]
fn missing_signal_and_mismatched_window_stay_unpriced_without_stale_csv_rows()
-> Result<(), Box<dyn Error>> {
    let cases = [
        (
            CheckId::ExpiringReservedCapacity,
            b"ri-0cafe1234".as_slice(),
            75,
            Wec204Evidence {
                end_days_away: None,
                ..reserved()
            },
            NotAssessedReason::MissingSignal,
        ),
        (
            CheckId::IdleDedicatedHost,
            b"h-0123456789abcdef1".as_slice(),
            76,
            Wec204Evidence {
                utilization_lookback_days: Some(7),
                ..host()
            },
            NotAssessedReason::MismatchedObservationWindow,
        ),
        (
            CheckId::ExpiringReservedCapacity,
            b"ri-0cafed01".as_slice(),
            77,
            Wec204Evidence {
                observation: ObservationEvidence {
                    lookback_days: None,
                    dependency_scope: Some(DependencyScope::AccountRegion),
                },
                ..reserved()
            },
            NotAssessedReason::MissingObservation,
        ),
        (
            CheckId::IdleDedicatedHost,
            b"h-0123456789abcdef3".as_slice(),
            78,
            Wec204Evidence {
                observation: ObservationEvidence {
                    lookback_days: Some(14),
                    dependency_scope: None,
                },
                ..host()
            },
            NotAssessedReason::MissingDependencyScope,
        ),
    ];
    for (check, subject, period, evidence, reason) in cases {
        let reference = EvidenceReference::from_bytes([period as u8; 32]);
        let (fact, resource) = current_finding(check, subject, period, reference)?;
        let report = view(&fact, &resource)?;
        let safe_report = safe(&report)?;
        let missing = ClassifiedResource::new(subject, period, check, evidence, reference, cfg());
        let batch = consume_batch(&report, &safe_report, &[missing])?;
        assert_unpriced_bound(
            &batch,
            check,
            subject,
            period,
            reference,
            evidence,
            UnpricedReason::NotAssessed(reason),
        );
    }
    Ok(())
}

#[test]
fn report_scope_and_source_must_bind_to_account_and_policy_id() -> Result<(), Box<dyn Error>> {
    let check = CheckId::ExpiringReservedCapacity;
    let subject = b"ri-0a1b2c3d";
    let reference = EvidenceReference::from_bytes([87; 32]);
    let wrong_scope_fact = finding(check, subject, 87, reference, b"service/global")?;
    let resource = key(check, subject)?;
    assert!(view(&wrong_scope_fact, &resource).is_err());
    let classified = ClassifiedResource::new(subject, 87, check, reserved(), reference, cfg());

    let wrong_source_fact = Finding::new(
        check.as_str().as_bytes(),
        b"1",
        subject,
        b"ec2://DescribeInstances",
        reference,
        87,
        Envelope::new(
            EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?,
            CoverageClass::Fresh,
            ReasonCode::None,
            1_735_689_600_000,
            1000,
            AmountBasis::Gross {
                usd_micros: 4_000_000,
            },
        )?,
    )?;
    let wrong_source_view = view(&wrong_source_fact, &resource)?;
    let safe_report = safe(&wrong_source_view)?;
    assert!(matches!(
        consume_batch(&wrong_source_view, &safe_report, &[classified]),
        Err(ConsumerError::UnboundFinding),
    ));
    Ok(())
}

#[test]
fn duplicate_retry_is_idempotent_and_valid_then_adverse_batch_is_atomic()
-> Result<(), Box<dyn Error>> {
    let check = CheckId::ExpiringReservedCapacity;
    let subject = b"ri-0def4321";
    let period = 94;
    let reference = EvidenceReference::from_bytes([94; 32]);
    let (fact, resource) = current_finding(check, subject, period, reference)?;
    let report = view(&fact, &resource)?;
    let safe_report = safe(&report)?;
    let valid = ClassifiedResource::new(subject, period, check, reserved(), reference, cfg());
    let duplicate = consume_batch(&report, &safe_report, &[valid, valid])?;
    assert_eq!(duplicate.publications().len(), 1);
    assert_unpriced_bound(
        &duplicate,
        check,
        subject,
        period,
        reference,
        reserved(),
        UnpricedReason::NotAssessed(NotAssessedReason::UnpricedCost),
    );

    let adverse = ClassifiedResource::new(
        subject,
        period,
        check,
        Wec204Evidence {
            end_days_away: Some(31),
            ..reserved()
        },
        reference,
        cfg(),
    );
    assert!(matches!(
        consume_batch(&report, &safe_report, &[valid, adverse]),
        Err(ConsumerError::Intake(IntakeError::ConflictingPublication)),
    ));

    let active = consume_batch(&report, &safe_report, &[adverse])?;
    assert_unpriced_bound(
        &active,
        check,
        subject,
        period,
        reference,
        Wec204Evidence {
            end_days_away: Some(31),
            ..reserved()
        },
        UnpricedReason::NotEligible,
    );
    let recovered = consume_batch(&report, &safe_report, &[valid])?;
    assert_unpriced_bound(
        &recovered,
        check,
        subject,
        period,
        reference,
        reserved(),
        UnpricedReason::NotAssessed(NotAssessedReason::UnpricedCost),
    );
    Ok(())
}

#[test]
fn protection_or_retention_blocks_publication() -> Result<(), Box<dyn Error>> {
    let cases = [
        (
            CheckId::ExpiringReservedCapacity,
            b"ri-0eee1234".as_slice(),
            101,
            Wec204Evidence {
                exclusion: Some(Exclusion::Protection),
                ..reserved()
            },
            UnpricedReason::Excluded(Exclusion::Protection),
        ),
        (
            CheckId::IdleDedicatedHost,
            b"h-0123456789abcdef2".as_slice(),
            102,
            Wec204Evidence {
                exclusion: Some(Exclusion::Retention),
                ..host()
            },
            UnpricedReason::Excluded(Exclusion::Retention),
        ),
    ];
    for (check, subject, period, evidence, reason) in cases {
        let reference = EvidenceReference::from_bytes([period as u8; 32]);
        let (fact, resource) = current_finding(check, subject, period, reference)?;
        let report = view(&fact, &resource)?;
        let safe_report = safe(&report)?;
        let classified =
            ClassifiedResource::new(subject, period, check, evidence, reference, cfg());
        let batch = consume_batch(&report, &safe_report, &[classified])?;
        assert_unpriced_bound(&batch, check, subject, period, reference, evidence, reason);
    }

    Ok(())
}

#[test]
fn live_finding_consumer_rejects_finding_from_another_report() -> Result<(), Box<dyn Error>> {
    let check = CheckId::ExpiringReservedCapacity;
    let subject = b"ri-live-foreign";
    let period = 106;
    let reference = EvidenceReference::from_bytes([period as u8; 32]);
    let (target_fact, target_resource) = current_finding(check, subject, period, reference)?;
    let target = view(&target_fact, &target_resource)?;
    let target_safe = safe(&target)?;

    let (foreign_fact, foreign_resource) = current_finding(check, subject, period, reference)?;
    let foreign = view(&foreign_fact, &foreign_resource)?;
    let foreign_finding = foreign.findings().next().ok_or("missing foreign finding")?;

    assert!(matches!(
        consume_finding(&target, &target_safe, foreign_finding, reserved(), cfg()),
        Err(ConsumerError::UnboundFinding),
    ));
    Ok(())
}

#[test]
fn live_finding_consumer_rejects_adverse_observation_then_recovers() -> Result<(), Box<dyn Error>> {
    let cases = [
        (
            CheckId::ExpiringReservedCapacity,
            b"ri-live-4b01".as_slice(),
            104,
            reserved(),
            Wec204Evidence {
                end_days_away: Some(31),
                ..reserved()
            },
        ),
        (
            CheckId::IdleDedicatedHost,
            b"h-live-0123456789abcdef6".as_slice(),
            105,
            host(),
            Wec204Evidence {
                hours_used_over_lookback: Some(1),
                ..host()
            },
        ),
    ];
    for (check, subject, period, valid_evidence, adverse_evidence) in cases {
        let reference = EvidenceReference::from_bytes([period as u8; 32]);
        let (fact, resource) = current_finding(check, subject, period, reference)?;
        let report = view(&fact, &resource)?;
        let safe_report = safe(&report)?;
        let live = report.findings().next().ok_or("missing current finding")?;

        let valid = consume_finding(&report, &safe_report, live, valid_evidence, cfg())?;
        assert_unpriced_bound(
            &valid,
            check,
            subject,
            period,
            reference,
            valid_evidence,
            UnpricedReason::NotAssessed(NotAssessedReason::UnpricedCost),
        );

        let adverse = consume_finding(&report, &safe_report, live, adverse_evidence, cfg())?;
        assert_unpriced_bound(
            &adverse,
            check,
            subject,
            period,
            reference,
            adverse_evidence,
            UnpricedReason::NotEligible,
        );

        let recovered = consume_finding(&report, &safe_report, live, valid_evidence, cfg())?;
        assert_unpriced_bound(
            &recovered,
            check,
            subject,
            period,
            reference,
            valid_evidence,
            UnpricedReason::NotAssessed(NotAssessedReason::UnpricedCost),
        );
    }
    Ok(())
}

#[test]
fn idle_host_active_counterexample_does_not_reuse_prior_result() -> Result<(), Box<dyn Error>> {
    let check = CheckId::IdleDedicatedHost;
    let subject = b"h-0123456789abcdef5";
    let period = 103;
    let reference = EvidenceReference::from_bytes([103; 32]);
    let (fact, resource) = current_finding(check, subject, period, reference)?;
    let report = view(&fact, &resource)?;
    let safe_report = safe(&report)?;
    let valid = ClassifiedResource::new(subject, period, check, host(), reference, cfg());
    let first = consume_batch(&report, &safe_report, &[valid])?;
    assert_unpriced_bound(
        &first,
        check,
        subject,
        period,
        reference,
        host(),
        UnpricedReason::NotAssessed(NotAssessedReason::UnpricedCost),
    );
    let active_evidence = Wec204Evidence {
        hours_used_over_lookback: Some(1),
        ..host()
    };
    let active = ClassifiedResource::new(subject, period, check, active_evidence, reference, cfg());
    let rejected = consume_batch(&report, &safe_report, &[active])?;
    assert_unpriced_bound(
        &rejected,
        check,
        subject,
        period,
        reference,
        active_evidence,
        UnpricedReason::NotEligible,
    );
    let recovered = consume_batch(&report, &safe_report, &[valid])?;
    assert_unpriced_bound(
        &recovered,
        check,
        subject,
        period,
        reference,
        host(),
        UnpricedReason::NotAssessed(NotAssessedReason::UnpricedCost),
    );
    Ok(())
}

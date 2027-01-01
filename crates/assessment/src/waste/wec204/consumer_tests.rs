use std::error::Error;

use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use proptest::prelude::*;
use proptest::test_runner::{Config as ProptestConfig, RngSeed};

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

use super::savings::{ConsumedBatch, ConsumerError, consume_batch, consume_publications};
use super::*;

fn cfg() -> Wec204Config {
    Wec204Config {
        expiry_horizon_days: 30,
        required_lookback_days: 30,
    }
}

fn observation() -> ObservationEvidence {
    ObservationEvidence {
        lookback_days: Some(30),
        dependency_scope: Some(DependencyScope::AccountRegion),
    }
}

fn reserved() -> Wec204Evidence {
    Wec204Evidence {
        resource_kind: ResourceKind::ReservedCapacityReservation,
        reservation_term_days: Some(365),
        reservation_coverage_complete: Some(true),
        eligible_workload_forecast: Some(0),
        renewal_planned: Some(false),
        end_days_away: Some(10),
        instance_count: 1,
        host_allocated: None,
        host_compliance_exception: None,
        host_disaster_recovery_exception: None,
        running_instances: None,
        host_assignment_history_days: None,
        reserved_monthly_cents: None,
        on_demand_monthly_cents: None,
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
        host_allocated: Some(true),
        host_compliance_exception: Some(false),
        host_disaster_recovery_exception: Some(false),
        running_instances: Some(0),
        host_assignment_history_days: Some(30),
        end_days_away: None,
        instance_count: 1,
        reservation_term_days: None,
        reservation_coverage_complete: None,
        eligible_workload_forecast: None,
        renewal_planned: None,
        reserved_monthly_cents: None,
        on_demand_monthly_cents: None,
        hours_used_over_lookback: None,
        utilization_percent: None,
        utilization_lookback_days: None,
        host_monthly_cents: None,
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
    evidence: Wec204Evidence,
) -> Result<(Finding, ResourceKey), Box<dyn Error>> {
    let reference = evidence.evidence_reference(check);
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
) -> Result<(), Box<dyn Error>> {
    let [Publication::Unpriced(row)] = batch.publications() else {
        return Err(
            std::io::Error::other("consumer must retain an explicit unpriced outcome").into(),
        );
    };
    if row.check() != check
        || row.subject() != subject
        || row.period() != period
        || row.evidence_reference() != reference
        || row.evidence() != evidence
        || row.reason() != reason
        || row
            .resource()
            .map(|resource| resource.id.as_str().as_bytes())
            != Some(subject)
        || batch.savings_csv() != SAVINGS_CSV_HEADER
    {
        return Err(std::io::Error::other(
            "public consumer projection differs from expected evidence",
        )
        .into());
    }
    Ok(())
}

#[test]
fn synthetic_report_binding_retains_explicit_unpriced_policy_result() -> Result<(), Box<dyn Error>>
{
    let cases = [
        (
            CheckId::ExpiringReservedCapacity,
            b"ri-0fed1234".as_slice(),
            70,
            reserved(),
        ),
        (
            CheckId::IdleDedicatedHost,
            b"h-0123456789abcdef6".as_slice(),
            70,
            host(),
        ),
    ];
    for (check, subject, period, evidence) in cases {
        let reference = evidence.evidence_reference(check);
        let (fact, resource) = current_finding(check, subject, period, evidence)?;
        let report = view(&fact, &resource)?;
        let safe_report = safe(&report)?;
        let classified = ClassifiedResource::new_for_resource(
            &resource,
            period,
            check,
            evidence,
            reference,
            cfg(),
        );
        if classified.classification()
            != Classification::Finding(match check {
                CheckId::ExpiringReservedCapacity => FindingReason::ExpiringReservedCapacity,
                CheckId::IdleDedicatedHost => FindingReason::IdleDedicatedHost,
            })
        {
            return Err(
                std::io::Error::other("matching evidence must remain explicitly unpriced").into(),
            );
        }
        let batch = consume_batch(&report, &safe_report, &[classified])?;
        assert_unpriced_bound(
            &batch,
            check,
            subject,
            period,
            reference,
            evidence,
            UnpricedReason::Finding(match check {
                CheckId::ExpiringReservedCapacity => FindingReason::ExpiringReservedCapacity,
                CheckId::IdleDedicatedHost => FindingReason::IdleDedicatedHost,
            }),
        )?;
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 24,
        rng_seed: RngSeed::Fixed(0x5745_4332_3034),
        ..ProptestConfig::default()
    })]

    #[test]
    fn unbound_scalar_prices_never_create_public_consumer_savings(
        first_scalar in 1i128..=1_000_000,
        second_scalar in 1i128..=1_000_000,
    ) {
        for (check, subject, evidence) in [
            (
                CheckId::ExpiringReservedCapacity,
                b"ri-0f123456".as_slice(),
                Wec204Evidence {
                    reserved_monthly_cents: Some(first_scalar),
                    on_demand_monthly_cents: Some(second_scalar),
                    ..reserved()
                },
            ),
            (
                CheckId::IdleDedicatedHost,
                b"h-0123456789abcdef8".as_slice(),
                Wec204Evidence {
                    host_monthly_cents: Some(first_scalar),
                    ..host()
                },
            ),
        ] {
            let period = 111;
            let reference = evidence.evidence_reference(check);
            let (fact, resource) = current_finding(check, subject, period, evidence)
                .map_err(|error| TestCaseError::fail(error.to_string()))?;
            let report = view(&fact, &resource)
                .map_err(|error| TestCaseError::fail(error.to_string()))?;
            let safe_report = safe(&report)
                .map_err(|error| TestCaseError::fail(error.to_string()))?;
            let classified = ClassifiedResource::new_for_resource(
                &resource, period, check, evidence, reference, cfg(),
            );
            let batch = consume_batch(&report, &safe_report, &[classified])
                .map_err(|error| TestCaseError::fail(error.to_string()))?;
            let expected_reason = match check {
                CheckId::ExpiringReservedCapacity => {
                    UnpricedReason::Finding(FindingReason::ExpiringReservedCapacity)
                }
                CheckId::IdleDedicatedHost => {
                    UnpricedReason::Finding(FindingReason::IdleDedicatedHost)
                }
            };
            prop_assert!(matches!(batch.publications(), [Publication::Unpriced(row)]
                if row.reason() == expected_reason));
            prop_assert_eq!(batch.savings_csv(), SAVINGS_CSV_HEADER);
        }
    }
}

#[test]
fn matching_finding_reference_rejects_caller_supplied_metrics() -> Result<(), Box<dyn Error>> {
    let check = CheckId::ExpiringReservedCapacity;
    let subject = b"ri-caller-metrics";
    let period = 79;
    let source_evidence = reserved();
    let reference = source_evidence.evidence_reference(check);
    let (fact, resource) = current_finding(check, subject, period, source_evidence)?;
    let report = view(&fact, &resource)?;
    let safe_report = safe(&report)?;
    let forged_evidence = Wec204Evidence {
        end_days_away: Some(10),
        on_demand_monthly_cents: Some(999),
        observation: ObservationEvidence {
            lookback_days: Some(30),
            dependency_scope: Some(DependencyScope::AccountRegion),
        },
        ..reserved()
    };
    let forged = ClassifiedResource::new_for_resource(
        &resource,
        period,
        check,
        forged_evidence,
        reference,
        cfg(),
    );
    if forged.classification() != Classification::Finding(FindingReason::ExpiringReservedCapacity)
        || !matches!(
            consume_batch(&report, &safe_report, &[forged]),
            Err(ConsumerError::UnboundFinding),
        )
    {
        return Err(std::io::Error::other("forged metrics must be rejected as unbound").into());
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
        let reference = evidence.evidence_reference(check);
        let (fact, resource) = current_finding(check, subject, period, evidence)?;
        let report = view(&fact, &resource)?;
        let safe_report = safe(&report)?;
        let publication = Publication::Priced(Wec204SavingsRow {
            subject,
            resource: None,
            period,
            check,
            evidence,
            evidence_reference: reference,
            monthly_savings,
        });
        if !matches!(
            consume_publications(&report, &safe_report, &[publication]),
            Err(ConsumerError::MissingPriceAuthority),
        ) {
            return Err(std::io::Error::other("unbound scalar prices must be rejected").into());
        }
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
            CheckId::ExpiringReservedCapacity,
            b"ri-0cafe5678".as_slice(),
            76,
            Wec204Evidence {
                end_days_away: Some(-1),
                ..reserved()
            },
            NotAssessedReason::InvalidQuantity,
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
            CheckId::ExpiringReservedCapacity,
            b"ri-0cafe6789".as_slice(),
            78,
            Wec204Evidence {
                observation: ObservationEvidence {
                    lookback_days: Some(30),
                    dependency_scope: None,
                },
                ..reserved()
            },
            NotAssessedReason::MissingDependencyScope,
        ),
        (
            CheckId::IdleDedicatedHost,
            b"h-0123456789abcdef3".as_slice(),
            79,
            Wec204Evidence {
                host_assignment_history_days: Some(13),
                ..host()
            },
            NotAssessedReason::ShortObservationWindow,
        ),
    ];
    for (check, subject, period, evidence, reason) in cases {
        let reference = evidence.evidence_reference(check);
        let (fact, resource) = current_finding(check, subject, period, evidence)?;
        let report = view(&fact, &resource)?;
        let safe_report = safe(&report)?;
        let missing = ClassifiedResource::new_for_resource(
            &resource,
            period,
            check,
            evidence,
            reference,
            cfg(),
        );
        let batch = consume_batch(&report, &safe_report, &[missing])?;
        assert_unpriced_bound(
            &batch,
            check,
            subject,
            period,
            reference,
            evidence,
            UnpricedReason::NotAssessed(reason),
        )?;
    }
    Ok(())
}

#[test]
fn report_scope_and_source_must_bind_to_account_and_policy_id() -> Result<(), Box<dyn Error>> {
    let check = CheckId::ExpiringReservedCapacity;
    let subject = b"ri-0a1b2c3d";
    let reference = reserved().evidence_reference(check);
    let wrong_scope_fact = finding(check, subject, 87, reference, b"service/global")?;
    let resource = key(check, subject)?;
    let wrong_scope_view = view(&wrong_scope_fact, &resource)?;
    let safe_wrong_scope_view = safe(&wrong_scope_view)?;
    let classified =
        ClassifiedResource::new_for_resource(&resource, 87, check, reserved(), reference, cfg());
    if !matches!(
        consume_batch(&wrong_scope_view, &safe_wrong_scope_view, &[classified]),
        Err(ConsumerError::UnboundFinding),
    ) {
        return Err(std::io::Error::other("wrong account scope must be rejected").into());
    }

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
    if !matches!(
        consume_batch(&wrong_source_view, &safe_report, &[classified]),
        Err(ConsumerError::UnboundFinding),
    ) {
        return Err(std::io::Error::other("wrong evidence source must be rejected").into());
    }

    let host_subject = b"h-0123456789abcdef0";
    let host_reference = host().evidence_reference(CheckId::IdleDedicatedHost);
    let mut west_host = key(CheckId::IdleDedicatedHost, host_subject)?;
    west_host.region = Region::parse("us-west-2")?;
    let host_finding = finding(
        CheckId::IdleDedicatedHost,
        host_subject,
        88,
        host_reference,
        b"aws/123456789012",
    )?;
    let west_view = view(&host_finding, &west_host)?;
    let safe_west_view = safe(&west_view)?;
    let east_host = key(CheckId::IdleDedicatedHost, host_subject)?;
    let east_classified = ClassifiedResource::new_for_resource(
        &east_host,
        88,
        CheckId::IdleDedicatedHost,
        host(),
        host_reference,
        cfg(),
    );
    if !matches!(
        consume_batch(&west_view, &safe_west_view, &[east_classified]),
        Err(ConsumerError::UnboundFinding),
    ) {
        return Err(std::io::Error::other("different resource regions must not bind").into());
    }
    Ok(())
}

#[test]
fn duplicate_retry_is_idempotent_and_valid_then_adverse_batch_is_atomic()
-> Result<(), Box<dyn Error>> {
    let check = CheckId::ExpiringReservedCapacity;
    let subject = b"ri-0def4321";
    let period = 94;
    let evidence = reserved();
    let reference = evidence.evidence_reference(check);
    let (fact, resource) = current_finding(check, subject, period, evidence)?;
    let report = view(&fact, &resource)?;
    let safe_report = safe(&report)?;
    let valid = ClassifiedResource::new_for_resource(
        &resource,
        period,
        check,
        reserved(),
        reference,
        cfg(),
    );
    let retry = consume_batch(&report, &safe_report, &[valid, valid])?;
    assert_unpriced_bound(
        &retry,
        check,
        subject,
        period,
        reference,
        reserved(),
        UnpricedReason::Finding(FindingReason::ExpiringReservedCapacity),
    )?;

    let adverse_evidence = Wec204Evidence {
        end_days_away: Some(31),
        ..reserved()
    };
    let contradictory = ClassifiedResource::new_for_resource(
        &resource,
        period,
        check,
        adverse_evidence,
        reference,
        cfg(),
    );
    if !matches!(
        consume_batch(&report, &safe_report, &[valid, contradictory]),
        Err(ConsumerError::Intake(IntakeError::ConflictingPublication)),
    ) {
        return Err(std::io::Error::other(
            "conflicting measurements with the same identity must be rejected",
        )
        .into());
    }
    let adverse = ClassifiedResource::new_for_resource(
        &resource,
        period,
        check,
        adverse_evidence,
        adverse_evidence.evidence_reference(check),
        cfg(),
    );
    let accepted = consume_batch(&report, &safe_report, &[valid])?;
    let mixed = consume_batch(&report, &safe_report, &[valid, adverse])?;
    if mixed.publications() != accepted.publications() {
        return Err(
            std::io::Error::other("valid evidence must survive an adverse mixed batch").into(),
        );
    }

    let active = consume_batch(&report, &safe_report, &[adverse])?;
    if !active.publications().is_empty() || active.savings_csv() != SAVINGS_CSV_HEADER {
        return Err(
            std::io::Error::other("active evidence must not publish a result or savings").into(),
        );
    }
    let resolved_accepted = consume_batch(&report, &safe_report, &[valid])?;
    assert_unpriced_bound(
        &resolved_accepted,
        check,
        subject,
        period,
        reference,
        reserved(),
        UnpricedReason::Finding(FindingReason::ExpiringReservedCapacity),
    )?;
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
        let reference = evidence.evidence_reference(check);
        let (fact, resource) = current_finding(check, subject, period, evidence)?;
        let report = view(&fact, &resource)?;
        let safe_report = safe(&report)?;
        let classified = ClassifiedResource::new_for_resource(
            &resource,
            period,
            check,
            evidence,
            reference,
            cfg(),
        );
        let batch = consume_batch(&report, &safe_report, &[classified])?;
        assert_unpriced_bound(&batch, check, subject, period, reference, evidence, reason)?;
    }

    Ok(())
}

#[test]
fn excluded_publication_for_resource_absent_from_view_is_unbound() -> Result<(), Box<dyn Error>> {
    let check = CheckId::ExpiringReservedCapacity;
    let view_subject = b"ri-0aaa1111";
    let classified_subject = b"ri-0bbb2222";
    let period = 201;
    let evidence = Wec204Evidence {
        exclusion: Some(Exclusion::Protection),
        ..reserved()
    };
    let reference = evidence.evidence_reference(check);
    let (fact, view_resource) = current_finding(check, view_subject, period, evidence)?;
    let report = view(&fact, &view_resource)?;
    let safe_report = safe(&report)?;
    let classified_resource = key(check, classified_subject)?;
    let classified = ClassifiedResource::new_for_resource(
        &classified_resource,
        period,
        check,
        evidence,
        reference,
        cfg(),
    );
    match consume_batch(&report, &safe_report, &[classified]) {
        Err(ConsumerError::UnboundFinding) => Ok(()),
        _ => Err(std::io::Error::other(
            "excluded publication for resource absent from view must yield UnboundFinding",
        )
        .into()),
    }
}

#[test]
fn synthetic_host_classifier_active_counterexample_does_not_reuse_prior_result()
-> Result<(), Box<dyn Error>> {
    let check = CheckId::IdleDedicatedHost;
    let subject = b"h-0123456789abcdef5";
    let period = 103;
    let evidence = host();
    let reference = evidence.evidence_reference(check);
    let (fact, resource) = current_finding(check, subject, period, evidence)?;
    let report = view(&fact, &resource)?;
    let safe_report = safe(&report)?;
    let valid =
        ClassifiedResource::new_for_resource(&resource, period, check, host(), reference, cfg());
    if valid.classification() != Classification::Finding(FindingReason::IdleDedicatedHost) {
        return Err(std::io::Error::other("host evidence must remain explicitly unpriced").into());
    }
    let accepted = consume_batch(&report, &safe_report, &[valid])?;
    assert_unpriced_bound(
        &accepted,
        check,
        subject,
        period,
        reference,
        host(),
        UnpricedReason::Finding(FindingReason::IdleDedicatedHost),
    )?;
    let retry = consume_batch(&report, &safe_report, &[valid, valid])?;
    assert_unpriced_bound(
        &retry,
        check,
        subject,
        period,
        reference,
        host(),
        UnpricedReason::Finding(FindingReason::IdleDedicatedHost),
    )?;
    let missing_observation = Wec204Evidence {
        observation: ObservationEvidence {
            lookback_days: None,
            dependency_scope: Some(DependencyScope::AccountRegion),
        },
        ..host()
    };
    let missing = ClassifiedResource::new_for_resource(
        &resource,
        period,
        check,
        missing_observation,
        reference,
        cfg(),
    );
    if valid.classification() != Classification::Finding(FindingReason::IdleDedicatedHost) {
        return Err(std::io::Error::other(
            "valid result must remain stable before missing observation",
        )
        .into());
    }
    if missing.classification()
        != Classification::NotAssessed(NotAssessedReason::MissingObservation)
    {
        return Err(
            std::io::Error::other("missing observation must stay explicitly unknown").into(),
        );
    }
    let missing_batch = consume_batch(&report, &safe_report, &[missing])?;
    if !missing_batch.publications().is_empty() || missing_batch.savings_csv() != SAVINGS_CSV_HEADER
    {
        return Err(std::io::Error::other(
            "missing observations must not publish results or savings",
        )
        .into());
    }
    let accepted_after_missing = consume_batch(&report, &safe_report, &[valid])?;
    assert_unpriced_bound(
        &accepted_after_missing,
        check,
        subject,
        period,
        reference,
        host(),
        UnpricedReason::Finding(FindingReason::IdleDedicatedHost),
    )?;
    let active_evidence = Wec204Evidence {
        running_instances: Some(1),
        ..host()
    };
    let active_reference = active_evidence.evidence_reference(check);
    let active = ClassifiedResource::new_for_resource(
        &resource,
        period,
        check,
        active_evidence,
        active_reference,
        cfg(),
    );
    let rejected = consume_batch(&report, &safe_report, &[active])?;
    if !rejected.publications().is_empty() || rejected.savings_csv() != SAVINGS_CSV_HEADER {
        return Err(
            std::io::Error::other("active evidence must not publish a result or savings").into(),
        );
    }
    if valid.classification() != Classification::Finding(FindingReason::IdleDedicatedHost) {
        return Err(
            std::io::Error::other("later active evidence must not alter classification").into(),
        );
    }
    let accepted_after_active = consume_batch(&report, &safe_report, &[valid])?;
    assert_unpriced_bound(
        &accepted_after_active,
        check,
        subject,
        period,
        reference,
        host(),
        UnpricedReason::Finding(FindingReason::IdleDedicatedHost),
    )?;
    Ok(())
}

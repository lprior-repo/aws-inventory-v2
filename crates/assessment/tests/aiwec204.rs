//! External regression coverage for the deployed WEC204 policy API.
//!
//! These cases deliberately use the same report, redaction, and savings
//! consumer boundary as a caller. The exact reservation-horizon and host-
//! utilization boundaries stay explicit unpriced outcomes; adjacent active
//! observations do not become recommendations.

use std::error::Error;

use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    ReasonCode,
};
use inventory_assessment::evidence::view::{
    AssessmentView, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator, SectionInput,
    SectionStatus, ViewBuilder,
};
use inventory_assessment::report::csv::savings::SAVINGS_CSV_HEADER;
use inventory_assessment::report::redaction::{RedactionPolicy, ShareSafeReport, share_view};
use inventory_assessment::waste::wec204::savings::{
    ConsumedBatch, ConsumerError, SavingsAmountBuffer, consume_batch, render_classified,
};
use inventory_assessment::waste::wec204::{
    CheckId, Classification, ClassifiedResource, DependencyScope, Exclusion, IntakeError,
    NotAssessedReason, ObservationEvidence, Publication, ResourceKind, UnpricedReason,
    Wec204Config, Wec204Evidence,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

const OBSERVED_AT_MS: u64 = 1_735_689_600_000;

fn config() -> Wec204Config {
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

fn reserved_at(end_days_away: i128) -> Wec204Evidence {
    Wec204Evidence {
        resource_kind: ResourceKind::ReservedCapacityReservation,
        end_days_away: Some(end_days_away),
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

fn host_at(utilization_percent: i128) -> Wec204Evidence {
    Wec204Evidence {
        resource_kind: ResourceKind::DedicatedHost,
        end_days_away: None,
        instance_count: 1,
        reserved_monthly_cents: None,
        on_demand_monthly_cents: None,
        hours_used_over_lookback: Some(0),
        utilization_percent: Some(utilization_percent),
        utilization_lookback_days: Some(14),
        host_monthly_cents: Some(500),
        observation: observation(),
        exclusion: None,
    }
}

fn evidence_source(check: CheckId) -> &'static [u8] {
    match check {
        CheckId::ExpiringReservedCapacity => b"ec2://DescribeReservedInstances",
        CheckId::IdleDedicatedHost => b"ec2://DescribeHosts",
    }
}

fn resource_key(check: CheckId, subject: &[u8]) -> Result<ResourceKey, Box<dyn Error>> {
    let kind = match check {
        CheckId::ExpiringReservedCapacity => "AWS::ApiOnly::Ec2ReservedInstance",
        CheckId::IdleDedicatedHost => "AWS::EC2::Host",
    };
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse(kind)?,
        id: ResourceId::parse(std::str::from_utf8(subject)?)?,
    })
}

/// Build a current deployed-resource finding with the exact source and policy
/// identity required by the production report-binding check.
fn deployed_finding(
    check: CheckId,
    subject: &[u8],
    period: u64,
    reference: EvidenceReference,
) -> Result<(Finding, ResourceKey), Box<dyn Error>> {
    let envelope = Envelope::new(
        EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?,
        CoverageClass::Fresh,
        ReasonCode::None,
        OBSERVED_AT_MS,
        1000,
        AmountBasis::Gross {
            usd_micros: 4_000_000,
        },
    )?;
    let finding = Finding::new(
        check.as_str().as_bytes(),
        b"1",
        subject,
        evidence_source(check),
        reference,
        period,
        envelope,
    )?;
    Ok((finding, resource_key(check, subject)?))
}

fn assessment_view<'a>(
    fact: &'a Finding,
    resource: &'a ResourceKey,
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    let source = fact.evidence_source();
    let coverage = [ResourceCoverageEvidence::new(
        resource,
        Eligibility::Eligible,
        true,
        source,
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
        source_links: &[(resource, source)],
        scope_explanations: &[],
        observed_at_ms: OBSERVED_AT_MS,
    })?;
    Ok(builder.finish())
}

fn resource_key_in_account(
    check: CheckId,
    subject: &[u8],
    account: &str,
) -> Result<ResourceKey, Box<dyn Error>> {
    let mut resource = resource_key(check, subject)?;
    resource.account = AccountId::parse(account)?;
    Ok(resource)
}

fn deployed_finding_in_account(
    check: CheckId,
    subject: &[u8],
    period: u64,
    reference: EvidenceReference,
    account: &str,
) -> Result<(Finding, ResourceKey), Box<dyn Error>> {
    let scope = format!("aws/{account}");
    let envelope = Envelope::new(
        EvidenceContext::known(Eligibility::Eligible, scope.as_bytes())?,
        CoverageClass::Fresh,
        ReasonCode::None,
        OBSERVED_AT_MS,
        1000,
        AmountBasis::Gross {
            usd_micros: 4_000_000,
        },
    )?;
    let finding = Finding::new(
        check.as_str().as_bytes(),
        b"1",
        subject,
        evidence_source(check),
        reference,
        period,
        envelope,
    )?;
    Ok((finding, resource_key_in_account(check, subject, account)?))
}

fn assessment_view_for_two<'a>(
    first: &'a Finding,
    first_resource: &'a ResourceKey,
    second: &'a Finding,
    second_resource: &'a ResourceKey,
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    let source = first.evidence_source();
    let findings = [first, second];
    let coverage = [
        ResourceCoverageEvidence::new(first_resource, Eligibility::Eligible, true, source),
        ResourceCoverageEvidence::new(second_resource, Eligibility::Eligible, true, source),
    ];
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "wec204",
        status: SectionStatus::Complete,
        findings: &findings,
        eligible_resources: ResourceDenominator::Known {
            eligible: 2,
            observed: 2,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        resource_coverage: &coverage,
        expected_scopes: ScopeDenominator::Known { expected: 0 },
        scope_outcomes: &[],
        source_links: &[(first_resource, source), (second_resource, source)],
        scope_explanations: &[],
        observed_at_ms: OBSERVED_AT_MS,
    })?;
    Ok(builder.finish())
}

fn share_report<'a>(report: &AssessmentView<'a>) -> Result<ShareSafeReport<'a>, Box<dyn Error>> {
    let accounts: [AccountId; 0] = [];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let policy = RedactionPolicy::new(&accounts, &resources, &contacts).with_cost_consent();
    Ok(share_view(report, &policy)?)
}

fn assert_unpriced_projection(
    batch: &ConsumedBatch<'_>,
    check: CheckId,
    subject: &[u8],
    period: u64,
    reference: EvidenceReference,
    evidence: Wec204Evidence,
    reason: UnpricedReason,
) {
    let [Publication::Unpriced(row)] = batch.publications() else {
        panic!("the public consumer must retain an explicit unpriced row");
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
fn same_local_id_in_distinct_accounts_keeps_separate_publications() -> Result<(), Box<dyn Error>> {
    let check = CheckId::IdleDedicatedHost;
    let subject = b"h-shared-0123456789abcdef";
    let period = 88;
    let reference = EvidenceReference::from_bytes([88; 32]);
    let (first, first_resource) =
        deployed_finding_in_account(check, subject, period, reference, "123456789012")?;
    let (second, second_resource) =
        deployed_finding_in_account(check, subject, period, reference, "210987654321")?;
    let report = assessment_view_for_two(&first, &first_resource, &second, &second_resource)?;
    let safe_report = share_report(&report)?;
    let first_classified = ClassifiedResource::new_for_resource(
        &first_resource,
        period,
        check,
        host_at(5),
        reference,
        config(),
    );
    let second_classified = ClassifiedResource::new_for_resource(
        &second_resource,
        period,
        check,
        host_at(5),
        reference,
        config(),
    );

    // Same scoped publication retry collapses; the other account does not.
    let repeated = consume_batch(
        &report,
        &safe_report,
        &[first_classified, first_classified, second_classified],
    )?;
    assert_eq!(repeated.publications().len(), 2);
    for (publication, expected) in repeated
        .publications()
        .iter()
        .zip([&first_resource, &second_resource])
    {
        let Publication::Unpriced(row) = publication else {
            panic!("unpriced assessment must stay explicit");
        };
        assert_eq!(row.subject(), subject);
        assert_eq!(row.resource(), Some(expected));
    }

    for pair in [
        [first_classified, second_classified],
        [second_classified, first_classified],
    ] {
        let batch = consume_batch(&report, &safe_report, &pair)?;
        assert_eq!(batch.publications().len(), 2);
        let resources: Vec<_> = batch
            .publications()
            .iter()
            .map(|publication| match publication {
                Publication::Unpriced(row) => row.resource().expect("bound full resource identity"),
                Publication::Priced(_) => panic!("unpriced observation cannot be priced"),
            })
            .collect();
        assert!(resources.contains(&&first_resource));
        assert!(resources.contains(&&second_resource));
    }

    let adverse = ClassifiedResource::new_for_resource(
        &first_resource,
        period,
        check,
        host_at(6),
        reference,
        config(),
    );
    for pair in [[first_classified, adverse], [adverse, first_classified]] {
        assert!(matches!(
            consume_batch(&report, &safe_report, &pair),
            Err(ConsumerError::Intake(IntakeError::ConflictingPublication))
        ));
    }
    let adverse_only = consume_batch(&report, &safe_report, &[adverse])?;
    assert!(
        matches!(adverse_only.publications()[0], Publication::Unpriced(row)
        if row.resource() == Some(&first_resource))
    );
    let recovered = consume_batch(&report, &safe_report, &[first_classified])?;
    assert!(
        matches!(recovered.publications()[0], Publication::Unpriced(row)
        if row.resource() == Some(&first_resource))
    );
    Ok(())
}

#[test]
fn deployed_boundaries_and_neighbors_survive_the_public_consumer_flow() -> Result<(), Box<dyn Error>>
{
    let horizon = reserved_at(30);
    let (horizon_finding, horizon_resource) = deployed_finding(
        CheckId::ExpiringReservedCapacity,
        b"ri-at-horizon",
        103,
        EvidenceReference::from_bytes([103; 32]),
    )?;
    let horizon_classified = ClassifiedResource::new_for_resource(
        &horizon_resource,
        103,
        CheckId::ExpiringReservedCapacity,
        horizon,
        EvidenceReference::from_bytes([103; 32]),
        config(),
    );
    assert_eq!(
        horizon_classified.classification(),
        Classification::NotAssessed(NotAssessedReason::UnpricedCost),
    );
    let horizon_report = assessment_view(&horizon_finding, &horizon_resource)?;
    let horizon_safe_report = share_report(&horizon_report)?;
    let horizon_batch =
        consume_batch(&horizon_report, &horizon_safe_report, &[horizon_classified])?;
    assert_unpriced_projection(
        &horizon_batch,
        CheckId::ExpiringReservedCapacity,
        b"ri-at-horizon",
        103,
        EvidenceReference::from_bytes([103; 32]),
        horizon,
        UnpricedReason::NotAssessed(NotAssessedReason::UnpricedCost),
    );
    assert_eq!(
        consume_batch(
            &horizon_report,
            &horizon_safe_report,
            &[horizon_classified, horizon_classified]
        )?
        .publications()
        .len(),
        1,
    );
    let cases = [
        (
            CheckId::ExpiringReservedCapacity,
            b"ri-0fed1234".as_slice(),
            70u64,
            reserved_at(30),
            reserved_at(31),
        ),
        (
            CheckId::IdleDedicatedHost,
            b"h-0123456789abcdef6".as_slice(),
            71u64,
            host_at(5),
            host_at(6),
        ),
    ];

    for (check, subject, period, valid_evidence, adverse_evidence) in cases {
        let reference = EvidenceReference::from_bytes([period as u8; 32]);
        let (fact, resource) = deployed_finding(check, subject, period, reference)?;
        let report = assessment_view(&fact, &resource)?;
        let safe_report = share_report(&report)?;
        let valid = ClassifiedResource::new_for_resource(
            &resource,
            period,
            check,
            valid_evidence,
            reference,
            config(),
        );
        let adverse = ClassifiedResource::new_for_resource(
            &resource,
            period,
            check,
            adverse_evidence,
            reference,
            config(),
        );

        assert_eq!(
            valid.classification(),
            Classification::NotAssessed(NotAssessedReason::UnpricedCost)
        );
        let initial = consume_batch(&report, &safe_report, &[valid])?;
        assert_unpriced_projection(
            &initial,
            check,
            subject,
            period,
            reference,
            valid_evidence,
            UnpricedReason::NotAssessed(NotAssessedReason::UnpricedCost),
        );

        // An exact retry is one publication, including its evidence and CSV
        // projection; it does not create a second recommendation.
        let repeated = consume_batch(&report, &safe_report, &[valid, valid])?;
        assert_eq!(repeated.publications().len(), 1);
        assert_unpriced_projection(
            &repeated,
            check,
            subject,
            period,
            reference,
            valid_evidence,
            UnpricedReason::NotAssessed(NotAssessedReason::UnpricedCost),
        );

        // The adjacent observation is active, not a savings result. Mixing it
        // with the valid observation for the same key fails atomically.
        assert_eq!(adverse.classification(), Classification::NotEligible);
        assert!(matches!(
            consume_batch(&report, &safe_report, &[valid, adverse]),
            Err(ConsumerError::Intake(IntakeError::ConflictingPublication))
        ));
        let active = consume_batch(&report, &safe_report, &[adverse])?;
        assert_unpriced_projection(
            &active,
            check,
            subject,
            period,
            reference,
            adverse_evidence,
            UnpricedReason::NotEligible,
        );

        // A later valid observation recovers without reusing the adverse row.
        let recovered = consume_batch(&report, &safe_report, &[valid])?;
        assert_unpriced_projection(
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
fn rejected_deployed_observations_do_not_reuse_prior_publication() -> Result<(), Box<dyn Error>> {
    let cases = [
        (
            CheckId::ExpiringReservedCapacity,
            b"ri-0a0b0c0d".as_slice(),
            92u64,
            reserved_at(30),
            Wec204Evidence {
                observation: ObservationEvidence {
                    lookback_days: None,
                    dependency_scope: Some(DependencyScope::AccountRegion),
                },
                ..reserved_at(30)
            },
            Wec204Evidence {
                end_days_away: Some(31),
                ..reserved_at(30)
            },
            NotAssessedReason::MissingObservation,
        ),
        (
            CheckId::IdleDedicatedHost,
            b"h-0123456789abcdef7".as_slice(),
            93u64,
            host_at(5),
            Wec204Evidence {
                observation: ObservationEvidence {
                    lookback_days: Some(14),
                    dependency_scope: None,
                },
                ..host_at(5)
            },
            Wec204Evidence {
                hours_used_over_lookback: Some(1),
                ..host_at(5)
            },
            NotAssessedReason::MissingDependencyScope,
        ),
    ];

    for (
        check,
        subject,
        period,
        valid_evidence,
        missing_evidence,
        active_evidence,
        missing_reason,
    ) in cases
    {
        let reference = EvidenceReference::from_bytes([period as u8; 32]);
        let (fact, resource) = deployed_finding(check, subject, period, reference)?;
        let report = assessment_view(&fact, &resource)?;
        let safe_report = share_report(&report)?;

        let valid = ClassifiedResource::new_for_resource(
            &resource,
            period,
            check,
            valid_evidence,
            reference,
            config(),
        );
        let valid_batch = consume_batch(&report, &safe_report, &[valid])?;
        assert_unpriced_projection(
            &valid_batch,
            check,
            subject,
            period,
            reference,
            valid_evidence,
            UnpricedReason::NotAssessed(NotAssessedReason::UnpricedCost),
        );

        let missing = ClassifiedResource::new_for_resource(
            &resource,
            period,
            check,
            missing_evidence,
            reference,
            config(),
        );
        let missing_batch = consume_batch(&report, &safe_report, &[missing])?;
        assert_unpriced_projection(
            &missing_batch,
            check,
            subject,
            period,
            reference,
            missing_evidence,
            UnpricedReason::NotAssessed(missing_reason),
        );

        let active = ClassifiedResource::new_for_resource(
            &resource,
            period,
            check,
            active_evidence,
            reference,
            config(),
        );
        let active_batch = consume_batch(&report, &safe_report, &[active])?;
        assert_unpriced_projection(
            &active_batch,
            check,
            subject,
            period,
            reference,
            active_evidence,
            UnpricedReason::NotEligible,
        );

        let recovered = consume_batch(&report, &safe_report, &[valid])?;
        assert_unpriced_projection(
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
fn legacy_scalar_amounts_never_render_through_public_savings_api() -> Result<(), Box<dyn Error>> {
    let cases = [
        (
            CheckId::ExpiringReservedCapacity,
            b"ri-0f00ba12".as_slice(),
            90u64,
            Wec204Evidence {
                reserved_monthly_cents: Some(i128::MAX),
                on_demand_monthly_cents: Some(1),
                ..reserved_at(30)
            },
        ),
        (
            CheckId::IdleDedicatedHost,
            b"h-0123456789abcdef4".as_slice(),
            91u64,
            Wec204Evidence {
                host_monthly_cents: Some(i128::MAX),
                ..host_at(5)
            },
        ),
    ];

    for (check, subject, period, evidence) in cases {
        let reference = EvidenceReference::from_bytes([period as u8; 32]);
        let classified =
            ClassifiedResource::new(subject, period, check, evidence, reference, config());
        let mut buffer = SavingsAmountBuffer::new();
        assert!(render_classified(&classified, &mut buffer).is_none());

        let (fact, resource) = deployed_finding(check, subject, period, reference)?;
        let report = assessment_view(&fact, &resource)?;
        let safe_report = share_report(&report)?;
        let batch = consume_batch(&report, &safe_report, &[classified])?;
        assert_unpriced_projection(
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
fn protection_and_retention_are_explicit_through_both_public_policy_ids()
-> Result<(), Box<dyn Error>> {
    for exclusion in [Exclusion::Protection, Exclusion::Retention] {
        let cases = [
            (
                CheckId::ExpiringReservedCapacity,
                b"ri-0eee1234".as_slice(),
                80u64,
                reserved_at(30),
            ),
            (
                CheckId::IdleDedicatedHost,
                b"h-0123456789abcdef2".as_slice(),
                81u64,
                host_at(5),
            ),
        ];
        for (check, subject, period, base_evidence) in cases {
            let evidence = Wec204Evidence {
                exclusion: Some(exclusion),
                ..base_evidence
            };
            let reference = EvidenceReference::from_bytes([period as u8; 32]);
            let (fact, resource) = deployed_finding(check, subject, period, reference)?;
            let report = assessment_view(&fact, &resource)?;
            let safe_report = share_report(&report)?;
            let classified = ClassifiedResource::new_for_resource(
                &resource,
                period,
                check,
                evidence,
                reference,
                config(),
            );
            assert_eq!(
                classified.classification(),
                Classification::Excluded(exclusion)
            );
            let batch = consume_batch(&report, &safe_report, &[classified])?;
            assert_unpriced_projection(
                &batch,
                check,
                subject,
                period,
                reference,
                evidence,
                UnpricedReason::Excluded(exclusion),
            );
        }
    }
    Ok(())
}

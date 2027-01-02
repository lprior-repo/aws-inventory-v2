#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use std::error::Error;
use std::fmt::Debug;
use std::io;

use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    ReasonCode,
};
use inventory_assessment::evidence::view::{
    AssessmentView, FindingResourceBinding, ResourceCoverageEvidence, ResourceDenominator,
    ScopeDenominator, SectionInput, SectionStatus, ViewBuilder,
};
use inventory_assessment::report::csv::savings::SAVINGS_CSV_HEADER;
use inventory_assessment::report::redaction::{RedactionPolicy, ShareSafeReport, share_view};
use inventory_assessment::waste::wec204::savings::{
    ConsumedBatch, SavingsAmountBuffer, consume_batch, render_classified,
};
use inventory_assessment::waste::wec204::{
    CheckId, Classification, ClassifiedResource, DependencyScope, Exclusion, FindingReason,
    NoFindingReason, NotAssessedReason, ObservationEvidence, Publication, ResourceKind,
    UnpricedReason, Wec204Config, Wec204Evidence,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

const OBSERVED_AT_MS: u64 = 1_735_689_600_000;

fn config() -> Wec204Config {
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

fn reserved_at(end_days_away: i128) -> Wec204Evidence {
    Wec204Evidence {
        resource_kind: ResourceKind::ReservedCapacityReservation,
        reservation_term_days: Some(365),
        reservation_coverage_complete: Some(true),
        eligible_workload_forecast: Some(0),
        renewal_planned: Some(false),
        end_days_away: Some(end_days_away),
        instance_count: 1,
        host_allocated: None,
        host_compliance_exception: None,
        host_disaster_recovery_exception: None,
        running_instances: None,
        host_assignment_history_days: None,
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
        host_allocated: Some(true),
        host_compliance_exception: Some(false),
        host_disaster_recovery_exception: Some(false),
        running_instances: Some(0),
        host_assignment_history_days: Some(30),
        end_days_away: None,
        reservation_term_days: None,
        reservation_coverage_complete: None,
        eligible_workload_forecast: None,
        renewal_planned: None,
        instance_count: 1,
        reserved_monthly_cents: None,
        on_demand_monthly_cents: None,
        hours_used_over_lookback: Some(0),
        utilization_percent: Some(utilization_percent),
        utilization_lookback_days: Some(30),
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

fn deployed_finding(
    check: CheckId,
    subject: &[u8],
    period: u64,
    reference: EvidenceReference,
) -> Result<(Finding, ResourceKey), Box<dyn Error>> {
    let envelope = Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
        context: EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?,
        coverage_class: CoverageClass::Fresh,
        reason_code: ReasonCode::None,
        observed_at_ms: OBSERVED_AT_MS,
        confidence_permille: 1000,
        amount_basis: AmountBasis::Gross {
            usd_micros: 4_000_000,
        },
    })?;
    let finding = Finding::new(&inventory_assessment::evidence::fact::FindingInput {
        rule_id: check.as_str().as_bytes(),
        rule_version: b"1",
        subject_key: subject,
        evidence_source: evidence_source(check),
        evidence_reference: reference,
        period,
        envelope,
    })?;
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
    let envelope = Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
        context: EvidenceContext::known(Eligibility::Eligible, scope.as_bytes())?,
        coverage_class: CoverageClass::Fresh,
        reason_code: ReasonCode::None,
        observed_at_ms: OBSERVED_AT_MS,
        confidence_permille: 1000,
        amount_basis: AmountBasis::Gross {
            usd_micros: 4_000_000,
        },
    })?;
    let finding = Finding::new(&inventory_assessment::evidence::fact::FindingInput {
        rule_id: check.as_str().as_bytes(),
        rule_version: b"1",
        subject_key: subject,
        evidence_source: evidence_source(check),
        evidence_reference: reference,
        period,
        envelope,
    })?;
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
    let bindings = [
        FindingResourceBinding::new(first, first_resource),
        FindingResourceBinding::new(second, second_resource),
    ];
    let mut builder = ViewBuilder::new();
    builder.add_section_with_finding_resources(
        SectionInput {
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
        },
        &bindings,
    )?;
    Ok(builder.finish())
}

fn share_report<'a>(report: &AssessmentView<'a>) -> Result<ShareSafeReport<'a>, Box<dyn Error>> {
    let accounts: [AccountId; 0] = [];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let policy = RedactionPolicy::new(&accounts, &resources, &contacts).with_cost_consent();
    Ok(share_view(report, &policy)?)
}

fn require(condition: bool, context: &'static str) -> Result<(), Box<dyn Error>> {
    if condition {
        Ok(())
    } else {
        Err(io::Error::other(context).into())
    }
}

fn require_eq<T: Debug + PartialEq>(
    actual: T,
    expected: T,
    context: &'static str,
) -> Result<(), Box<dyn Error>> {
    if actual == expected {
        Ok(())
    } else {
        Err(io::Error::other(format!("{context}: expected {expected:?}, got {actual:?}")).into())
    }
}

fn require_unpriced_projection(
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
            io::Error::other("the public consumer must retain an explicit unpriced row").into(),
        );
    };
    require_eq(row.check(), check, "unpriced check")?;
    require_eq(row.subject(), subject, "unpriced subject")?;
    require_eq(row.period(), period, "unpriced period")?;
    require_eq(
        row.evidence_reference(),
        reference,
        "unpriced evidence reference",
    )?;
    require_eq(row.evidence(), evidence, "unpriced evidence")?;
    require_eq(row.reason(), reason, "unpriced reason")?;
    require_eq(
        row.resource()
            .map(|resource| resource.id.as_str().as_bytes()),
        Some(subject),
        "unpriced resource identity",
    )?;
    require_eq(batch.savings_csv(), SAVINGS_CSV_HEADER, "empty savings CSV")
}

#[test]
fn same_local_id_in_distinct_accounts_keeps_separate_publications() -> Result<(), Box<dyn Error>> {
    let check = CheckId::IdleDedicatedHost;
    let subject = b"h-shared-0123456789abcdef";
    let period = 88;
    let evidence = host_at(5);
    let reference = evidence.evidence_reference(check);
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

    let deduplicated = consume_batch(
        &report,
        &safe_report,
        &[first_classified, first_classified, second_classified],
    )?;
    require_eq(
        deduplicated.publications().len(),
        2,
        "distinct account publications",
    )?;
    for (expected_resource, classified) in [
        (&first_resource, first_classified),
        (&second_resource, second_classified),
    ] {
        let row = deduplicated
            .publications()
            .iter()
            .find_map(|publication| match publication {
                Publication::Unpriced(row) if row.resource() == Some(expected_resource) => {
                    Some(row)
                }
                Publication::Priced(_) | Publication::Unpriced(_) => None,
            })
            .ok_or_else(|| {
                io::Error::other("the consumer must bind each result to its deployed resource")
            })?;
        require_eq(
            row.evidence(),
            classified.evidence(),
            "bound account evidence",
        )?;
        require_eq(
            row.reason(),
            UnpricedReason::Finding(FindingReason::IdleDedicatedHost),
            "bound account reason",
        )?;
    }
    require_eq(
        deduplicated.savings_csv(),
        SAVINGS_CSV_HEADER,
        "deduplicated CSV",
    )?;
    for pair in [
        [first_classified, second_classified],
        [second_classified, first_classified],
    ] {
        let batch = consume_batch(&report, &safe_report, &pair)?;
        require_eq(
            batch.publications().len(),
            2,
            "both account results survive retry",
        )?;
        require_eq(batch.savings_csv(), SAVINGS_CSV_HEADER, "retry CSV")?;
        require(
            batch.publications().iter().all(|publication| matches!(
                publication,
                Publication::Unpriced(row)
                    if row.reason() == UnpricedReason::Finding(match check {
                        CheckId::ExpiringReservedCapacity => FindingReason::ExpiringReservedCapacity,
                        CheckId::IdleDedicatedHost => FindingReason::IdleDedicatedHost,
                    })
            )),
            "retry results remain unpriced",
        )?;
    }

    let adverse_evidence = Wec204Evidence {
        running_instances: Some(1),
        ..host_at(5)
    };
    let adverse = ClassifiedResource::new_for_resource(
        &first_resource,
        period,
        check,
        adverse_evidence,
        adverse_evidence.evidence_reference(check),
        config(),
    );
    for pair in [[first_classified, adverse], [adverse, first_classified]] {
        let batch = consume_batch(&report, &safe_report, &pair)?;
        require_eq(
            batch.publications().len(),
            1,
            "conflicting observations deduplicate",
        )?;
        require(
            matches!(
                batch.publications(),
                [Publication::Unpriced(row)]
                    if row.reason() == UnpricedReason::Finding(FindingReason::IdleDedicatedHost)
                        && row.resource() == Some(&first_resource)
            ),
            "valid finding wins conflicting observation",
        )?;
    }
    let adverse_batch = consume_batch(&report, &safe_report, &[adverse])?;
    require(
        adverse_batch.publications().is_empty(),
        "adverse evidence has no publication",
    )?;
    require_eq(
        adverse_batch.savings_csv(),
        SAVINGS_CSV_HEADER,
        "adverse batch CSV",
    )?;
    let accepted = consume_batch(&report, &safe_report, &[first_classified])?;
    require_unpriced_projection(
        &accepted,
        check,
        subject,
        period,
        reference,
        host_at(5),
        UnpricedReason::Finding(FindingReason::IdleDedicatedHost),
    )?;
    Ok(())
}

#[test]
fn deployed_boundaries_and_neighbors_survive_the_public_consumer_flow() -> Result<(), Box<dyn Error>>
{
    let horizon = reserved_at(30);
    let horizon_reference = horizon.evidence_reference(CheckId::ExpiringReservedCapacity);
    let (horizon_finding, horizon_resource) = deployed_finding(
        CheckId::ExpiringReservedCapacity,
        b"ri-at-horizon",
        103,
        horizon_reference,
    )?;
    let horizon_classified = ClassifiedResource::new_for_resource(
        &horizon_resource,
        103,
        CheckId::ExpiringReservedCapacity,
        horizon,
        horizon.evidence_reference(CheckId::ExpiringReservedCapacity),
        config(),
    );
    require_eq(
        horizon_classified.classification(),
        Classification::Finding(FindingReason::ExpiringReservedCapacity),
        "horizon classification",
    )?;
    let horizon_report = assessment_view(&horizon_finding, &horizon_resource)?;
    let horizon_safe_report = share_report(&horizon_report)?;
    let horizon_batch =
        consume_batch(&horizon_report, &horizon_safe_report, &[horizon_classified])?;
    require_unpriced_projection(
        &horizon_batch,
        CheckId::ExpiringReservedCapacity,
        b"ri-at-horizon",
        103,
        horizon_reference,
        horizon,
        UnpricedReason::Finding(FindingReason::ExpiringReservedCapacity),
    )?;
    let horizon_retry = consume_batch(
        &horizon_report,
        &horizon_safe_report,
        &[horizon_classified, horizon_classified],
    )?;
    require_unpriced_projection(
        &horizon_retry,
        CheckId::ExpiringReservedCapacity,
        b"ri-at-horizon",
        103,
        horizon_reference,
        horizon,
        UnpricedReason::Finding(FindingReason::ExpiringReservedCapacity),
    )?;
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
            Wec204Evidence {
                running_instances: Some(1),
                ..host_at(5)
            },
        ),
    ];

    for (check, subject, period, valid_evidence, adverse_evidence) in cases {
        let reference = valid_evidence.evidence_reference(check);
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
        let adverse_reference = adverse_evidence.evidence_reference(check);
        let adverse = ClassifiedResource::new_for_resource(
            &resource,
            period,
            check,
            adverse_evidence,
            adverse_reference,
            config(),
        );

        require_eq(
            valid.classification(),
            Classification::Finding(match check {
                CheckId::ExpiringReservedCapacity => FindingReason::ExpiringReservedCapacity,
                CheckId::IdleDedicatedHost => FindingReason::IdleDedicatedHost,
            }),
            "valid observation classification",
        )?;
        let accepted = consume_batch(&report, &safe_report, &[valid])?;
        require_unpriced_projection(
            &accepted,
            check,
            subject,
            period,
            reference,
            valid_evidence,
            UnpricedReason::Finding(match check {
                CheckId::ExpiringReservedCapacity => FindingReason::ExpiringReservedCapacity,
                CheckId::IdleDedicatedHost => FindingReason::IdleDedicatedHost,
            }),
        )?;

        let retry = consume_batch(&report, &safe_report, &[valid, valid])?;
        require_unpriced_projection(
            &retry,
            check,
            subject,
            period,
            reference,
            valid_evidence,
            UnpricedReason::Finding(match check {
                CheckId::ExpiringReservedCapacity => FindingReason::ExpiringReservedCapacity,
                CheckId::IdleDedicatedHost => FindingReason::IdleDedicatedHost,
            }),
        )?;

        require_eq(
            adverse.classification(),
            Classification::NoFinding(NoFindingReason::PredicateFalse),
            "adverse classification",
        )?;
        let mixed = consume_batch(&report, &safe_report, &[valid, adverse])?;
        require_eq(
            mixed.publications(),
            accepted.publications(),
            "mixed batch preserves valid result",
        )?;
        let preserved = consume_batch(&report, &safe_report, &[valid])?;
        require_unpriced_projection(
            &preserved,
            check,
            subject,
            period,
            reference,
            valid_evidence,
            UnpricedReason::Finding(match check {
                CheckId::ExpiringReservedCapacity => FindingReason::ExpiringReservedCapacity,
                CheckId::IdleDedicatedHost => FindingReason::IdleDedicatedHost,
            }),
        )?;
        let active = consume_batch(&report, &safe_report, &[adverse])?;
        require(
            active.publications().is_empty(),
            "active evidence has no publication",
        )?;
        require_eq(active.savings_csv(), SAVINGS_CSV_HEADER, "active batch CSV")?;

        let accepted = consume_batch(&report, &safe_report, &[valid])?;
        require_unpriced_projection(
            &accepted,
            check,
            subject,
            period,
            reference,
            valid_evidence,
            UnpricedReason::Finding(match check {
                CheckId::ExpiringReservedCapacity => FindingReason::ExpiringReservedCapacity,
                CheckId::IdleDedicatedHost => FindingReason::IdleDedicatedHost,
            }),
        )?;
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
                    lookback_days: Some(30),
                    dependency_scope: None,
                },
                ..host_at(5)
            },
            Wec204Evidence {
                running_instances: Some(1),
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
        let reference = valid_evidence.evidence_reference(check);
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
        let accepted = consume_batch(&report, &safe_report, &[valid])?;
        require_unpriced_projection(
            &accepted,
            check,
            subject,
            period,
            reference,
            valid_evidence,
            UnpricedReason::Finding(match check {
                CheckId::ExpiringReservedCapacity => FindingReason::ExpiringReservedCapacity,
                CheckId::IdleDedicatedHost => FindingReason::IdleDedicatedHost,
            }),
        )?;

        let missing_reference = missing_evidence.evidence_reference(check);
        let (missing_fact, missing_resource) =
            deployed_finding(check, subject, period, missing_reference)?;
        let missing_report = assessment_view(&missing_fact, &missing_resource)?;
        let missing_safe_report = share_report(&missing_report)?;
        let missing = ClassifiedResource::new_for_resource(
            &missing_resource,
            period,
            check,
            missing_evidence,
            missing_reference,
            config(),
        );
        let missing_batch = consume_batch(&missing_report, &missing_safe_report, &[missing])?;
        require_unpriced_projection(
            &missing_batch,
            check,
            subject,
            period,
            missing_evidence.evidence_reference(check),
            missing_evidence,
            UnpricedReason::NotAssessed(missing_reason),
        )?;

        let active = ClassifiedResource::new_for_resource(
            &resource,
            period,
            check,
            active_evidence,
            active_evidence.evidence_reference(check),
            config(),
        );
        let active_batch = consume_batch(&report, &safe_report, &[active])?;
        require(
            active_batch.publications().is_empty(),
            "active evidence has no publication",
        )?;
        require_eq(
            active_batch.savings_csv(),
            SAVINGS_CSV_HEADER,
            "active batch CSV",
        )?;

        let accepted = consume_batch(&report, &safe_report, &[valid])?;
        require_unpriced_projection(
            &accepted,
            check,
            subject,
            period,
            reference,
            valid_evidence,
            UnpricedReason::Finding(match check {
                CheckId::ExpiringReservedCapacity => FindingReason::ExpiringReservedCapacity,
                CheckId::IdleDedicatedHost => FindingReason::IdleDedicatedHost,
            }),
        )?;
    }
    Ok(())
}

#[test]
fn mismatched_deployed_observation_window_is_preserved_as_unknown() -> Result<(), Box<dyn Error>> {
    let check = CheckId::IdleDedicatedHost;
    let subject = b"h-mismatched-window";
    let period = 94;
    let evidence = Wec204Evidence {
        observation: ObservationEvidence {
            lookback_days: Some(13),
            ..observation()
        },
        ..host_at(5)
    };
    let reference = evidence.evidence_reference(check);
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
    require_eq(
        classified.classification(),
        Classification::NotAssessed(NotAssessedReason::ShortObservationWindow),
        "mismatched-window classification",
    )?;
    let batch = consume_batch(&report, &safe_report, &[classified])?;
    require_unpriced_projection(
        &batch,
        check,
        subject,
        period,
        reference,
        evidence,
        UnpricedReason::NotAssessed(NotAssessedReason::ShortObservationWindow),
    )?;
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
        let reference = evidence.evidence_reference(check);
        let (fact, resource) = deployed_finding(check, subject, period, reference)?;
        let classified = ClassifiedResource::new_for_resource(
            &resource,
            period,
            check,
            evidence,
            reference,
            config(),
        );
        let mut buffer = SavingsAmountBuffer::new();
        require(
            render_classified(&classified, &mut buffer).is_none(),
            "legacy scalar amounts are not rendered",
        )?;

        let report = assessment_view(&fact, &resource)?;
        let safe_report = share_report(&report)?;
        let batch = consume_batch(&report, &safe_report, &[classified])?;
        require_unpriced_projection(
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

#[test]
fn protection_and_retention_are_explicit_through_both_public_policy_ids()
-> Result<(), Box<dyn Error>> {
    for exclusion in [
        Exclusion::Protection,
        Exclusion::Retention,
        Exclusion::ReservedHost,
    ] {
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
            let reference = evidence.evidence_reference(check);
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
            require_eq(
                classified.classification(),
                Classification::Excluded(exclusion),
                "protected resource classification",
            )?;
            let batch = consume_batch(&report, &safe_report, &[classified])?;
            require_unpriced_projection(
                &batch,
                check,
                subject,
                period,
                reference,
                evidence,
                UnpricedReason::Excluded(exclusion),
            )?;
        }
    }
    Ok(())
}

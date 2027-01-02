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

use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    ReasonCode,
};
use inventory_assessment::evidence::view::{
    AssessmentView, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator,
    ScopeExplanation, ScopeOutcomeEvidence, SectionInput, SectionStatus, ViewBuilder,
};
use inventory_assessment::report::filter::{
    FilterDimension, FilterError, LifecycleState, LifecycleStateError, ReportFilter,
    ResourceMetadata,
};
use inventory_core::inventory::{
    AccountId, Kind, OperationId, Region, ResourceId, ResourceKey, ScopeKey, ScopeOutcome,
    ServiceId,
};
use proptest::prelude::*;

fn key(account: &str, region: &str, id: &str) -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse(account)?,
        region: Region::parse(region)?,
        kind: Kind::parse("AWS::EC2::Instance")?,
        id: ResourceId::parse(id)?,
    })
}

fn scope(resource: &ResourceKey, service: &str) -> Result<ScopeKey, Box<dyn Error>> {
    Ok(ScopeKey::new(
        resource.account.clone(),
        resource.region.clone(),
        ServiceId::parse(service)?,
        OperationId::parse("DescribeInstances")?,
        Some(resource.clone()),
    )?)
}

fn finding(key: &ResourceKey, evidence: &[u8]) -> Result<Finding, Box<dyn Error>> {
    let account_scope = format!("aws/{}", key.account.as_str());
    let context = EvidenceContext::known(Eligibility::Eligible, account_scope.as_bytes())?;
    let envelope = Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
        context,
        coverage_class: CoverageClass::Fresh,
        reason_code: ReasonCode::None,
        observed_at_ms: 1_735_689_600_000,
        confidence_permille: 1000,
        amount_basis: AmountBasis::Gross { usd_micros: 42 },
    })?;
    Ok(Finding::new(
        &inventory_assessment::evidence::fact::FindingInput {
            rule_id: b"aws.ec2.cost",
            rule_version: b"1",
            subject_key: key.id.as_str().as_bytes(),
            evidence_source: evidence,
            evidence_reference: EvidenceReference::from_bytes([1; 32]),
            period: 7,
            envelope,
        },
    )?)
}

fn findings(keys: &[ResourceKey; 5], source: &[u8]) -> Result<Box<[Finding; 5]>, Box<dyn Error>> {
    let [first, second, third, fourth, fifth] = keys;
    Ok(vec![
        finding(first, source)?,
        finding(second, source)?,
        finding(third, source)?,
        finding(fourth, source)?,
        finding(fifth, source)?,
    ]
    .into_boxed_slice()
    .try_into()
    .map_err(|_| "expected exactly five findings")?)
}

fn scopes(keys: &[ResourceKey; 5]) -> Result<[ScopeKey; 5], Box<dyn Error>> {
    let [first, second, third, fourth, fifth] = keys;
    Ok([
        scope(first, "ec2")?,
        scope(second, "ec2")?,
        scope(third, "ec2")?,
        scope(fourth, "s3")?,
        scope(fifth, "ec2")?,
    ])
}

fn assemble_view<'a>(
    keys: &'a [ResourceKey; 5],
    findings: &'a [Finding; 5],
    scopes: &'a [ScopeKey; 5],
    explanations: &'a [ScopeExplanation<'a>; 5],
    source: &'a [u8],
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    let coverage = keys
        .iter()
        .map(|key| ResourceCoverageEvidence::new(key, Eligibility::Eligible, true, source))
        .collect::<Vec<_>>();
    let [first, second, third, fourth, fifth] = scopes;
    let outcomes = [
        ScopeOutcomeEvidence::new(first, ScopeOutcome::Unobserved, source),
        ScopeOutcomeEvidence::new(second, ScopeOutcome::Failed, source),
        ScopeOutcomeEvidence::new(third, ScopeOutcome::Partial, source),
        ScopeOutcomeEvidence::new(fourth, ScopeOutcome::Inaccessible, source),
        ScopeOutcomeEvidence::new(fifth, ScopeOutcome::Unsupported, source),
    ];
    let finding_refs = findings.each_ref();
    let links = keys.iter().map(|key| (key, source)).collect::<Vec<_>>();
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "inventory",
        status: SectionStatus::Partial,
        findings: &finding_refs,
        eligible_resources: ResourceDenominator::Known {
            eligible: 5,
            observed: 5,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        resource_coverage: &coverage,
        expected_scopes: ScopeDenominator::Known { expected: 5 },
        scope_outcomes: &outcomes,
        source_links: &links,
        scope_explanations: explanations,
        observed_at_ms: 11,
    })?;
    Ok(builder.finish())
}

fn with_fixture(
    callback: impl for<'view, 'data> FnOnce(
        &'view AssessmentView<'data>,
        &'data [ResourceKey; 5],
        &'data [ResourceMetadata<'data>; 5],
        &'data ServiceId,
    ) -> Result<(), Box<dyn Error>>,
) -> Result<(), Box<dyn Error>> {
    let keys = [
        key("123456789012", "us-east-1", "i-0abc1234")?,
        key("210987654321", "us-east-1", "i-00000001")?,
        key("123456789012", "eu-west-1", "i-00000002")?,
        key("123456789012", "us-east-1", "i-00000003")?,
        key("123456789012", "us-east-1", "i-00000004")?,
    ];
    let source = b"inventory://partial";
    let findings = findings(&keys, source)?;
    let scopes = scopes(&keys)?;
    let [first, second, third, fourth, fifth] = &scopes;
    let explanations = [
        ScopeExplanation::new(ScopeOutcome::Unobserved, first, source, b"not observed"),
        ScopeExplanation::new(ScopeOutcome::Failed, second, source, b"source failed"),
        ScopeExplanation::new(ScopeOutcome::Partial, third, source, b"partial result"),
        ScopeExplanation::new(ScopeOutcome::Inaccessible, fourth, source, b"access denied"),
        ScopeExplanation::new(ScopeOutcome::Unsupported, fifth, source, b"unsupported"),
    ];
    let view = assemble_view(&keys, &findings, &scopes, &explanations, source)?;
    let ec2 = ServiceId::parse("ec2")?;
    let s3 = ServiceId::parse("s3")?;
    let active = LifecycleState::new("active")?;
    let retired = LifecycleState::new("retired")?;
    let [first_ref, second_ref, third_ref, fourth_ref, fifth_ref] = &keys;
    let metadata = [
        ResourceMetadata::new(first_ref, Some(&ec2), Some(active)),
        ResourceMetadata::new(second_ref, Some(&ec2), Some(active)),
        ResourceMetadata::new(third_ref, Some(&ec2), Some(active)),
        ResourceMetadata::new(fourth_ref, Some(&s3), Some(active)),
        ResourceMetadata::new(fifth_ref, Some(&ec2), Some(retired)),
    ];
    callback(&view, &keys, &metadata, &ec2)
}

#[test]
fn selectors_cover_every_dimension_and_consuming_projection_preserves_unknown_evidence()
-> Result<(), Box<dyn Error>> {
    with_fixture(|view, keys, metadata, _| {
        let before = inventory_assessment::report::json::encode(view)?;
        let active = LifecycleState::new("active")?;
        let filter = ReportFilter::new(
            Some("123456789012"),
            Some("us-east-1"),
            Some("ec2"),
            Some(active),
        )?;
        let projected = filter.project(view, metadata)?;
        let section = projected.sections().first().ok_or("section missing")?;
        assert_eq!(section.resource_coverage().len(), 1);
        let coverage = section
            .resource_coverage()
            .first()
            .ok_or("filtered resource missing")?;
        let finding = section
            .findings()
            .first()
            .ok_or("filtered finding missing")?;
        let outcome = section
            .scope_outcomes()
            .first()
            .ok_or("filtered scope missing")?;
        let explanation = section
            .scope_explanations()
            .first()
            .ok_or("filtered explanation missing")?;
        let expected = keys.first().ok_or("fixture key missing")?;
        assert_eq!(coverage.resource(), expected);
        assert_eq!(section.source_links().len(), 1);
        assert_eq!(
            section
                .source_links()
                .first()
                .ok_or("filtered source link missing")?
                .resource(),
            expected
        );
        assert_eq!(section.findings().len(), 1);
        assert_eq!(finding.resource(), expected);
        assert_eq!(outcome.outcome(), ScopeOutcome::Unobserved);
        assert_eq!(section.scope_explanations().len(), 1);
        assert_eq!(explanation.explanation(), b"not observed");
        assert!(!section.is_green());
        assert!(!projected.is_green());
        assert_eq!(inventory_assessment::report::json::encode(view)?, before);
        Ok(())
    })
}

#[test]
fn scope_service_mismatch_never_detaches_parent_evidence() -> Result<(), Box<dyn Error>> {
    let resource = key("123456789012", "us-east-1", "i-closure")?;
    let source: &[u8] = b"inventory://closure";
    let finding = finding(&resource, source)?;
    let scope = scope(&resource, "s3")?;
    let explanation =
        ScopeExplanation::new(ScopeOutcome::Unobserved, &scope, source, b"not observed");
    let coverage = [ResourceCoverageEvidence::new(
        &resource,
        Eligibility::Eligible,
        true,
        source,
    )];
    let findings = [&finding];
    let outcomes = [ScopeOutcomeEvidence::new(
        &scope,
        ScopeOutcome::Unobserved,
        source,
    )];
    let links: [(&ResourceKey, &[u8]); 1] = [(&resource, &source[..])];
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "closure",
        status: SectionStatus::Partial,
        findings: &findings,
        eligible_resources: ResourceDenominator::Known {
            eligible: 1,
            observed: 1,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        resource_coverage: &coverage,
        expected_scopes: ScopeDenominator::Known { expected: 1 },
        scope_outcomes: &outcomes,
        source_links: &links,
        scope_explanations: &[explanation],
        observed_at_ms: 21,
    })?;
    let view = builder.finish();
    let ec2 = ServiceId::parse("ec2")?;
    let lifecycle = LifecycleState::new("active")?;
    let metadata = [ResourceMetadata::new(
        &resource,
        Some(&ec2),
        Some(lifecycle),
    )];
    let scope_only = ReportFilter::new(None, None, Some("s3"), None)?.project(&view, &metadata)?;
    let section = scope_only
        .sections()
        .first()
        .ok_or("filtered section missing")?;
    assert!(section.scope_outcomes().is_empty());
    assert!(section.scope_explanations().is_empty());
    assert!(section.resource_coverage().is_empty());
    assert!(section.findings().is_empty());
    assert!(section.source_links().is_empty());
    let resource_only =
        ReportFilter::new(None, None, Some("ec2"), None)?.project(&view, &metadata)?;
    let next_section = resource_only
        .sections()
        .first()
        .ok_or("filtered section missing")?;
    assert!(next_section.scope_outcomes().is_empty());
    assert!(next_section.scope_explanations().is_empty());
    assert_eq!(next_section.resource_coverage().len(), 1);
    assert_eq!(next_section.findings().len(), 1);
    assert_eq!(next_section.source_links().len(), 1);
    assert_eq!(
        next_section
            .source_links()
            .first()
            .ok_or("parent link missing")?
            .resource(),
        &resource
    );
    Ok(())
}

#[test]
fn source_link_only_rows_report_missing_selector_metadata() -> Result<(), Box<dyn Error>> {
    let resource = key("123456789012", "us-east-1", "i-link-only")?;
    let source: &[u8] = b"inventory://link-only";
    let links = [(&resource, source)];
    let coverage = [ResourceCoverageEvidence::new(
        &resource,
        Eligibility::Eligible,
        true,
        source,
    )];
    let outcomes: [ScopeOutcomeEvidence<'_>; 0] = [];
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "link-only",
        status: SectionStatus::Partial,
        findings: &[],
        eligible_resources: ResourceDenominator::Known {
            eligible: 1,
            observed: 1,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        resource_coverage: &coverage,
        expected_scopes: ScopeDenominator::Unknown,
        scope_outcomes: &outcomes,
        source_links: &links,
        scope_explanations: &[],
        observed_at_ms: 18,
    })?;
    let view = builder.finish();
    let filtered = ReportFilter::new(None, None, Some("ec2"), None)?.project(&view, &[])?;
    let section = filtered
        .sections()
        .first()
        .ok_or("filtered section missing")?;
    assert_eq!(section.source_links().len(), 1);
    assert_eq!(
        section
            .source_links()
            .first()
            .ok_or("source link missing")?
            .resource(),
        &resource
    );
    let unknowns = filtered.unknown_resources();
    assert_eq!(unknowns.len(), 1);
    let unknown = unknowns.first().ok_or("unknown resource missing")?;
    assert_eq!(unknown.section_id(), "link-only");
    assert_eq!(unknown.resource(), &resource);
    assert!(unknown.dimensions().contains(FilterDimension::Service));
    assert!(unknown.dimensions().contains(FilterDimension::Lifecycle));
    assert!(!unknown.dimensions().contains(FilterDimension::Account));
    assert!(!unknown.dimensions().contains(FilterDimension::Region));
    assert!(filtered.unknown_scopes().is_empty());
    assert!(section.scope_outcomes().is_empty());
    Ok(())
}

#[test]
fn scope_metadata_service_does_not_override_scope_service() -> Result<(), Box<dyn Error>> {
    let resource = key("123456789012", "us-east-1", "i-scope-unknown")?;
    let source: &[u8] = b"inventory://scope-unknown";
    let ec2_scope = scope(&resource, "ec2")?;
    let outcome = ScopeOutcomeEvidence::new(&ec2_scope, ScopeOutcome::Unobserved, source);
    let explanation =
        ScopeExplanation::new(ScopeOutcome::Unobserved, &ec2_scope, source, b"not queried");
    let coverage = [ResourceCoverageEvidence::new(
        &resource,
        Eligibility::Unknown,
        false,
        source,
    )];
    let link: (&ResourceKey, &[u8]) = (&resource, source);
    let links = [link];
    let metadata = [ResourceMetadata::new(
        &resource,
        None,
        Some(LifecycleState::new("active")?),
    )];
    let parent_scope = scope(&resource, "s3")?;
    let parent_outcome = ScopeOutcomeEvidence::new(&parent_scope, ScopeOutcome::Unobserved, source);
    let parent_explanation = ScopeExplanation::new(
        ScopeOutcome::Unobserved,
        &parent_scope,
        source,
        b"not queried",
    );
    let outcomes = [outcome, parent_outcome];
    let explanations = [explanation, parent_explanation];
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "scope-unknown",
        status: SectionStatus::Partial,
        findings: &[],
        eligible_resources: ResourceDenominator::Unknown,
        default_resources: ResourceDenominator::Unknown,
        resource_coverage: &coverage,
        expected_scopes: ScopeDenominator::Known { expected: 2 },
        scope_outcomes: &outcomes,
        source_links: &links,
        scope_explanations: &explanations,
        observed_at_ms: 19,
    })?;
    let view = builder.finish();
    let ec2 = ReportFilter::new(None, None, Some("ec2"), None)?.project(&view, &metadata)?;
    let section = ec2.sections().first().ok_or("section missing")?;
    assert_eq!(section.scope_outcomes().len(), 1);
    assert_eq!(
        section
            .scope_outcomes()
            .first()
            .ok_or("scope missing")?
            .scope(),
        &ec2_scope
    );
    assert_eq!(section.scope_explanations().len(), 1);
    assert_eq!(section.resource_coverage().len(), 1);
    assert!(ec2.unknown_scopes().is_empty());
    assert!(ec2.unknown_resources().iter().any(|unknown| {
        unknown.resource() == &resource && unknown.dimensions().contains(FilterDimension::Service)
    }));
    let s3 = ReportFilter::new(None, None, Some("s3"), None)?.project(&view, &metadata)?;
    let resolved_section = s3.sections().first().ok_or("section missing")?;
    assert_eq!(resolved_section.scope_outcomes().len(), 1);
    assert_eq!(
        resolved_section
            .scope_outcomes()
            .first()
            .ok_or("scope missing")?
            .scope(),
        &parent_scope
    );
    assert_eq!(resolved_section.scope_explanations().len(), 1);
    assert_eq!(resolved_section.resource_coverage().len(), 1);
    assert!(s3.unknown_resources().iter().any(|unknown| {
        unknown.resource() == &resource && unknown.dimensions().contains(FilterDimension::Service)
    }));
    Ok(())
}

#[test]
fn empty_projection_preserves_nonpartial_source_statuses() -> Result<(), Box<dyn Error>> {
    let resource = key("123456789012", "us-east-1", "i-status")?;
    let source: &[u8] = b"inventory://status";
    let statuses = [
        SectionStatus::Complete,
        SectionStatus::Partial,
        SectionStatus::Unknown,
        SectionStatus::Unavailable,
    ];
    for (index, status) in statuses.into_iter().enumerate() {
        let id = match index {
            0 => "complete",
            1 => "partial",
            2 => "unknown",
            _ => "unavailable",
        };
        let complete = status == SectionStatus::Complete;
        let eligibility = if complete {
            Eligibility::Eligible
        } else {
            Eligibility::Unknown
        };
        let coverage = [ResourceCoverageEvidence::new(
            &resource,
            eligibility,
            complete,
            source,
        )];
        let link: (&ResourceKey, &[u8]) = (&resource, source);
        let links = [link];
        let (eligible_resources, default_resources) = if complete {
            (
                ResourceDenominator::Known {
                    eligible: 1,
                    observed: 1,
                },
                ResourceDenominator::Known {
                    eligible: 0,
                    observed: 0,
                },
            )
        } else {
            (ResourceDenominator::Unknown, ResourceDenominator::Unknown)
        };
        let expected_eligible = eligible_resources;
        let expected_defaults = default_resources;
        let mut builder = ViewBuilder::new();
        builder.add_section(SectionInput {
            id,
            status,
            findings: &[],
            eligible_resources,
            default_resources,
            resource_coverage: &coverage,
            expected_scopes: ScopeDenominator::Known { expected: 0 },
            scope_outcomes: &[],
            source_links: &links,
            scope_explanations: &[],
            observed_at_ms: 17,
        })?;
        let view = builder.finish();
        let filtered =
            ReportFilter::new(Some("210987654321"), None, None, None)?.project(&view, &[])?;
        let section = filtered
            .sections()
            .first()
            .ok_or("status section missing")?;
        assert_eq!(section.source_status(), status);
        assert_eq!(section.source_eligible_resources(), expected_eligible);
        assert_eq!(section.source_default_resources(), expected_defaults);
        assert_eq!(section.source_unknown_resources(), u32::from(!complete));
        assert_eq!(filtered.source_was_green(), complete);
        assert!(!filtered.is_green());
        assert!(section.resource_coverage().is_empty());
        assert!(section.findings().is_empty());
        assert!(section.scope_outcomes().is_empty());
        assert!(section.scope_explanations().is_empty());
        assert!(section.source_links().is_empty());
    }
    Ok(())
}

#[test]
fn empty_selectors_preserve_all_rows_and_missing_metadata_remains_explicit()
-> Result<(), Box<dyn Error>> {
    with_fixture(|view, _, metadata, _| {
        let filtered = ReportFilter::new(None, None, None, None)?.project(view, metadata)?;
        let source = view.section("inventory").ok_or("source section missing")?;
        let section = filtered
            .sections()
            .first()
            .ok_or("filtered section missing")?;
        assert_eq!(section.resource_coverage(), source.resource_coverage());
        assert_eq!(section.scope_outcomes(), source.scope_outcomes());
        assert_eq!(section.scope_explanations(), source.scope_explanations());
        assert_eq!(section.findings().len(), source.findings().len());
        assert_eq!(section.source_links().len(), source.source_links().len());
        assert_eq!(
            section
                .source_links()
                .first()
                .ok_or("source link missing")?
                .resource(),
            source
                .source_links()
                .first()
                .ok_or("source link missing")?
                .resource()
        );
        assert_eq!(
            section.source_eligible_resources(),
            source.eligible_resources()
        );
        assert_eq!(
            section.source_default_resources(),
            source.default_resources()
        );
        assert_eq!(section.source_expected_scopes(), source.expected_scopes());
        assert_eq!(section.source_status(), source.status());
        assert_eq!(
            section.source_scope_counts(),
            (
                source.complete_scopes(),
                source.partial_scopes(),
                source.unavailable_scopes(),
                source.unknown_scopes(),
            )
        );
        assert_eq!(filtered.source_was_green(), view.is_green());
        assert!(!filtered.had_rejected_sections());
        assert!(!filtered.coverage_is_recomputed());
        assert!(!filtered.is_green());
        Ok(())
    })?;
    with_fixture(|view, keys, metadata, _| {
        let incomplete = metadata.get(..1).ok_or("fixture metadata missing")?;
        let filtered = ReportFilter::new(None, None, None, None)?.project(view, incomplete)?;
        let adjacent = keys.get(1).ok_or("fixture key missing")?;
        let unknowns = filtered.unknown_resources();
        assert_eq!(unknowns.len(), 4);
        for resource in keys.get(1..).ok_or("fixture key range missing")? {
            assert_eq!(
                unknowns
                    .iter()
                    .filter(|unknown| unknown.resource() == resource)
                    .count(),
                1
            );
            assert!(
                unknowns
                    .iter()
                    .find(|unknown| unknown.resource() == resource)
                    .ok_or("unknown resource missing")?
                    .dimensions()
                    .contains(FilterDimension::Lifecycle)
            );
        }
        assert!(unknowns.iter().any(|unknown| {
            unknown.resource() == adjacent
                && unknown.dimensions().contains(FilterDimension::Service)
                && unknown.dimensions().contains(FilterDimension::Lifecycle)
        }));
        Ok(())
    })
}

#[test]
fn malformed_or_conflicting_input_rejects_after_success_and_empty_intersection_recovers()
-> Result<(), Box<dyn Error>> {
    assert_eq!(
        ReportFilter::new(Some("bad-account"), None, None, None),
        Err(FilterError::InvalidSelector {
            dimension: FilterDimension::Account
        }),
    );
    assert_eq!(
        ReportFilter::new(None, Some("bad region"), None, None),
        Err(FilterError::InvalidSelector {
            dimension: FilterDimension::Region
        }),
    );
    assert_eq!(
        ReportFilter::new(None, None, Some("bad service"), None),
        Err(FilterError::InvalidSelector {
            dimension: FilterDimension::Service
        }),
    );
    assert_eq!(LifecycleState::new(""), Err(LifecycleStateError::Empty));
    assert_eq!(
        LifecycleState::new(&"x".repeat(129)),
        Err(LifecycleStateError::TooLong {
            actual_bytes: 129,
            max_bytes: 128
        }),
    );
    assert!(LifecycleState::new(&"x".repeat(128)).is_ok());
    assert_eq!(
        LifecycleState::new("\n"),
        Err(LifecycleStateError::ControlCharacter),
    );
    with_fixture(|view, keys, metadata, s3| {
        let valid = ReportFilter::new(Some("123456789012"), None, None, None)?;
        assert_eq!(
            valid
                .project(view, metadata)?
                .sections()
                .first()
                .ok_or("section missing")?
                .resource_coverage()
                .len(),
            4
        );
        assert_eq!(
            ReportFilter::new(None, None, Some("bad service"), None),
            Err(FilterError::InvalidSelector {
                dimension: FilterDimension::Service
            }),
        );
        assert_eq!(
            valid
                .project(view, metadata)?
                .sections()
                .first()
                .ok_or("section missing after rejected selector")?
                .resource_coverage()
                .len(),
            4
        );
        let original = *metadata.first().ok_or("fixture metadata missing")?;
        let duplicate = [original; 2];
        assert_eq!(
            valid.project(view, &duplicate),
            Err(FilterError::DuplicateMetadata)
        );
        let first_resource = keys.first().ok_or("fixture resource missing")?;
        let active = LifecycleState::new("active")?;
        let conflict = [
            original,
            ResourceMetadata::new(first_resource, Some(s3), Some(active)),
        ];
        let conflict_error = valid.project(view, &conflict).map(|_| ());
        assert_eq!(conflict_error, Err(FilterError::DuplicateMetadata));
        let foreign = key("123456789012", "us-east-1", "i-not-in-view")?;
        let unbound = [ResourceMetadata::new(&foreign, Some(s3), None)];
        let unbound_error = valid.project(view, &unbound).map(|_| ());
        assert_eq!(unbound_error, Err(FilterError::MetadataWithoutResource));
        let empty = ReportFilter::new(Some("123456789012"), Some("ap-south-1"), None, None)?;
        let empty_result = empty.project(view, metadata)?;
        let empty_section = empty_result.sections().first().ok_or("section missing")?;
        assert!(empty_section.resource_coverage().is_empty());
        assert!(empty_section.findings().is_empty());
        assert!(empty_section.scope_outcomes().is_empty());
        assert!(empty_section.scope_explanations().is_empty());
        assert!(empty_section.source_links().is_empty());
        let source = view.sections().first().ok_or("source section missing")?;
        assert_eq!(
            empty_section.source_eligible_resources(),
            source.eligible_resources()
        );
        assert_eq!(empty_section.source_status(), source.status());
        assert_eq!(
            empty_section.source_scope_counts(),
            (
                source.complete_scopes(),
                source.partial_scopes(),
                source.unavailable_scopes(),
                source.unknown_scopes(),
            )
        );
        assert!(!empty_result.is_green());
        assert_eq!(empty_result.source_was_green(), view.is_green());
        assert!(!empty_result.had_rejected_sections());
        assert_eq!(
            valid
                .project(view, metadata)?
                .sections()
                .first()
                .ok_or("section missing after recovery")?
                .resource_coverage()
                .len(),
            4
        );
        Ok(())
    })
}

proptest! {
    #[test]
    fn exact_account_filter_includes_its_rows_and_excludes_the_adjacent_account(
        selected in prop_oneof![Just("123456789012"), Just("210987654321")],
    ) {
        let actual = std::cell::Cell::new(0usize);
        with_fixture(|view, _, metadata, _| {
            let filter = ReportFilter::new(Some(selected), None, None, None)?;
            let result = filter.project(view, metadata)?;
            let section = result.sections().first().ok_or("filtered section missing")?;
            actual.set(section.resource_coverage().len());
            Ok(())
        }).map_err(|error| TestCaseError::fail(error.to_string()))?;
        prop_assert_eq!(actual.get(), if selected == "123456789012" { 4 } else { 1 });
    }
}

#[test]
fn missing_metadata_across_many_large_sections_projects_quickly() -> Result<(), Box<dyn Error>> {
    const SECTIONS: usize = 16;
    const RESOURCES: usize = 4096;
    let keys = (0..RESOURCES)
        .map(|index| key("123456789012", "us-east-1", &format!("i-{index:08x}")))
        .collect::<Result<Vec<_>, _>>()?;
    let source: &[u8] = b"inventory://scale";
    let coverage = keys
        .iter()
        .map(|key| ResourceCoverageEvidence::new(key, Eligibility::Eligible, true, source))
        .collect::<Vec<_>>();
    let links = keys.iter().map(|key| (key, source)).collect::<Vec<_>>();
    let ids = (0..SECTIONS)
        .map(|index| format!("section-{index:02}"))
        .collect::<Vec<_>>();
    let outcomes: [ScopeOutcomeEvidence<'_>; 0] = [];
    let mut builder = ViewBuilder::new();
    for id in &ids {
        builder.add_section(SectionInput {
            id,
            status: SectionStatus::Partial,
            findings: &[],
            eligible_resources: ResourceDenominator::Known {
                eligible: 4096,
                observed: 4096,
            },
            default_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            resource_coverage: &coverage,
            expected_scopes: ScopeDenominator::Unknown,
            scope_outcomes: &outcomes,
            source_links: &links,
            scope_explanations: &[],
            observed_at_ms: 18,
        })?;
    }
    let view = builder.finish();
    let started = std::time::Instant::now();
    let filtered = ReportFilter::new(None, None, Some("ec2"), None)?.project(&view, &[])?;
    let elapsed = started.elapsed();
    eprintln!("projection of {SECTIONS}x{RESOURCES} unknown resources took {elapsed:?}");
    let unknowns = filtered.unknown_resources();
    if filtered.sections().len() != SECTIONS || unknowns.len() != 65_536 {
        return Err(format!(
            "{} sections with {} unknown resources",
            filtered.sections().len(),
            unknowns.len()
        )
        .into());
    }
    let expected = ids
        .iter()
        .flat_map(|id| keys.iter().map(move |key| (id.as_str(), key)));
    let all_match = unknowns.iter().zip(expected).all(|(unknown, (id, key))| {
        unknown.section_id() == id
            && unknown.resource() == key
            && unknown.dimensions().contains(FilterDimension::Service)
            && unknown.dimensions().contains(FilterDimension::Lifecycle)
    });
    if !all_match {
        return Err("unknown resources must stay in section then coverage order".into());
    }
    if elapsed >= std::time::Duration::from_secs(30) {
        return Err(format!("projection took {elapsed:?}").into());
    }
    Ok(())
}

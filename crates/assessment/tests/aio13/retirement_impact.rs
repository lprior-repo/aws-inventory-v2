use inventory_assessment::evidence::edge::{NativeAuthorityEvidence, ScopeEvidence};
use inventory_assessment::maps::graph::{CanonicalGraph, SnapshotCoverage, SnapshotEvidence};
use inventory_assessment::ops::maintenance_calendar::build_maintenance_calendar_with_retirement_impacts;
use inventory_assessment::ops::retirement_impact::{
    RelationshipEndpoint, RelationshipUncertainty, RetirementImpactStatus, ServiceRelationKind,
};
use inventory_assessment::ops::service_retirement::{
    FeatureVersion, RetirementNotice, RetirementNoticeRecord, ServiceName, parse_retirement_notice,
};
use inventory_assessment::snapshot::s05::{
    Endpoint, EndpointEvidenceSet, Reference, ReferenceOutcome, ReferenceRelation, ReferenceScope,
    ResolutionStatus,
};
use inventory_assessment::snapshot::s06::RecordOutcome;
use inventory_core::catalog::runtime::RelationTargetMode;
use inventory_core::inventory::ScopeOutcome;
use inventory_core::inventory::{
    AccountId, EdgeSource, Kind, Region, Relation, ResourceId, ResourceKey,
};
use std::error::Error;

#[path = "../../test_support/reference_records.rs"]
mod reference_records;

type TestResult = Result<(), Box<dyn Error>>;
const SOURCE_ACCOUNT: &str = reference_records::ACCOUNT;
const REGION: &str = "us-east-1";
const SOURCE_KIND: &str = "aws::ec2::instance";
const TARGET_KIND: &str = "aws::ec2::volume";
const EVIDENCE_KEYS: &[&str] = &["retirement-a", "retirement-b"];

fn notice(resource: &str) -> Result<RetirementNotice, Box<dyn Error>> {
    notice_with_resource(Some(resource))
}

fn notice_with_resource(resource: Option<&str>) -> Result<RetirementNotice, Box<dyn Error>> {
    notice_with_fields("ec2", "v1", resource)
}

fn notice_with_fields(
    service: &str,
    feature_version: &str,
    resource: Option<&str>,
) -> Result<RetirementNotice, Box<dyn Error>> {
    Ok(parse_retirement_notice(&RetirementNoticeRecord {
        notice_id: "notice-aio13",
        service,
        feature_version,
        resource,
        effective: Some("2031-04-05"),
    })?)
}

fn endpoint<'a>(
    account: &'a str,
    region: &'a str,
    kind: &'a str,
    id: &'a str,
) -> Result<Endpoint<'a>, Box<dyn Error>> {
    Ok(Endpoint::new(account, region, kind, id)?)
}

fn sort_keys(keys: &mut [ResourceKey]) {
    keys.sort_unstable_by(|left, right| {
        left.account
            .as_str()
            .cmp(right.account.as_str())
            .then_with(|| left.region.as_str().cmp(right.region.as_str()))
            .then_with(|| left.kind.as_str().cmp(right.kind.as_str()))
            .then_with(|| left.id.as_str().cmp(right.id.as_str()))
    });
}

fn key(endpoint: Endpoint<'_>) -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse(endpoint.account())?,
        region: Region::parse(endpoint.region())?,
        kind: Kind::parse(endpoint.kind())?,
        id: ResourceId::parse(endpoint.id())?,
    })
}

fn reference<'a>(id: &'a str, region: &'a str) -> Result<Reference<'a>, Box<dyn Error>> {
    reference_in_account(SOURCE_ACCOUNT, id, region)
}

fn reference_in_account<'a>(
    account: &'a str,
    id: &'a str,
    region: &'a str,
) -> Result<Reference<'a>, Box<dyn Error>> {
    Ok(Reference::new(
        &ReferenceScope::new(account, region, TARGET_KIND),
        RelationTargetMode::CanonicalId,
        &[],
        id,
        &[TARGET_KIND],
    )?)
}
fn verified_outcome<'a>(
    source: Endpoint<'a>,
    target: Endpoint<'a>,
) -> Result<ReferenceOutcome<'a>, Box<dyn Error>> {
    let target_ref = reference_in_account(target.account(), target.id(), target.region())?;
    let source_observation = reference_records::observation_for_endpoint(source, &target_ref)?;
    let target_observation = reference_records::observation_for_endpoint(target, &target_ref)?;
    let entries = if source < target {
        [
            reference_records::endpoint_evidence(&source_observation, &[]),
            reference_records::endpoint_evidence(&target_observation, &[]),
        ]
    } else {
        [
            reference_records::endpoint_evidence(&target_observation, &[]),
            reference_records::endpoint_evidence(&source_observation, &[]),
        ]
    };
    let grants = [reference_records::wildcard_grant(
        source,
        "attached-to",
        EdgeSource::ReviewedRule,
        &target_ref,
    )?];
    let authority = reference_records::authority_for(&entries)?;
    let (directory, file) = reference_records::committed_file(
        &entries,
        RecordOutcome::Complete,
        Some(&grants),
        None,
        Some(&authority),
    )?;
    let pins = reference_records::census_digests(&directory)?;
    let evidence = EndpointEvidenceSet::new_with_grants(&entries, &directory, &file, &pins)?;
    Ok(ReferenceOutcome::resolved_with_evidence(
        source,
        &ReferenceRelation::new("attached-to", EdgeSource::ReviewedRule),
        target_ref,
        target,
        &(&evidence, EVIDENCE_KEYS),
    )?)
}

fn unverified_ambiguous_outcome<'a>(
    source: Endpoint<'a>,
    mut candidates: [Endpoint<'a>; 2],
    candidate_kind: &'a str,
) -> Result<ReferenceOutcome<'a>, Box<dyn Error>> {
    candidates.sort_unstable();
    let target_ref = Reference::new(
        &ReferenceScope::new(source.account(), source.region(), TARGET_KIND),
        RelationTargetMode::SelectedFields,
        &[42],
        "unverified-target",
        &[candidate_kind],
    )?;
    Ok(ReferenceOutcome::ambiguous(
        source,
        &ReferenceRelation::new("attached-to", EdgeSource::Model),
        target_ref,
        &candidates,
        EVIDENCE_KEYS,
    )?)
}

fn ambiguous_outcome<'a>(
    source: Endpoint<'a>,
    candidates: [Endpoint<'a>; 2],
    candidate_kind: &'a str,
) -> Result<ReferenceOutcome<'a>, Box<dyn Error>> {
    let target_ref = Reference::new(
        &ReferenceScope::new(source.account(), source.region(), TARGET_KIND),
        RelationTargetMode::SelectedFields,
        &[42],
        "shared-target",
        &[candidate_kind],
    )?;
    let observations = [
        reference_records::observation_for_endpoint(source, &target_ref)?,
        reference_records::observation_for_endpoint(candidates[0], &target_ref)?,
        reference_records::observation_for_endpoint(candidates[1], &target_ref)?,
    ];
    let mut entries = observations
        .each_ref()
        .map(|observation| reference_records::endpoint_evidence(observation, &[]));
    entries.sort_unstable_by_key(|entry| entry.endpoint());
    let grants = [reference_records::wildcard_grant(
        source,
        "attached-to",
        EdgeSource::Model,
        &target_ref,
    )?];
    let authority = reference_records::authority_for(&entries)?;
    let (directory, file) = reference_records::committed_file(
        &entries,
        RecordOutcome::Complete,
        Some(&grants),
        None,
        Some(&authority),
    )?;
    let pins = reference_records::census_digests(&directory)?;
    let evidence = EndpointEvidenceSet::new_with_grants(&entries, &directory, &file, &pins)?;
    let mut inner_candidates = candidates;
    inner_candidates.sort_unstable();
    Ok(ReferenceOutcome::ambiguous_with_evidence(
        source,
        &ReferenceRelation::new("attached-to", EdgeSource::Model),
        target_ref,
        &inner_candidates,
        &(&evidence, EVIDENCE_KEYS),
    )?)
}

fn mapping_fields<'a>(
    service: &'a ServiceName,
    feature_version: &'a FeatureVersion,
    relation: &'a Relation,
    endpoint: RelationshipEndpoint,
    kind: &'a Kind,
) -> ServiceRelationKind<'a> {
    ServiceRelationKind {
        service,
        feature_version,
        relation,
        endpoint,
        kind,
    }
}

fn mapping<'a>(
    notice: &'a RetirementNotice,
    relation: &'a Relation,
    kind: &'a Kind,
) -> ServiceRelationKind<'a> {
    mapping_fields(
        notice.service(),
        notice.feature_version(),
        relation,
        RelationshipEndpoint::To,
        kind,
    )
}

fn graph<'a>(
    coverage: SnapshotCoverage,
    nodes: &'a [ResourceKey],
    edges: &'a [ReferenceOutcome<'a>],
) -> Result<CanonicalGraph<'a>, Box<dyn Error>> {
    Ok(CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage,
        nodes,
        edges,
        evidence: &[],
    })?)
}

#[test]
fn verified_typed_relationship_is_an_exact_impact() -> TestResult {
    let notice = notice("vol-1")?;
    let source = endpoint(SOURCE_ACCOUNT, REGION, SOURCE_KIND, "i-source")?;
    let target = endpoint(SOURCE_ACCOUNT, REGION, TARGET_KIND, "vol-1")?;
    let outcome = verified_outcome(source, target)?;
    let mut nodes = [key(source)?, key(target)?];
    sort_keys(&mut nodes);
    let outcomes = [outcome];
    let snapshot = graph(SnapshotCoverage::Complete, &nodes, &outcomes)?;
    let relation = Relation::parse("attached-to")?;
    let kind = Kind::parse(TARGET_KIND)?;
    let mappings = [mapping(&notice, &relation, &kind)];
    let assessment = build_maintenance_calendar_with_retirement_impacts(
        &[],
        &[],
        &[],
        std::slice::from_ref(&notice),
        &mappings,
        &snapshot,
        &[],
    )?;
    let report = assessment
        .retirement_impact(notice.notice_id().as_str())
        .ok_or("maintenance calendar omitted the successful retirement impact")?;

    assert_eq!(report.status, RetirementImpactStatus::Impacted);
    assert_eq!(report.impacts.len(), 1);
    let impact = report
        .impacts
        .first()
        .ok_or("retirement impact was omitted")?;
    assert_eq!(impact.endpoint, target);
    assert!(report.ambiguous_endpoints.is_empty());
    assert!(report.ambiguous.is_empty());
    assert!(report.uncertain.is_empty());
    assert_eq!(report.relevant_scopes, 1);
    assert_eq!(report.complete_scopes, 0);
    assert!(!report.absence_asserted);
    Ok(())
}

#[test]
fn service_wide_notice_matches_all_verified_mapped_relationships() -> TestResult {
    let notice = notice_with_resource(None)?;
    let source = endpoint(SOURCE_ACCOUNT, REGION, SOURCE_KIND, "i-source")?;
    let target = endpoint(SOURCE_ACCOUNT, REGION, TARGET_KIND, "vol-1")?;
    let outcome = verified_outcome(source, target)?;
    let mut nodes = [key(source)?, key(target)?];
    sort_keys(&mut nodes);
    let outcomes = [outcome];
    let snapshot = graph(SnapshotCoverage::Complete, &nodes, &outcomes)?;
    let relation = Relation::parse("attached-to")?;
    let kind = Kind::parse(TARGET_KIND)?;
    let mappings = [mapping(&notice, &relation, &kind)];
    let assessment = build_maintenance_calendar_with_retirement_impacts(
        &[],
        &[],
        &[],
        std::slice::from_ref(&notice),
        &mappings,
        &snapshot,
        &[],
    )?;
    let report = assessment
        .retirement_impact(notice.notice_id().as_str())
        .ok_or("maintenance calendar omitted the service-wide retirement impact")?;

    assert_eq!(report.status, RetirementImpactStatus::Impacted);
    assert_eq!(report.impacts.len(), 1);
    let impact = report
        .impacts
        .first()
        .ok_or("retirement impact was omitted")?;
    assert_eq!(impact.endpoint, target);
    assert!(report.ambiguous_endpoints.is_empty());
    assert!(!report.absence_asserted);
    Ok(())
}
#[test]
fn adjacent_identifier_is_not_an_impact() -> TestResult {
    let notice = notice("vol-1")?;
    let source = endpoint(SOURCE_ACCOUNT, REGION, SOURCE_KIND, "i-source")?;
    let target = endpoint(SOURCE_ACCOUNT, REGION, TARGET_KIND, "vol-10")?;
    let outcome = verified_outcome(source, target)?;
    let mut nodes = [key(source)?, key(target)?];
    sort_keys(&mut nodes);
    let outcomes = [outcome];
    let snapshot = graph(SnapshotCoverage::Complete, &nodes, &outcomes)?;
    let relation = Relation::parse("attached-to")?;
    let kind = Kind::parse(TARGET_KIND)?;
    let mappings = [mapping(&notice, &relation, &kind)];
    let assessment = build_maintenance_calendar_with_retirement_impacts(
        &[],
        &[],
        &[],
        std::slice::from_ref(&notice),
        &mappings,
        &snapshot,
        &[],
    )?;
    let report = assessment
        .retirement_impact(notice.notice_id().as_str())
        .ok_or("maintenance calendar omitted the adjacent-ID finding")?;

    assert!(report.impacts.is_empty());
    assert_eq!(report.status, RetirementImpactStatus::Incomplete);
    assert_eq!(report.relevant_scopes, 0);
    assert_eq!(assessment.retirement_notices().count(), 1);
    assert!(!report.absence_asserted);
    Ok(())
}

#[test]
fn duplicate_resource_id_across_regions_is_explicitly_ambiguous() -> TestResult {
    let notice = notice("vol-1")?;
    let source = endpoint(SOURCE_ACCOUNT, REGION, SOURCE_KIND, "i-source")?;
    let east = endpoint(SOURCE_ACCOUNT, "us-east-1", TARGET_KIND, "vol-1")?;
    let west = endpoint(SOURCE_ACCOUNT, "us-west-2", TARGET_KIND, "vol-1")?;
    let east_outcome = verified_outcome(source, east)?;
    let west_outcome = verified_outcome(source, west)?;
    let mut nodes = [key(source)?, key(east)?, key(west)?];
    sort_keys(&mut nodes);
    let outcomes = [east_outcome, west_outcome];
    let snapshot = graph(SnapshotCoverage::Partial, &nodes, &outcomes)?;
    let relation = Relation::parse("attached-to")?;
    let kind = Kind::parse(TARGET_KIND)?;
    let mappings = [mapping(&notice, &relation, &kind)];
    let assessment = build_maintenance_calendar_with_retirement_impacts(
        &[],
        &[],
        &[],
        std::slice::from_ref(&notice),
        &mappings,
        &snapshot,
        &[],
    )?;
    let report = assessment
        .retirement_impact(notice.notice_id().as_str())
        .ok_or("maintenance calendar omitted ambiguous retirement impact")?;

    assert_eq!(report.status, RetirementImpactStatus::Ambiguous);
    assert_eq!(report.ambiguous_endpoints.len(), 2);
    assert_eq!(report.ambiguous_endpoints, [east, west]);
    assert_eq!(report.ambiguous.len(), 2);
    assert!(report.impacts.is_empty());
    assert!(!report.absence_asserted);
    Ok(())
}

#[test]
fn wrong_service_or_feature_version_is_unmapped() -> TestResult {
    let notice = notice("vol-1")?;
    let source = endpoint(SOURCE_ACCOUNT, REGION, SOURCE_KIND, "i-source")?;
    let target = endpoint(SOURCE_ACCOUNT, REGION, TARGET_KIND, "vol-1")?;
    let outcome = verified_outcome(source, target)?;
    let mut nodes = [key(source)?, key(target)?];
    sort_keys(&mut nodes);
    let edges = [outcome];
    let snapshot = graph(SnapshotCoverage::Complete, &nodes, &edges)?;
    let relation = Relation::parse("attached-to")?;
    let kind = Kind::parse(TARGET_KIND)?;
    let foreign_service = notice_with_fields("s3", "v1", Some("vol-1"))?;
    let foreign_version = notice_with_fields("ec2", "v2", Some("vol-1"))?;
    let mappings = [
        mapping_fields(
            foreign_service.service(),
            notice.feature_version(),
            &relation,
            RelationshipEndpoint::To,
            &kind,
        ),
        mapping_fields(
            notice.service(),
            foreign_version.feature_version(),
            &relation,
            RelationshipEndpoint::To,
            &kind,
        ),
    ];

    for mapping in mappings {
        let assessment = build_maintenance_calendar_with_retirement_impacts(
            &[],
            &[],
            &[],
            std::slice::from_ref(&notice),
            &[mapping],
            &snapshot,
            &[],
        )?;
        let report = assessment
            .retirement_impact(notice.notice_id().as_str())
            .ok_or("maintenance calendar omitted the unmapped retirement finding")?;
        assert_eq!(report.status, RetirementImpactStatus::Unmapped);
        assert!(report.impacts.is_empty());
        assert!(!report.absence_asserted);
    }
    Ok(())
}

#[test]
fn wrong_relation_direction_or_kind_cannot_impact_or_clear() -> TestResult {
    let notice = notice("vol-1")?;
    let source = endpoint(SOURCE_ACCOUNT, REGION, SOURCE_KIND, "i-source")?;
    let target = endpoint(SOURCE_ACCOUNT, REGION, TARGET_KIND, "vol-1")?;
    let outcome = verified_outcome(source, target)?;
    let mut nodes = [key(source)?, key(target)?];
    sort_keys(&mut nodes);
    let edges = [outcome];
    let snapshot = graph(SnapshotCoverage::Complete, &nodes, &edges)?;
    let relation = Relation::parse("attached-to")?;
    let wrong_relation = Relation::parse("detached-from")?;
    let kind = Kind::parse(TARGET_KIND)?;
    let wrong_kind = Kind::parse(SOURCE_KIND)?;
    let mappings = [
        mapping_fields(
            notice.service(),
            notice.feature_version(),
            &wrong_relation,
            RelationshipEndpoint::To,
            &kind,
        ),
        mapping_fields(
            notice.service(),
            notice.feature_version(),
            &relation,
            RelationshipEndpoint::From,
            &kind,
        ),
        mapping_fields(
            notice.service(),
            notice.feature_version(),
            &relation,
            RelationshipEndpoint::To,
            &wrong_kind,
        ),
    ];

    for mapping in mappings {
        let assessment = build_maintenance_calendar_with_retirement_impacts(
            &[],
            &[],
            &[],
            std::slice::from_ref(&notice),
            &[mapping],
            &snapshot,
            &[],
        )?;
        let report = assessment
            .retirement_impact(notice.notice_id().as_str())
            .ok_or("maintenance calendar omitted incomplete retirement impact")?;
        assert_eq!(report.status, RetirementImpactStatus::Incomplete);
        assert!(report.impacts.is_empty());
        assert!(!report.absence_asserted);
    }
    Ok(())
}

#[test]
fn duplicate_resource_id_across_accounts_is_explicitly_ambiguous() -> TestResult {
    let notice = notice("vol-1")?;
    let source = endpoint(SOURCE_ACCOUNT, REGION, SOURCE_KIND, "i-source")?;
    let local = endpoint(SOURCE_ACCOUNT, REGION, TARGET_KIND, "vol-1")?;
    let foreign = endpoint("210987654321", REGION, TARGET_KIND, "vol-1")?;
    let local_outcome = verified_outcome(source, local)?;
    let foreign_outcome = verified_outcome(source, foreign)?;
    let mut nodes = [key(source)?, key(local)?, key(foreign)?];
    sort_keys(&mut nodes);
    let edges = [local_outcome, foreign_outcome];
    let snapshot = graph(SnapshotCoverage::Partial, &nodes, &edges)?;
    let relation = Relation::parse("attached-to")?;
    let kind = Kind::parse(TARGET_KIND)?;
    let mappings = [mapping(&notice, &relation, &kind)];
    let assessment = build_maintenance_calendar_with_retirement_impacts(
        &[],
        &[],
        &[],
        std::slice::from_ref(&notice),
        &mappings,
        &snapshot,
        &[],
    )?;
    let report = assessment
        .retirement_impact(notice.notice_id().as_str())
        .ok_or("maintenance calendar omitted account-ambiguous impact")?;

    assert_eq!(report.status, RetirementImpactStatus::Ambiguous);
    assert_eq!(report.ambiguous_endpoints, [local, foreign]);
    assert_eq!(report.ambiguous.len(), 2);
    assert!(report.impacts.is_empty());
    assert!(!report.absence_asserted);
    Ok(())
}

#[test]
fn identical_resource_id_collision_across_accounts_is_not_a_qualifying_hit() -> TestResult {
    let notice = notice("vol-1")?;
    let source = endpoint(SOURCE_ACCOUNT, REGION, SOURCE_KIND, "i-source")?;
    let local = endpoint(SOURCE_ACCOUNT, REGION, TARGET_KIND, "vol-1")?;
    let foreign = endpoint("210987654321", REGION, TARGET_KIND, "vol-1")?;
    let local_outcome = verified_outcome(source, local)?;
    let foreign_outcome = verified_outcome(source, foreign)?;
    let mut nodes = [key(source)?, key(local)?, key(foreign)?];
    sort_keys(&mut nodes);
    let edges = [local_outcome, foreign_outcome];
    let snapshot = graph(SnapshotCoverage::Complete, &nodes, &edges)?;
    let relation = Relation::parse("attached-to")?;
    let kind = Kind::parse(TARGET_KIND)?;
    let mapping = mapping(&notice, &relation, &kind);
    let assessment = build_maintenance_calendar_with_retirement_impacts(
        &[],
        &[],
        &[],
        std::slice::from_ref(&notice),
        &[mapping],
        &snapshot,
        &[],
    )?;
    let report = assessment
        .retirement_impact(notice.notice_id().as_str())
        .ok_or("maintenance calendar omitted same-ID account collision result")?;
    assert_eq!(report.status, RetirementImpactStatus::Ambiguous);
    assert_eq!(report.ambiguous_endpoints, [local, foreign]);
    assert!(report.impacts.is_empty());
    assert!(!report.absence_asserted);
    Ok(())
}

fn assert_typed_mapping_sequence(
    notice: &RetirementNotice,
    expected_impact_endpoint: Endpoint<'_>,
    correct_mapping: ServiceRelationKind<'_>,
    incompatible_mapping: ServiceRelationKind<'_>,
    expected_relevant_scopes: usize,
    expected_complete_scopes: usize,
    expected_status: RetirementImpactStatus,
    snapshot: &CanonicalGraph<'_>,
    scopes: &[ScopeEvidence<'_, '_>],
) -> TestResult {
    let prior = build_maintenance_calendar_with_retirement_impacts(
        &[],
        &[],
        &[],
        std::slice::from_ref(notice),
        &[correct_mapping],
        snapshot,
        scopes,
    )?;
    let prior_report = prior
        .retirement_impact(notice.notice_id().as_str())
        .ok_or("maintenance calendar omitted initial impact")?;
    assert_eq!(prior_report.status, RetirementImpactStatus::Impacted);
    assert_eq!(prior_report.impacts.len(), 1);
    let prior_impact = prior_report
        .impacts
        .first()
        .ok_or("initial impact result has no impact endpoint")?;
    assert_eq!(prior_impact.endpoint, expected_impact_endpoint);

    let rejected = build_maintenance_calendar_with_retirement_impacts(
        &[],
        &[],
        &[],
        std::slice::from_ref(notice),
        &[incompatible_mapping],
        snapshot,
        scopes,
    )?;
    let rejected_report = rejected
        .retirement_impact(notice.notice_id().as_str())
        .ok_or("maintenance calendar omitted incompatible mapping result")?;
    assert_eq!(rejected_report.status, expected_status);
    assert_eq!(rejected_report.relevant_scopes, expected_relevant_scopes);
    assert_eq!(rejected_report.complete_scopes, expected_complete_scopes);
    assert!(rejected_report.impacts.is_empty());
    assert!(!rejected_report.absence_asserted);

    let restored = build_maintenance_calendar_with_retirement_impacts(
        &[],
        &[],
        &[],
        std::slice::from_ref(notice),
        &[correct_mapping],
        snapshot,
        scopes,
    )?;
    let restored_report = restored
        .retirement_impact(notice.notice_id().as_str())
        .ok_or("maintenance calendar omitted corrected mapping result")?;
    assert_eq!(restored_report.status, RetirementImpactStatus::Impacted);
    assert_eq!(restored_report.impacts.len(), 1);
    let restored_impact = restored_report
        .impacts
        .first()
        .ok_or("restored impact result has no impact endpoint")?;
    assert_eq!(restored_impact.endpoint, expected_impact_endpoint);
    assert!(!restored_report.absence_asserted);
    assert_eq!(prior_report.status, RetirementImpactStatus::Impacted);
    Ok(())
}

#[test]
fn complete_scope_mapping_mismatch_then_correction_is_fresh() -> TestResult {
    let notice = notice("i-source")?;
    let source = endpoint(SOURCE_ACCOUNT, REGION, SOURCE_KIND, "i-source")?;
    let target = endpoint(SOURCE_ACCOUNT, REGION, TARGET_KIND, "vol-1")?;
    let target_ref = reference(target.id(), target.region())?;
    let source_observation = reference_records::observation_for_endpoint(source, &target_ref)?;
    let target_observation = reference_records::observation_for_endpoint(target, &target_ref)?;
    let entries = [
        reference_records::endpoint_evidence(&source_observation, &[]),
        reference_records::endpoint_evidence(&target_observation, &[]),
    ];
    let grants = [reference_records::wildcard_grant(
        source,
        "attached-to",
        EdgeSource::ReviewedRule,
        &target_ref,
    )?];
    let authority = reference_records::authority_for(&entries)?;
    let (directory, file) = reference_records::committed_file(
        &entries,
        RecordOutcome::Complete,
        Some(&grants),
        None,
        Some(&authority),
    )?;
    let pins = reference_records::census_digests(&directory)?;
    let evidence = EndpointEvidenceSet::new_with_grants(&entries, &directory, &file, &pins)?;
    let native = NativeAuthorityEvidence::new(&evidence)?;
    let outcome = ReferenceOutcome::resolved_with_evidence(
        source,
        &ReferenceRelation::new("attached-to", EdgeSource::ReviewedRule),
        target_ref,
        target,
        &(&evidence, EVIDENCE_KEYS),
    )?;
    let outcomes = [outcome];
    let mut nodes = [key(source)?, key(target)?];
    sort_keys(&mut nodes);
    let snapshot = graph(SnapshotCoverage::Complete, &nodes, &outcomes)?;
    let observed = [ScopeOutcome::Complete];
    let indexed_relationship = outcomes
        .first()
        .ok_or("mapping-recovery graph omitted its indexed relationship")?;
    let scope = ScopeEvidence::new(source, 1, &observed, indexed_relationship)?
        .with_native_authority(&native, 0)?;
    let scopes = [scope];
    let relation = Relation::parse("attached-to")?;
    let wrong_relation = Relation::parse("detached-from")?;
    let kind = Kind::parse(TARGET_KIND)?;
    let source_kind = Kind::parse(SOURCE_KIND)?;
    let correct_mapping = mapping_fields(
        notice.service(),
        notice.feature_version(),
        &relation,
        RelationshipEndpoint::From,
        &source_kind,
    );
    let wrong_service = notice_with_fields("s3", "v1", Some("i-source"))?;
    let wrong_version = notice_with_fields("ec2", "v2", Some("i-source"))?;
    let incomplete = RetirementImpactStatus::Incomplete;
    let unmapped = RetirementImpactStatus::Unmapped;
    let incompatible_mappings = [
        (
            mapping_fields(
                notice.service(),
                notice.feature_version(),
                &wrong_relation,
                RelationshipEndpoint::From,
                &source_kind,
            ),
            1,
            1,
            incomplete,
        ),
        (
            mapping_fields(
                notice.service(),
                notice.feature_version(),
                &relation,
                RelationshipEndpoint::To,
                &source_kind,
            ),
            1,
            1,
            incomplete,
        ),
        (
            mapping_fields(
                notice.service(),
                notice.feature_version(),
                &relation,
                RelationshipEndpoint::From,
                &kind,
            ),
            0,
            0,
            incomplete,
        ),
        (
            mapping_fields(
                wrong_service.service(),
                notice.feature_version(),
                &relation,
                RelationshipEndpoint::From,
                &source_kind,
            ),
            0,
            0,
            unmapped,
        ),
        (
            mapping_fields(
                notice.service(),
                wrong_version.feature_version(),
                &relation,
                RelationshipEndpoint::From,
                &source_kind,
            ),
            0,
            0,
            unmapped,
        ),
    ];
    for (
        incompatible_mapping,
        expected_relevant_scopes,
        expected_complete_scopes,
        expected_status,
    ) in incompatible_mappings
    {
        assert_typed_mapping_sequence(
            &notice,
            source,
            correct_mapping,
            incompatible_mapping,
            expected_relevant_scopes,
            expected_complete_scopes,
            expected_status,
            &snapshot,
            &scopes,
        )?;
    }
    Ok(())
}

#[test]
fn no_relationships_clear_only_for_a_native_complete_target_scope() -> TestResult {
    let notice = notice("vol-1")?;
    let target = endpoint(SOURCE_ACCOUNT, REGION, TARGET_KIND, "vol-1")?;
    let target_ref = reference(target.id(), target.region())?;
    let observation = reference_records::observation_for_endpoint(target, &target_ref)?;
    let entries = [reference_records::endpoint_evidence(&observation, &[])];
    let authority = reference_records::authority_for(&entries)?;
    let (directory, file) = reference_records::committed_file(
        &entries,
        RecordOutcome::Complete,
        None,
        None,
        Some(&authority),
    )?;
    let evidence = EndpointEvidenceSet::new(&entries, &directory, &file)?;
    let native = NativeAuthorityEvidence::new(&evidence)?;
    let scope = ScopeEvidence::for_empty_target_from_native_census(target, &native, 0)?;
    let nodes = [key(target)?];
    let no_edges = [];
    let snapshot = graph(SnapshotCoverage::Complete, &nodes, &no_edges)?;
    let relation = Relation::parse("attached-to")?;
    let kind = Kind::parse(TARGET_KIND)?;
    let mappings = [mapping(&notice, &relation, &kind)];

    let non_authoritative_scope = ScopeEvidence::for_target(target, 0, &[])?;
    let adverse = build_maintenance_calendar_with_retirement_impacts(
        &[],
        &[],
        &[],
        std::slice::from_ref(&notice),
        &mappings,
        &snapshot,
        &[non_authoritative_scope],
    )?;
    let adverse_report = adverse
        .retirement_impact(notice.notice_id().as_str())
        .ok_or("maintenance calendar omitted the non-authoritative empty-scope result")?;
    assert_eq!(adverse_report.status, RetirementImpactStatus::Incomplete);
    assert_eq!(adverse_report.relevant_scopes, 1);
    assert_eq!(adverse_report.complete_scopes, 0);
    assert!(adverse_report.impacts.is_empty());
    assert!(!adverse_report.absence_asserted);
    assert_eq!(
        adverse.retirements.counts.no_impact_within_verified_scope,
        0
    );

    let assessment = build_maintenance_calendar_with_retirement_impacts(
        &[],
        &[],
        &[],
        std::slice::from_ref(&notice),
        &mappings,
        &snapshot,
        &[scope],
    )?;
    assert_eq!(
        assessment
            .retirements
            .counts
            .no_impact_within_verified_scope,
        1
    );
    assert_eq!(assessment.retirements.counts.impacted, 0);
    assert_eq!(assessment.calendar.dated().len(), 1);
    let entry = assessment
        .retirement_notice_entry(notice.notice_id().as_str())
        .ok_or("maintenance calendar omitted the dated retirement notice")?;
    assert_eq!(entry.date, *notice.effective());
    assert_eq!(entry.source_id, notice.notice_id().as_str());
    assert_eq!(assessment.retirement_notices().count(), 1);
    assert_eq!(assessment.calendar.undated().len(), 0);
    match &entry.target {
        inventory_assessment::ops::maintenance_calendar::CalendarTarget::Retirement {
            service,
            feature_version,
            resource,
        } => {
            assert_eq!(service.as_str(), "ec2");
            assert_eq!(feature_version.as_str(), "v1");
            assert_eq!(resource.map(|value| value.as_str()), Some("vol-1"));
        }
        _ => return Err("retirement entry had a non-retirement target".into()),
    }
    let report = assessment
        .retirement_impact(notice.notice_id().as_str())
        .ok_or("maintenance calendar omitted the retirement impact finding")?;
    assert_eq!(
        report.status,
        RetirementImpactStatus::NoImpactWithinVerifiedScope
    );
    assert!(report.impacts.is_empty());
    assert!(report.ambiguous_endpoints.is_empty());
    assert_eq!(report.relevant_scopes, 1);
    assert_eq!(report.complete_scopes, 1);
    assert!(report.absence_asserted);
    Ok(())
}

#[test]
fn verified_ambiguity_is_preserved_with_unrelated_claims() -> TestResult {
    let notice = notice("vol-1")?;
    let source = endpoint(SOURCE_ACCOUNT, REGION, SOURCE_KIND, "i-source")?;
    let selected = endpoint(SOURCE_ACCOUNT, REGION, TARGET_KIND, "vol-1")?;
    let candidate = endpoint(SOURCE_ACCOUNT, REGION, TARGET_KIND, "vol-2")?;
    let unrelated_target = endpoint(SOURCE_ACCOUNT, REGION, TARGET_KIND, "vol-4")?;
    let ambiguous = ambiguous_outcome(source, [selected, candidate], TARGET_KIND)?;
    let unrelated_target_ref = reference(unrelated_target.id(), unrelated_target.region())?;
    let unrelated = ReferenceOutcome::resolved(
        source,
        &ReferenceRelation::new("unrelated-link", EdgeSource::ReviewedRule),
        unrelated_target_ref,
        unrelated_target,
        EVIDENCE_KEYS,
    )?;
    let mut nodes = [
        key(source)?,
        key(selected)?,
        key(candidate)?,
        key(unrelated_target)?,
    ];
    sort_keys(&mut nodes);
    let edges = [ambiguous, unrelated];
    let resolved_ambiguous = edges.first().ok_or("missing ambiguous test edge")?;
    let resolved_unrelated = edges.get(1).ok_or("missing unrelated test edge")?;
    let snapshot = graph(SnapshotCoverage::Complete, &nodes, &edges)?;
    let relation = Relation::parse("attached-to")?;
    let kind = Kind::parse(TARGET_KIND)?;
    let mapping = mapping_fields(
        notice.service(),
        notice.feature_version(),
        &relation,
        RelationshipEndpoint::To,
        &kind,
    );
    let assessment = build_maintenance_calendar_with_retirement_impacts(
        &[],
        &[],
        &[],
        std::slice::from_ref(&notice),
        &[mapping],
        &snapshot,
        &[],
    )?;
    let report = assessment
        .retirement_impact(notice.notice_id().as_str())
        .ok_or("maintenance calendar omitted mixed ambiguity evidence")?;

    assert_eq!(report.status, RetirementImpactStatus::Ambiguous);
    assert_eq!(assessment.retirements.counts.ambiguous, 1);
    assert_eq!(assessment.retirements.counts.unverified, 0);
    assert_eq!(report.relevant_scopes, 1);
    assert_eq!(report.complete_scopes, 0);
    assert!(report.impacts.is_empty());
    assert_eq!(report.ambiguous.len(), 1);
    assert_eq!(
        report.ambiguous.first().map(|impact| impact.endpoint),
        Some(selected)
    );
    assert_eq!(
        report.ambiguous.first().map(|impact| impact.relationship),
        Some(resolved_ambiguous)
    );
    assert_eq!(report.uncertain.len(), 1);
    assert!(
        report
            .uncertain
            .iter()
            .all(|row| !std::ptr::eq(row.relationship, resolved_unrelated))
    );
    assert_eq!(
        report.uncertain.first().map(|row| row.relationship),
        Some(resolved_ambiguous)
    );
    assert_eq!(
        report.uncertain.first().map(|row| row.scope_endpoint),
        Some(Some(selected))
    );
    assert_eq!(
        report.uncertain.first().map(|row| row.reason),
        Some(RelationshipUncertainty::AmbiguousClaim),
    );
    assert!(!report.absence_asserted);
    Ok(())
}

#[test]
fn verified_ambiguity_and_unverified_claim_merge_to_unverified_scope() -> TestResult {
    let notice = notice("vol-1")?;
    let source = endpoint(SOURCE_ACCOUNT, REGION, SOURCE_KIND, "i-source")?;
    let selected = endpoint(SOURCE_ACCOUNT, REGION, TARGET_KIND, "vol-1")?;
    let candidate = endpoint(SOURCE_ACCOUNT, REGION, TARGET_KIND, "vol-2")?;
    let verified = ambiguous_outcome(source, [selected, candidate], TARGET_KIND)?;
    let unverified = unverified_ambiguous_outcome(source, [selected, candidate], TARGET_KIND)?;
    assert_eq!(verified.resolution(), ResolutionStatus::VerifiedAmbiguous);
    assert_eq!(unverified.resolution(), ResolutionStatus::UnverifiedClaim);
    let mut nodes = [key(source)?, key(selected)?, key(candidate)?];
    sort_keys(&mut nodes);
    let edges = [verified, unverified];
    let resolved_verified = edges.first().ok_or("missing verified ambiguous edge")?;
    let resolved_unverified = edges.get(1).ok_or("missing unverified ambiguous edge")?;
    let snapshot = graph(SnapshotCoverage::Complete, &nodes, &edges)?;
    let relation = Relation::parse("attached-to")?;
    let kind = Kind::parse(TARGET_KIND)?;
    let mappings = [mapping(&notice, &relation, &kind)];
    let assessment = build_maintenance_calendar_with_retirement_impacts(
        &[],
        &[],
        &[],
        std::slice::from_ref(&notice),
        &mappings,
        &snapshot,
        &[],
    )?;
    let report = assessment
        .retirement_impact(notice.notice_id().as_str())
        .ok_or("maintenance calendar omitted mixed reference-state claim")?;

    assert_eq!(report.status, RetirementImpactStatus::Unverified);
    assert_eq!(assessment.retirements.counts.unverified, 1);
    assert_eq!(assessment.retirements.counts.ambiguous, 0);
    assert_eq!(report.relevant_scopes, 1);
    assert_eq!(report.complete_scopes, 0);
    assert!(report.impacts.is_empty());
    assert_eq!(report.ambiguous.len(), 1);
    assert_eq!(
        report.ambiguous.first().map(|impact| impact.endpoint),
        Some(selected)
    );
    assert!(report.uncertain.iter().any(|row| {
        std::ptr::eq(row.relationship, resolved_verified)
            && row.reason == RelationshipUncertainty::AmbiguousClaim
            && row.scope_endpoint == Some(selected)
    }));
    assert!(report.uncertain.iter().any(|row| {
        std::ptr::eq(row.relationship, resolved_unverified)
            && row.reason == RelationshipUncertainty::UnverifiedClaim
            && row.scope_endpoint == Some(selected)
    }));
    assert!(!report.absence_asserted);
    Ok(())
}

#[test]
fn unverified_ambiguity_on_selected_target_is_not_verified() -> TestResult {
    let notice = notice("vol-1")?;
    let source = endpoint(SOURCE_ACCOUNT, REGION, SOURCE_KIND, "i-source")?;
    let selected = endpoint(SOURCE_ACCOUNT, REGION, TARGET_KIND, "vol-1")?;
    let candidate = endpoint(SOURCE_ACCOUNT, REGION, TARGET_KIND, "vol-2")?;
    let unverified_ambiguous =
        unverified_ambiguous_outcome(source, [selected, candidate], TARGET_KIND)?;
    let mut nodes = [key(source)?, key(selected)?, key(candidate)?];
    sort_keys(&mut nodes);
    let edges = [unverified_ambiguous];
    let next_unverified_ambiguous = edges
        .first()
        .ok_or("missing unverified ambiguous test edge")?;
    let snapshot = graph(SnapshotCoverage::Complete, &nodes, &edges)?;
    let relation = Relation::parse("attached-to")?;
    let kind = Kind::parse(TARGET_KIND)?;
    let mapping = mapping_fields(
        notice.service(),
        notice.feature_version(),
        &relation,
        RelationshipEndpoint::To,
        &kind,
    );
    let assessment = build_maintenance_calendar_with_retirement_impacts(
        &[],
        &[],
        &[],
        std::slice::from_ref(&notice),
        &[mapping],
        &snapshot,
        &[],
    )?;
    let report = assessment
        .retirement_impact(notice.notice_id().as_str())
        .ok_or("maintenance calendar omitted same-scope mixed evidence")?;

    assert_eq!(report.status, RetirementImpactStatus::Unverified);
    assert_eq!(assessment.retirements.counts.unverified, 1);
    assert_eq!(assessment.retirements.counts.ambiguous, 0);
    assert_eq!(report.relevant_scopes, 1);
    assert_eq!(report.complete_scopes, 0);
    assert!(report.impacts.is_empty());
    assert_eq!(report.ambiguous.len(), 0);
    assert_eq!(report.uncertain.len(), 1);
    assert!(report.uncertain.iter().any(|row| {
        std::ptr::eq(row.relationship, next_unverified_ambiguous)
            && row.reason == RelationshipUncertainty::UnverifiedClaim
            && row.scope_endpoint == Some(selected)
    }));
    assert!(!report.absence_asserted);
    Ok(())
}

#[test]
fn unverified_ambiguous_claim_has_same_status_in_both_mapping_directions() -> TestResult {
    let source = endpoint(SOURCE_ACCOUNT, REGION, SOURCE_KIND, "i-source")?;
    let selected = endpoint(SOURCE_ACCOUNT, REGION, TARGET_KIND, "vol-1")?;
    let candidate = endpoint(SOURCE_ACCOUNT, REGION, TARGET_KIND, "vol-2")?;
    let unverified = unverified_ambiguous_outcome(source, [selected, candidate], TARGET_KIND)?;
    assert_eq!(unverified.resolution(), ResolutionStatus::UnverifiedClaim);
    let mut nodes = [key(source)?, key(selected)?, key(candidate)?];
    sort_keys(&mut nodes);
    let edges = [unverified];
    let claim = edges.first().ok_or("missing unverified ambiguous claim")?;
    let snapshot = graph(SnapshotCoverage::Complete, &nodes, &edges)?;
    let relation = Relation::parse("attached-to")?;
    let instance_kind = Kind::parse(SOURCE_KIND)?;
    let volume_kind = Kind::parse(TARGET_KIND)?;
    let from_notice = notice("i-source")?;
    let from_mapping = mapping_fields(
        from_notice.service(),
        from_notice.feature_version(),
        &relation,
        RelationshipEndpoint::From,
        &instance_kind,
    );
    let from_assessment = build_maintenance_calendar_with_retirement_impacts(
        &[],
        &[],
        &[],
        std::slice::from_ref(&from_notice),
        &[from_mapping],
        &snapshot,
        &[],
    )?;
    let from_report = from_assessment
        .retirement_impact(from_notice.notice_id().as_str())
        .ok_or("maintenance calendar omitted unverified From claim")?;
    assert_eq!(from_report.status, RetirementImpactStatus::Unverified);
    assert_eq!(from_assessment.retirements.counts.unverified, 1);
    assert_eq!(from_report.ambiguous.len(), 0);
    assert!(from_report.impacts.is_empty());
    assert_eq!(from_report.uncertain.len(), 1);
    assert!(from_report.uncertain.iter().any(|row| {
        std::ptr::eq(row.relationship, claim)
            && row.reason == RelationshipUncertainty::UnverifiedClaim
            && row.scope_endpoint == Some(source)
    }));
    assert!(!from_report.absence_asserted);

    let to_notice = notice("vol-1")?;
    let to_mapping = mapping_fields(
        to_notice.service(),
        to_notice.feature_version(),
        &relation,
        RelationshipEndpoint::To,
        &volume_kind,
    );
    let to_assessment = build_maintenance_calendar_with_retirement_impacts(
        &[],
        &[],
        &[],
        std::slice::from_ref(&to_notice),
        &[to_mapping],
        &snapshot,
        &[],
    )?;
    let to_report = to_assessment
        .retirement_impact(to_notice.notice_id().as_str())
        .ok_or("maintenance calendar omitted unverified To claim")?;
    assert_eq!(to_report.status, RetirementImpactStatus::Unverified);
    assert_eq!(to_assessment.retirements.counts.unverified, 1);
    assert_eq!(to_report.ambiguous.len(), 0);
    assert!(to_report.impacts.is_empty());
    assert_eq!(to_report.uncertain.len(), 1);
    assert!(to_report.uncertain.iter().any(|row| {
        std::ptr::eq(row.relationship, claim)
            && row.reason == RelationshipUncertainty::UnverifiedClaim
            && row.scope_endpoint == Some(selected)
    }));
    assert!(!to_report.absence_asserted);
    Ok(())
}

#[test]
fn matching_ambiguous_relationship_is_never_reported_as_absence() -> TestResult {
    let notice = notice("vol-1")?;
    let source = endpoint(SOURCE_ACCOUNT, REGION, SOURCE_KIND, "i-source")?;
    let selected = endpoint(SOURCE_ACCOUNT, REGION, TARGET_KIND, "vol-1")?;
    let other = endpoint(SOURCE_ACCOUNT, REGION, TARGET_KIND, "vol-2")?;
    let ambiguous = ambiguous_outcome(source, [selected, other], TARGET_KIND)?;
    assert_eq!(ambiguous.resolution(), ResolutionStatus::VerifiedAmbiguous);
    let mut nodes = [key(source)?, key(selected)?];
    sort_keys(&mut nodes);
    let edges = [ambiguous];
    let resolved_ambiguous = edges.first().ok_or("missing ambiguous test edge")?;
    let snapshot = graph(SnapshotCoverage::Complete, &nodes, &edges)?;
    let relation = Relation::parse("attached-to")?;
    let kind = Kind::parse(TARGET_KIND)?;
    let mappings = [mapping(&notice, &relation, &kind)];
    let assessment = build_maintenance_calendar_with_retirement_impacts(
        &[],
        &[],
        &[],
        std::slice::from_ref(&notice),
        &mappings,
        &snapshot,
        &[],
    )?;
    let report = assessment
        .retirement_impact(notice.notice_id().as_str())
        .ok_or("maintenance calendar omitted matching ambiguous relationship")?;

    assert_eq!(report.status, RetirementImpactStatus::Ambiguous);
    assert_eq!(report.ambiguous.len(), 1);
    assert_eq!(
        report.ambiguous.first().map(|impact| impact.endpoint),
        Some(selected),
    );
    assert_eq!(
        report.ambiguous.first().map(|impact| impact.relationship),
        Some(resolved_ambiguous)
    );
    assert_eq!(report.uncertain.len(), 1);
    assert_eq!(
        report.uncertain.first().map(|row| row.relationship),
        Some(resolved_ambiguous)
    );
    assert_eq!(
        report.uncertain.first().map(|row| row.scope_endpoint),
        Some(Some(selected))
    );
    assert_eq!(
        report.uncertain.first().map(|row| row.reason),
        Some(RelationshipUncertainty::AmbiguousClaim),
    );
    assert!(!report.absence_asserted);
    Ok(())
}

#[test]
fn unresolved_observation_replaces_success_and_restoration_is_fresh() -> TestResult {
    let notice = notice("vol-1")?;
    let source = endpoint(SOURCE_ACCOUNT, REGION, SOURCE_KIND, "i-source")?;
    let target = endpoint(SOURCE_ACCOUNT, REGION, TARGET_KIND, "vol-1")?;
    let successful = verified_outcome(source, target)?;
    let mut successful_nodes = [key(source)?, key(target)?];
    sort_keys(&mut successful_nodes);
    let successful_edges = [successful];
    let successful_graph = graph(
        SnapshotCoverage::Complete,
        &successful_nodes,
        &successful_edges,
    )?;
    let relation = Relation::parse("attached-to")?;
    let kind = Kind::parse(TARGET_KIND)?;
    let mappings = [mapping(&notice, &relation, &kind)];
    let prior_assessment = build_maintenance_calendar_with_retirement_impacts(
        &[],
        &[],
        &[],
        std::slice::from_ref(&notice),
        &mappings,
        &successful_graph,
        &[],
    )?;
    let prior_report = prior_assessment
        .retirement_impact(notice.notice_id().as_str())
        .ok_or("maintenance calendar omitted successful impact")?;
    assert_eq!(prior_assessment.retirements.counts.impacted, 1);
    assert_eq!(prior_assessment.retirement_notices().count(), 1);
    assert_eq!(prior_report.status, RetirementImpactStatus::Impacted);

    let unresolved_target = reference("vol-1", REGION)?;
    let unresolved = ReferenceOutcome::unresolved(
        source,
        &ReferenceRelation::new("attached-to", EdgeSource::ReviewedRule),
        unresolved_target,
        EVIDENCE_KEYS,
    )?;
    let unresolved_edges = [unresolved];
    let unresolved_nodes = [key(source)?];
    let unresolved_graph = graph(
        SnapshotCoverage::Complete,
        &unresolved_nodes,
        &unresolved_edges,
    )?;
    let adverse_notice = notice.notice_id().as_str();
    let adverse_calendar = build_maintenance_calendar_with_retirement_impacts(
        &[],
        &[],
        &[],
        std::slice::from_ref(&notice),
        &mappings,
        &unresolved_graph,
        &[],
    )?;
    let adverse_report = adverse_calendar
        .retirement_impact(adverse_notice)
        .ok_or("maintenance calendar omitted unresolved impact")?;
    assert_eq!(adverse_report.status, RetirementImpactStatus::Unresolved);
    assert_eq!(adverse_calendar.retirements.counts.unresolved, 1);
    assert_eq!(adverse_calendar.retirements.counts.impacted, 0);
    assert_eq!(adverse_calendar.retirement_notices().count(), 1);
    assert_eq!(adverse_calendar.calendar.undated().len(), 0);
    assert!(adverse_report.impacts.is_empty());
    let uncertainty = adverse_report
        .uncertain
        .first()
        .ok_or("unresolved retirement report omitted its relationship")?;
    assert_eq!(uncertainty.relationship.relation(), "attached-to");
    assert!(!adverse_report.absence_asserted);
    assert_eq!(prior_report.status, RetirementImpactStatus::Impacted);

    let restored_assessment = build_maintenance_calendar_with_retirement_impacts(
        &[],
        &[],
        &[],
        std::slice::from_ref(&notice),
        &mappings,
        &successful_graph,
        &[],
    )?;
    let restored = restored_assessment
        .retirement_impact(notice.notice_id().as_str())
        .ok_or("maintenance calendar omitted restored impact")?;
    assert_eq!(restored_assessment.retirements.counts.impacted, 1);
    assert_eq!(restored_assessment.retirement_notices().count(), 1);
    assert_eq!(restored.status, RetirementImpactStatus::Impacted);
    assert_eq!(restored.impacts.len(), 1);
    assert!(restored.uncertain.is_empty());
    Ok(())
}

#[test]
fn unverified_claim_and_partial_snapshot_never_clear_absence() -> TestResult {
    let notice = notice("vol-1")?;
    let source = endpoint(SOURCE_ACCOUNT, REGION, SOURCE_KIND, "i-source")?;
    let target = endpoint(SOURCE_ACCOUNT, REGION, TARGET_KIND, "vol-1")?;
    let target_ref = reference("vol-1", REGION)?;
    let unverified = ReferenceOutcome::resolved(
        source,
        &ReferenceRelation::new("attached-to", EdgeSource::ReviewedRule),
        target_ref,
        target,
        EVIDENCE_KEYS,
    )?;
    let mut nodes = [key(source)?, key(target)?];
    sort_keys(&mut nodes);
    let edges = [unverified];
    let snapshot = graph(SnapshotCoverage::Partial, &nodes, &edges)?;
    let relation = Relation::parse("attached-to")?;
    let kind = Kind::parse(TARGET_KIND)?;

    let mappings = [mapping(&notice, &relation, &kind)];
    let assessment = build_maintenance_calendar_with_retirement_impacts(
        &[],
        &[],
        &[],
        std::slice::from_ref(&notice),
        &mappings,
        &snapshot,
        &[],
    )?;
    let report = assessment
        .retirement_impact(notice.notice_id().as_str())
        .ok_or("maintenance calendar omitted unverified retirement impact")?;

    assert_eq!(report.status, RetirementImpactStatus::Unverified);
    assert!(report.impacts.is_empty());
    assert_eq!(report.uncertain.len(), 1);
    assert!(!report.absence_asserted);
    Ok(())
}

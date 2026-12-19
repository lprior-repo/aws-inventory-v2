use inventory_assessment::ops::calendar::{MilestoneKind, parse_date};
use inventory_assessment::ops::lambda_exposure::{
    LambdaExposureStatus, LambdaReplayAssessmentError, VerifiedLambdaReferenceAssessment,
    assess_verified_lambda_exposure,
};
use inventory_assessment::ops::lambda_lifecycle::{
    LambdaCalendarRow, RuntimeId, parse_lambda_milestone,
};
use inventory_assessment::snapshot::SnapshotIdentity;
use inventory_assessment::snapshot::s05::{Endpoint, EndpointEvidence};
use inventory_assessment::snapshot::s18::{
    CompleteInventory, MAX_REFERENCES, ReferenceIndex, Resolution, SnapshotError,
    replay_verified_snapshot,
};
use inventory_core::inventory::ScopeOutcome;
use inventory_fleet_core::Partition;
use std::error::Error;

#[path = "ais18_fixture.rs"]
mod fixture;

use fixture::{
    ACCOUNT, KIND as LAMBDA_KIND, REGION, catalog_bytes, committed_snapshot,
    committed_snapshot_with_completion, committed_snapshot_with_outcome,
    committed_snapshot_with_references, committed_snapshot_with_state, endpoint, entries,
    observations, observations_for_reference, observations_without_runtime, runtime_catalog,
};

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

fn endpoint_in<'a>(
    account: &'a str,
    region: &'a str,
    kind: &'a str,
    id: &'a str,
) -> Result<Endpoint<'a>, Box<dyn Error>> {
    Ok(Endpoint::new(account, region, kind, id)?)
}

fn inventory<'a>(
    catalog: &inventory_core::catalog::runtime::RuntimeCatalog<'_>,
    file: &'a [u8],
    evidence: &'a [EndpointEvidence<'a>],
) -> Result<CompleteInventory<'a>, SnapshotError> {
    let expected = SnapshotIdentity::for_catalog(Partition::Aws, catalog);
    CompleteInventory::open(&expected, catalog, file, evidence)
}

fn exposure_calendar() -> TestResult<(
    RuntimeId,
    Vec<inventory_assessment::ops::lambda_lifecycle::LambdaMilestone>,
)> {
    let runtime = RuntimeId::parse("python3.13")?;
    let calendar = vec![parse_lambda_milestone(&LambdaCalendarRow {
        runtime: "python3.13",
        kind: MilestoneKind::Deprecation,
        date: "2031-04-06",
        source_id: "lambda:python3.13:deprecation",
    })?];
    Ok((runtime, calendar))
}

fn assert_consumer_report(
    inventory: &CompleteInventory<'_>,
    index: &ReferenceIndex<'_>,
    expected: &[Endpoint<'_>],
    runtime_coverage: ScopeOutcome,
) -> TestResult {
    let (_, calendar) = exposure_calendar()?;
    let assessment = assess_verified_lambda_exposure(
        Ok((inventory, index)),
        &calendar,
        parse_date("2031-04-05")?,
        1,
        runtime_coverage,
    )?;
    assert_consumed_outcomes(index, &assessment, expected, runtime_coverage)
}

fn assert_consumed_outcomes(
    index: &ReferenceIndex<'_>,
    assessment: &VerifiedLambdaReferenceAssessment<'_>,
    expected: &[Endpoint<'_>],
    runtime_coverage: ScopeOutcome,
) -> TestResult {
    let resolved_count = index
        .results()
        .iter()
        .filter(|result| matches!(result.resolution(), Resolution::Resolved(_)))
        .count();
    let expected_keys = expected
        .iter()
        .map(Endpoint::resource_key)
        .collect::<Result<Vec<_>, _>>()?;
    if resolved_count != expected.len()
        || assessment.report.exposures.len() != expected_keys.len()
        || !assessment
            .report
            .exposures
            .iter()
            .all(|exposure| expected_keys.contains(&exposure.function))
        || expected_keys.iter().any(|key| {
            assessment
                .report
                .exposures
                .iter()
                .filter(|exposure| &exposure.function == key)
                .count()
                != 1
        })
        || assessment.incomplete_references.len() != index.results().len() - resolved_count
        || !assessment
            .incomplete_references
            .iter()
            .zip(
                index
                    .results()
                    .iter()
                    .filter(|result| !matches!(result.resolution(), Resolution::Resolved(_))),
            )
            .all(|(consumed, source)| consumed == source)
        || !assessment.missing_runtime_references.is_empty()
    {
        return Err("Lambda consumer did not retain replay reference outcomes".into());
    }
    let expected_coverage = if runtime_coverage == ScopeOutcome::Complete
        && index.results().is_empty()
    {
        ScopeOutcome::Unobserved
    } else if runtime_coverage == ScopeOutcome::Complete && resolved_count != index.results().len()
    {
        ScopeOutcome::Partial
    } else {
        runtime_coverage
    };
    let expected_status = if expected_coverage == ScopeOutcome::Complete {
        LambdaExposureStatus::Complete
    } else {
        LambdaExposureStatus::Incomplete
    };
    if assessment.report.coverage != expected_coverage
        || assessment.report.status != expected_status
        || !assessment.report.unknowns.is_empty()
        || assessment.report.absence_asserted
            != (expected_coverage == ScopeOutcome::Complete
                && assessment.report.exposures.is_empty())
    {
        return Err("Lambda consumer reported an unsafe absence or coverage".into());
    }
    Ok(())
}

#[test]
fn late_target_resolves_once_through_complete_snapshot_and_consumer() -> TestResult {
    let target = endpoint("payments")?;
    let observations = observations(&[target])?;
    let evidence = entries(&observations);
    let catalog_bytes = catalog_bytes()?;
    let catalog = runtime_catalog(&catalog_bytes)?;
    let file = committed_snapshot(&evidence, catalog.source_digest())?;
    let complete = inventory(&catalog, &file, &evidence)?;
    let mut index = ReferenceIndex::new(&[target])?;
    replay_verified_snapshot(
        &mut index,
        &SnapshotIdentity::for_catalog(Partition::Aws, &catalog),
        &catalog,
        &file,
        &evidence,
    )?;
    assert_eq!(
        index.results().first().map(|result| result.resolution()),
        Some(&Resolution::Resolved(target.resource_key()?))
    );
    assert_consumer_report(&complete, &index, &[target], ScopeOutcome::Complete)?;
    Ok(())
}

#[test]
fn unqualified_lambda_arn_matches_bare_name_without_rewriting_inventory_keys() -> TestResult {
    let bare = endpoint("payments")?;
    let arn = endpoint("arn:aws:lambda:us-east-1:123456789012:function:payments")?;
    let observations = observations(&[arn])?;
    let evidence = entries(&observations);
    let catalog_bytes = catalog_bytes()?;
    let catalog = runtime_catalog(&catalog_bytes)?;
    let file = committed_snapshot(&evidence, catalog.source_digest())?;
    let complete = inventory(&catalog, &file, &evidence)?;
    let mut index = ReferenceIndex::new(&[bare])?;
    index.replay(&complete)?;
    assert_eq!(
        index.results().first().map(|result| result.resolution()),
        Some(&Resolution::Resolved(arn.resource_key()?))
    );
    assert_eq!(arn.resource_key()?.id.as_str(), arn.id());
    assert_consumer_report(&complete, &index, &[arn], ScopeOutcome::Complete)?;
    Ok(())
}

#[test]
fn qualified_lambda_arn_matches_same_qualifier_in_bare_identity() -> TestResult {
    let reference = endpoint("arn:aws:lambda:us-east-1:123456789012:function:payments:42")?;
    let candidate = endpoint("payments:42")?;
    let observations = observations(&[candidate])?;
    let evidence = entries(&observations);
    let catalog_bytes = catalog_bytes()?;
    let catalog = runtime_catalog(&catalog_bytes)?;
    let file = committed_snapshot(&evidence, catalog.source_digest())?;
    let complete = inventory(&catalog, &file, &evidence)?;
    let mut index = ReferenceIndex::new(&[reference])?;
    index.replay(&complete)?;
    assert_eq!(
        index.results().first().map(|result| result.resolution()),
        Some(&Resolution::Resolved(candidate.resource_key()?))
    );
    assert_consumer_report(&complete, &index, &[candidate], ScopeOutcome::Complete)?;
    Ok(())
}

#[test]
fn lambda_qualifiers_do_not_alias_bare_or_other_qualified_names() -> TestResult {
    let reference = endpoint("arn:aws:lambda:us-east-1:123456789012:function:payments:42")?;
    let catalog_bytes = catalog_bytes()?;
    let catalog = runtime_catalog(&catalog_bytes)?;
    for candidate in [endpoint("payments")?, endpoint("payments:43")?] {
        let observations = observations(&[candidate])?;
        let evidence = entries(&observations);
        let file = committed_snapshot(&evidence, catalog.source_digest())?;
        let complete = inventory(&catalog, &file, &evidence)?;
        let mut index = ReferenceIndex::new(&[reference])?;
        index.replay(&complete)?;
        assert_eq!(
            index.results().first().map(|result| result.resolution()),
            Some(&Resolution::Unresolved)
        );
        assert_consumer_report(&complete, &index, &[], ScopeOutcome::Complete)?;
    }
    Ok(())
}

#[test]
fn qualified_lambda_arn_and_non_arn_ids_share_identity() -> TestResult {
    let catalog_bytes = catalog_bytes()?;
    let catalog = runtime_catalog(&catalog_bytes)?;
    for (reference_id, candidate_id) in [
        (
            "payments:42",
            "arn:aws:lambda:us-east-1:123456789012:function:payments:42",
        ),
        (
            "arn:aws:lambda:us-east-1:123456789012:function:payments:42",
            "payments:42",
        ),
    ] {
        let reference = endpoint(reference_id)?;
        let candidate = endpoint(candidate_id)?;
        let observations = observations(&[candidate])?;
        let evidence = entries(&observations);
        let file = committed_snapshot(&evidence, catalog.source_digest())?;
        let complete = inventory(&catalog, &file, &evidence)?;
        let mut index = ReferenceIndex::new(&[reference])?;
        index.replay(&complete)?;
        assert_eq!(
            index.results().first().map(|result| result.resolution()),
            Some(&Resolution::Resolved(candidate.resource_key()?))
        );
    }
    Ok(())
}

#[test]
fn complete_scope_detects_qualified_duplicate_alias() -> TestResult {
    let reference = endpoint("payments:42")?;
    let alias = endpoint("arn:aws:lambda:us-east-1:123456789012:function:payments:42")?;
    let observations = observations(&[reference, alias])?;
    let evidence = entries(&observations);
    let catalog_bytes = catalog_bytes()?;
    let catalog = runtime_catalog(&catalog_bytes)?;
    let file = committed_snapshot(&evidence, catalog.source_digest())?;
    let complete = inventory(&catalog, &file, &evidence)?;
    let mut index = ReferenceIndex::new(&[reference])?;
    index.replay(&complete)?;
    assert_eq!(
        index.results().first().map(|result| result.resolution()),
        Some(&Resolution::Ambiguous { matches: 2 })
    );
    Ok(())
}

#[test]
fn only_matching_unqualified_lambda_arns_alias_bare_function_names() -> TestResult {
    let bare = endpoint("payments")?;
    let catalog_bytes = catalog_bytes()?;
    let catalog = runtime_catalog(&catalog_bytes)?;
    for id in [
        "arn:aws:lambda:us-east-1:123456789012:function:payments",
        "arn:aws:lambda:us-west-2:123456789012:function:payments",
        "arn:aws:lambda:us-west-2:210987654321:function:payments",
        "arn:aws-cn:lambda:us-east-1:123456789012:function:payments",
        "arn:aws:lambda:us-east-1:123456789012:function:payments:",
        "arn:aws:lambda:us-east-1:123456789012:function:payments:42:extra",
    ] {
        let non_alias = endpoint_in(ACCOUNT, REGION, LAMBDA_KIND, id)?;
        let observations = observations(&[non_alias])?;
        let evidence = entries(&observations);
        let file = committed_snapshot(&evidence, catalog.source_digest())?;
        let complete = inventory(&catalog, &file, &evidence)?;
        let mut index = ReferenceIndex::new(&[bare])?;
        index.replay(&complete)?;
        let expected = if id == "arn:aws:lambda:us-east-1:123456789012:function:payments" {
            Resolution::Resolved(non_alias.resource_key()?)
        } else {
            Resolution::Unresolved
        };
        assert_eq!(
            index.results().first().map(|result| result.resolution()),
            Some(&expected)
        );
    }
    Ok(())
}

#[test]
fn lambda_identity_normalization_does_not_apply_to_other_resource_kinds() -> TestResult {
    let bare = endpoint_in(ACCOUNT, REGION, "AWS::S3::Bucket", "payments")?;
    let arn = endpoint_in(
        ACCOUNT,
        REGION,
        "AWS::S3::Bucket",
        "arn:aws:lambda:us-west-2:123456789012:function:payments",
    )?;
    let observations = observations(&[arn])?;
    let evidence = entries(&observations);
    let catalog_bytes = catalog_bytes()?;
    let catalog = runtime_catalog(&catalog_bytes)?;
    let file = committed_snapshot(&evidence, catalog.source_digest())?;
    let complete = inventory(&catalog, &file, &evidence)?;
    let mut index = ReferenceIndex::new(&[bare])?;
    index.replay(&complete)?;
    assert_eq!(
        index.results().first().map(|result| result.resolution()),
        Some(&Resolution::Unresolved)
    );
    Ok(())
}

#[test]
fn retired_duplicate_is_excluded_from_the_verified_candidate_census() -> TestResult {
    let arn = endpoint("arn:aws:lambda:us-east-1:123456789012:function:payments:42")?;
    let canonical = endpoint("payments:42")?;
    let observations = observations(&[arn, canonical])?;
    let evidence = entries(&observations);
    let catalog_bytes = catalog_bytes()?;
    let catalog = runtime_catalog(&catalog_bytes)?;
    let file = committed_snapshot_with_state(&evidence, catalog.source_digest(), Some(0), 7)?;
    let complete = inventory(&catalog, &file, &evidence)?;
    let mut index = ReferenceIndex::new(&[arn])?;
    index.replay(&complete)?;
    assert_eq!(
        index.results().first().map(|result| result.resolution()),
        Some(&Resolution::Resolved(canonical.resource_key()?))
    );
    Ok(())
}

#[test]
fn ambiguity_stays_unresolved_after_another_reference_resolves() -> TestResult {
    let accepted = endpoint("payments")?;
    let ambiguous = endpoint_in("210987654321", REGION, LAMBDA_KIND, "worker")?;
    let alias = endpoint_in(
        "210987654321",
        REGION,
        LAMBDA_KIND,
        "arn:aws:lambda:us-east-1:210987654321:function:worker",
    )?;
    let observations = observations(&[accepted, ambiguous, alias])?;
    let evidence = entries(&observations);
    let catalog_bytes = catalog_bytes()?;
    let catalog = runtime_catalog(&catalog_bytes)?;
    let file = committed_snapshot(&evidence, catalog.source_digest())?;
    let complete = inventory(&catalog, &file, &evidence)?;
    let mut index = ReferenceIndex::new(&[accepted, ambiguous])?;
    index.replay(&complete)?;
    assert_eq!(
        index.results().first().map(|result| result.resolution()),
        Some(&Resolution::Resolved(accepted.resource_key()?))
    );
    assert_eq!(
        index.results().get(1).map(|result| result.resolution()),
        Some(&Resolution::Ambiguous { matches: 2 })
    );
    assert_consumer_report(&complete, &index, &[accepted], ScopeOutcome::Complete)?;
    Ok(())
}

#[test]
fn resolved_target_without_runtime_input_stays_incomplete() -> TestResult {
    let target = endpoint("payments")?;
    let observations = observations_without_runtime(&[target])?;
    let evidence = entries(&observations);
    let catalog_bytes = catalog_bytes()?;
    let catalog = runtime_catalog(&catalog_bytes)?;
    let file = committed_snapshot(&evidence, catalog.source_digest())?;
    let complete = inventory(&catalog, &file, &evidence)?;
    let mut index = ReferenceIndex::new(&[target])?;
    replay_verified_snapshot(
        &mut index,
        &SnapshotIdentity::for_catalog(Partition::Aws, &catalog),
        &catalog,
        &file,
        &evidence,
    )?;
    let (_, calendar) = exposure_calendar()?;
    let assessment = assess_verified_lambda_exposure(
        Ok((&complete, &index)),
        &calendar,
        parse_date("2031-04-05")?,
        1,
        ScopeOutcome::Complete,
    )?;
    assert_eq!(assessment.report.status, LambdaExposureStatus::Incomplete);
    assert_eq!(assessment.report.coverage, ScopeOutcome::Partial);
    assert!(!assessment.report.absence_asserted);
    assert_eq!(
        assessment.missing_runtime_references.as_slice(),
        index.results()
    );
    Ok(())
}

#[test]
fn unbound_replay_index_cannot_be_assessed_against_current_inventory() -> TestResult {
    let target = endpoint("payments")?;
    let observations = observations(&[target])?;
    let evidence = entries(&observations);
    let catalog_bytes = catalog_bytes()?;
    let catalog = runtime_catalog(&catalog_bytes)?;
    let file = committed_snapshot(&evidence, catalog.source_digest())?;
    let complete = inventory(&catalog, &file, &evidence)?;
    let pending = ReferenceIndex::new(&[target])?;
    let (_, calendar) = exposure_calendar()?;
    assert!(matches!(
        assess_verified_lambda_exposure(
            Ok((&complete, &pending)),
            &calendar,
            parse_date("2031-04-05")?,
            1,
            ScopeOutcome::Complete
        ),
        Err(LambdaReplayAssessmentError::ReplayInventoryMismatch)
    ));
    Ok(())
}

#[test]
fn failed_replay_assessment_recovers_from_later_complete_evidence() -> TestResult {
    let target = endpoint("payments")?;
    let absent = endpoint("missing")?;
    let observations = observations(&[target])?;
    let evidence = entries(&observations);
    let catalog_bytes = catalog_bytes()?;
    let catalog = runtime_catalog(&catalog_bytes)?;
    let file = committed_snapshot(&evidence, catalog.source_digest())?;
    let complete = inventory(&catalog, &file, &evidence)?;
    let mut index = ReferenceIndex::new(&[target, absent])?;
    let short_evidence = evidence.get(..0).ok_or("invalid empty evidence slice")?;
    let expected = SnapshotIdentity::for_catalog(Partition::Aws, &catalog);
    let replay_error =
        replay_verified_snapshot(&mut index, &expected, &catalog, &file, short_evidence)
            .map(|()| (&complete, &index));
    let (_, calendar) = exposure_calendar()?;
    assert!(matches!(
        assess_verified_lambda_exposure(
            replay_error,
            &calendar,
            parse_date("2031-04-05")?,
            1,
            ScopeOutcome::Complete
        ),
        Err(LambdaReplayAssessmentError::Replay(
            SnapshotError::Incomplete
        ))
    ));
    assert!(matches!(
        assess_verified_lambda_exposure(
            Ok((&complete, &index)),
            &calendar,
            parse_date("2031-04-05")?,
            1,
            ScopeOutcome::Complete
        ),
        Err(LambdaReplayAssessmentError::ReplayInventoryMismatch)
    ));
    replay_verified_snapshot(&mut index, &expected, &catalog, &file, &evidence)?;
    assert_consumer_report(&complete, &index, &[target], ScopeOutcome::Complete)?;
    Ok(())
}

#[test]
fn verified_replay_consumes_runtime_from_live_observation_records() -> TestResult {
    let target = endpoint("payments")?;
    let absent = endpoint("missing")?;
    let observations = observations(&[target])?;
    let evidence = entries(&observations);
    let catalog_bytes = catalog_bytes()?;
    let catalog = runtime_catalog(&catalog_bytes)?;
    let file = committed_snapshot(&evidence, catalog.source_digest())?;
    let complete = inventory(&catalog, &file, &evidence)?;
    let mut index = ReferenceIndex::new(&[target, absent])?;
    replay_verified_snapshot(
        &mut index,
        &SnapshotIdentity::for_catalog(Partition::Aws, &catalog),
        &catalog,
        &file,
        &evidence,
    )?;
    let (_, calendar) = exposure_calendar()?;
    let assessment = assess_verified_lambda_exposure(
        Ok((&complete, &index)),
        &calendar,
        parse_date("2031-04-05")?,
        1,
        ScopeOutcome::Complete,
    )?;
    assert_eq!(assessment.report.coverage, ScopeOutcome::Partial);
    assert_eq!(assessment.report.status, LambdaExposureStatus::Incomplete);
    assert!(!assessment.report.absence_asserted);
    assert_eq!(assessment.report.exposures.len(), 1);
    assert_eq!(
        assessment
            .report
            .exposures
            .first()
            .map(|exposure| &exposure.function),
        Some(&target.resource_key()?)
    );
    assert_eq!(
        assessment.incomplete_references.as_slice(),
        &[index
            .results()
            .get(1)
            .cloned()
            .ok_or("missing unresolved reference")?]
    );
    Ok(())
}

#[test]
fn active_reference_authority_follows_live_content_and_snapshot_generation() -> TestResult {
    use inventory_assessment::snapshot::s05::{Reference, ReferenceOutcome, ReferenceSection};
    use inventory_core::catalog::runtime::RelationTargetMode;
    use inventory_core::inventory::EdgeSource;

    let source = endpoint("payments")?;
    let target = endpoint("billing")?;
    let reference = Reference::new(
        ACCOUNT,
        REGION,
        LAMBDA_KIND,
        RelationTargetMode::SelectedRootText,
        &[],
        "python3.13",
        &[LAMBDA_KIND],
    )?;
    let edge = ReferenceOutcome::resolved(
        source,
        "references",
        EdgeSource::Model,
        reference.clone(),
        target,
        &["model", "source"],
    )?;
    let edges = ReferenceSection::new(vec![edge])?;
    let source_reference = Reference::new(
        ACCOUNT,
        REGION,
        LAMBDA_KIND,
        RelationTargetMode::SelectedRootText,
        &[],
        "source-only",
        &[LAMBDA_KIND],
    )?;
    let mut observations = observations_for_reference(&[source], &source_reference)?;
    observations.extend(observations_for_reference(&[target], &reference)?);
    let evidence = entries(&observations);
    let catalog_bytes = catalog_bytes()?;
    let catalog = runtime_catalog(&catalog_bytes)?;
    let file = committed_snapshot_with_references(&evidence, catalog.source_digest(), &edges)?;
    let complete = inventory(&catalog, &file, &evidence)?;
    assert_active_reference_content(&complete, source, target)?;
    assert_stale_reference_rejected(&catalog, source, target, &edges)?;
    assert_generation_change_requires_reset(&catalog, &complete, &evidence, source)?;
    Ok(())
}

fn assert_active_reference_content(
    inventory: &CompleteInventory<'_>,
    source: Endpoint<'_>,
    target: Endpoint<'_>,
) -> TestResult {
    let [outcome] = inventory.active_reference_section()?.entries() else {
        return Err("verified reference not retained".into());
    };
    assert_eq!(
        outcome.resolution(),
        inventory_assessment::snapshot::s05::ResolutionStatus::VerifiedResolved
    );
    assert_eq!(
        outcome.edge().map(|edge| (edge.from(), edge.to())),
        Some((source, target))
    );
    assert_eq!(inventory.live_resource_keys().len(), 2);
    Ok(())
}

fn assert_stale_reference_rejected(
    catalog: &inventory_core::catalog::runtime::RuntimeCatalog<'_>,
    source: Endpoint<'_>,
    target: Endpoint<'_>,
    edges: &inventory_assessment::snapshot::s05::ReferenceSection<'_>,
) -> TestResult {
    use inventory_assessment::snapshot::s05::Reference;
    use inventory_core::catalog::runtime::RelationTargetMode;

    let changed_reference = Reference::new(
        ACCOUNT,
        REGION,
        LAMBDA_KIND,
        RelationTargetMode::SelectedRootText,
        &[],
        "python3.12",
        &[LAMBDA_KIND],
    )?;
    let source_reference = Reference::new(
        ACCOUNT,
        REGION,
        LAMBDA_KIND,
        RelationTargetMode::SelectedRootText,
        &[],
        "source-only",
        &[LAMBDA_KIND],
    )?;
    let mut observations = observations_for_reference(&[source], &source_reference)?;
    observations.extend(observations_for_reference(&[target], &changed_reference)?);
    let evidence = entries(&observations);
    let file = committed_snapshot_with_references(&evidence, catalog.source_digest(), edges)?;
    assert_eq!(
        inventory(catalog, &file, &evidence).err(),
        Some(SnapshotError::Incomplete)
    );
    Ok(())
}

#[test]
fn reference_edges_require_complete_sweep_scope_coverage() -> TestResult {
    use inventory_assessment::snapshot::s05::{Reference, ReferenceOutcome, ReferenceSection};
    use inventory_core::catalog::runtime::RelationTargetMode;
    use inventory_core::inventory::EdgeSource;

    let source = endpoint("payments")?;
    let target = endpoint("billing")?;
    let reference = Reference::new(
        ACCOUNT,
        REGION,
        LAMBDA_KIND,
        RelationTargetMode::SelectedRootText,
        &[],
        "python3.13",
        &[LAMBDA_KIND],
    )?;
    let edge = ReferenceOutcome::resolved(
        source,
        "references",
        EdgeSource::Model,
        reference.clone(),
        target,
        &["model", "source"],
    )?;
    let edges = ReferenceSection::new(vec![edge])?;
    let mut observations = observations_for_reference(
        &[source],
        &Reference::new(
            ACCOUNT,
            REGION,
            LAMBDA_KIND,
            RelationTargetMode::SelectedRootText,
            &[],
            "source-only",
            &[LAMBDA_KIND],
        )?,
    )?;
    observations.extend(observations_for_reference(&[target], &reference)?);
    let evidence = entries(&observations);
    let catalog_bytes = catalog_bytes()?;
    let catalog = runtime_catalog(&catalog_bytes)?;
    let partial = committed_snapshot_with_outcome(
        &evidence,
        catalog.source_digest(),
        &edges,
        ScopeOutcome::Partial,
    )?;
    assert_eq!(
        inventory(&catalog, &partial, &evidence).err(),
        Some(SnapshotError::Incomplete),
    );
    let complete = committed_snapshot_with_outcome(
        &evidence,
        catalog.source_digest(),
        &edges,
        ScopeOutcome::Complete,
    )?;
    assert!(inventory(&catalog, &complete, &evidence).is_ok());
    let incomplete_status = committed_snapshot_with_completion(
        &evidence,
        catalog.source_digest(),
        &edges,
        ScopeOutcome::Complete,
        false,
    )?;
    assert_eq!(
        inventory(&catalog, &incomplete_status, &evidence).err(),
        Some(SnapshotError::Incomplete),
    );
    Ok(())
}

fn assert_generation_change_requires_reset(
    catalog: &inventory_core::catalog::runtime::RuntimeCatalog<'_>,
    current: &CompleteInventory<'_>,
    evidence: &[EndpointEvidence<'_>],
    reference: Endpoint<'_>,
) -> TestResult {
    use inventory_assessment::snapshot::s05::ReferenceSection;

    let empty = ReferenceSection::new(Vec::new())?;
    let file = committed_snapshot_with_references(evidence, catalog.source_digest(), &empty)?;
    let replacement = inventory(catalog, &file, evidence)?;
    assert_ne!(current.generation(), replacement.generation());
    let mut index = ReferenceIndex::new(&[reference])?;
    index.replay(current)?;
    assert!(matches!(
        index.replay(&replacement),
        Err(SnapshotError::GenerationMismatch)
    ));
    index.reset();
    index.replay(&replacement)?;
    assert!(index.is_bound_to(&replacement));
    Ok(())
}

fn verified_consumer_rejects_a_reference_index_from_another_inventory() -> TestResult {
    let target = endpoint("payments")?;
    let observations = observations(&[target])?;
    let evidence = entries(&observations);
    let catalog_bytes = catalog_bytes()?;
    let catalog = runtime_catalog(&catalog_bytes)?;
    let first_file = committed_snapshot_with_state(&evidence, catalog.source_digest(), None, 7)?;
    let second_file = committed_snapshot_with_state(&evidence, catalog.source_digest(), None, 8)?;
    let first = inventory(&catalog, &first_file, &evidence)?;
    let second = inventory(&catalog, &second_file, &evidence)?;
    let mut index = ReferenceIndex::new(&[target])?;
    index.replay(&first)?;
    let (_, calendar) = exposure_calendar()?;
    assert!(matches!(
        assess_verified_lambda_exposure(
            Ok((&second, &index)),
            &calendar,
            parse_date("2031-04-05")?,
            1,
            ScopeOutcome::Complete
        ),
        Err(LambdaReplayAssessmentError::ReplayInventoryMismatch)
    ));
    Ok(())
}

#[test]
fn verified_complete_replay_can_assert_lambda_absence() -> TestResult {
    let target = endpoint("payments")?;
    let observations = observations(&[target])?;
    let evidence = entries(&observations);
    let catalog_bytes = catalog_bytes()?;
    let catalog = runtime_catalog(&catalog_bytes)?;
    let file = committed_snapshot(&evidence, catalog.source_digest())?;
    let complete = inventory(&catalog, &file, &evidence)?;
    let mut index = ReferenceIndex::new(&[target])?;
    index.replay(&complete)?;
    let (_, calendar) = exposure_calendar()?;
    let assessment = assess_verified_lambda_exposure(
        Ok((&complete, &index)),
        &calendar,
        parse_date("2031-04-05")?,
        0,
        ScopeOutcome::Complete,
    )?;
    assert_eq!(assessment.report.status, LambdaExposureStatus::Complete);
    assert!(assessment.report.exposures.is_empty());
    assert!(assessment.report.absence_asserted);
    Ok(())
}

#[test]
fn empty_replay_retains_runtime_coverage_outcome() -> TestResult {
    let (_, calendar) = exposure_calendar()?;
    let catalog_bytes = catalog_bytes()?;
    let catalog = runtime_catalog(&catalog_bytes)?;
    let file = committed_snapshot(&[], catalog.source_digest())?;
    let complete = inventory(&catalog, &file, &[])?;
    let mut empty = ReferenceIndex::new(&[])?;
    empty.replay(&complete)?;
    for outcome in [ScopeOutcome::Failed, ScopeOutcome::Partial] {
        let assessment = assess_verified_lambda_exposure(
            Ok((&complete, &empty)),
            &calendar,
            parse_date("2031-04-05")?,
            1,
            outcome,
        )?;
        assert_eq!(assessment.report.coverage, outcome);
        assert!(!assessment.report.absence_asserted);
    }
    let assessment = assess_verified_lambda_exposure(
        Ok((&complete, &empty)),
        &calendar,
        parse_date("2031-04-05")?,
        1,
        ScopeOutcome::Complete,
    )?;
    assert_eq!(assessment.report.coverage, ScopeOutcome::Unobserved);
    assert!(!assessment.report.absence_asserted);
    Ok(())
}

#[test]
fn retired_reference_cannot_assert_verified_absence() -> TestResult {
    let target = endpoint("payments")?;
    let observations = observations(&[target])?;
    let evidence = entries(&observations);
    let catalog_bytes = catalog_bytes()?;
    let catalog = runtime_catalog(&catalog_bytes)?;
    let file = committed_snapshot_with_state(&evidence, catalog.source_digest(), Some(0), 7)?;
    let complete = inventory(&catalog, &file, &evidence)?;
    let mut index = ReferenceIndex::new(&[target])?;
    replay_verified_snapshot(
        &mut index,
        &SnapshotIdentity::for_catalog(Partition::Aws, &catalog),
        &catalog,
        &file,
        &evidence,
    )?;
    let (_, calendar) = exposure_calendar()?;
    let assessment = assess_verified_lambda_exposure(
        Ok((&complete, &index)),
        &calendar,
        parse_date("2031-04-05")?,
        1,
        ScopeOutcome::Complete,
    )?;
    assert_eq!(assessment.report.coverage, ScopeOutcome::Partial);
    assert!(assessment.report.exposures.is_empty());
    assert!(!assessment.report.absence_asserted);
    assert_eq!(assessment.incomplete_references.as_slice(), index.results());
    Ok(())
}

#[test]
fn retirement_after_resolution_requires_reset_and_cannot_reuse_success() -> TestResult {
    let target = endpoint("payments")?;
    let observations = observations(&[target])?;
    let evidence = entries(&observations);
    let catalog_bytes = catalog_bytes()?;
    let catalog = runtime_catalog(&catalog_bytes)?;
    let expected = SnapshotIdentity::for_catalog(Partition::Aws, &catalog);
    let first_file = committed_snapshot_with_state(&evidence, catalog.source_digest(), None, 7)?;
    let retired_file =
        committed_snapshot_with_state(&evidence, catalog.source_digest(), Some(0), 8)?;
    let retired = inventory(&catalog, &retired_file, &evidence)?;
    let mut index = ReferenceIndex::new(&[target])?;
    replay_verified_snapshot(&mut index, &expected, &catalog, &first_file, &evidence)?;
    assert!(matches!(
        replay_verified_snapshot(&mut index, &expected, &catalog, &retired_file, &evidence),
        Err(SnapshotError::GenerationMismatch)
    ));
    assert!(matches!(
        assess_verified_lambda_exposure(
            Ok((&retired, &index)),
            &exposure_calendar()?.1,
            parse_date("2031-04-05")?,
            1,
            ScopeOutcome::Complete
        ),
        Err(LambdaReplayAssessmentError::ReplayInventoryMismatch)
    ));
    index.reset();
    replay_verified_snapshot(&mut index, &expected, &catalog, &retired_file, &evidence)?;
    assert_eq!(
        index.results().first().map(|result| result.resolution()),
        Some(&Resolution::Unresolved)
    );
    let (_, calendar) = exposure_calendar()?;
    let assessment = assess_verified_lambda_exposure(
        Ok((&retired, &index)),
        &calendar,
        parse_date("2031-04-05")?,
        1,
        ScopeOutcome::Complete,
    )?;
    assert_eq!(assessment.report.coverage, ScopeOutcome::Partial);
    assert!(!assessment.report.absence_asserted);
    Ok(())
}

#[test]
fn incomplete_or_malformed_evidence_cannot_claim_a_complete_candidate_set() -> TestResult {
    let first = endpoint("payments")?;
    let omitted_duplicate = endpoint("arn:aws:lambda:us-east-1:123456789012:function:payments")?;
    let observations = observations(&[first, omitted_duplicate])?;
    let evidence = entries(&observations);
    let catalog_bytes = catalog_bytes()?;
    let catalog = runtime_catalog(&catalog_bytes)?;
    let file = committed_snapshot(&evidence, catalog.source_digest())?;
    let expected = SnapshotIdentity::for_catalog(Partition::Aws, &catalog);
    let short_evidence = evidence.get(..1).ok_or("missing fixture entry")?;
    let mut index = ReferenceIndex::new(&[first])?;
    assert_eq!(
        replay_verified_snapshot(&mut index, &expected, &catalog, &file, short_evidence,),
        Err(SnapshotError::Incomplete),
    );
    assert!(
        index
            .results()
            .iter()
            .all(|result| { matches!(result.resolution(), Resolution::Pending) })
    );
    let duplicate = evidence.first().copied().ok_or("missing fixture entry")?;
    let duplicate_evidence = [duplicate; 2];
    assert!(inventory(&catalog, &file, &duplicate_evidence).is_err());
    let reversed = [
        evidence.get(1).copied().ok_or("missing fixture entry")?,
        duplicate,
    ];
    assert!(inventory(&catalog, &file, &reversed).is_err());
    Ok(())
}

#[test]
fn reference_count_above_the_public_bound_is_rejected() -> TestResult {
    let reference = endpoint("payments")?;
    let references = vec![reference; MAX_REFERENCES + 1];
    assert_eq!(
        ReferenceIndex::new(&references).err(),
        Some(SnapshotError::Bound)
    );
    Ok(())
}

#[test]
fn complete_absence_after_success_does_not_reuse_exposure() -> TestResult {
    let target = endpoint("payments")?;
    let catalog_bytes = catalog_bytes()?;
    let catalog = runtime_catalog(&catalog_bytes)?;
    let expected = SnapshotIdentity::for_catalog(Partition::Aws, &catalog);
    let first_observations = observations(&[target])?;
    let first_evidence = entries(&first_observations);
    let first_file =
        committed_snapshot_with_state(&first_evidence, catalog.source_digest(), None, 7)?;
    let first_inventory = inventory(&catalog, &first_file, &first_evidence)?;
    let second_evidence = entries(&[]);
    let second_file =
        committed_snapshot_with_state(&second_evidence, catalog.source_digest(), None, 8)?;
    let second_inventory = inventory(&catalog, &second_file, &second_evidence)?;
    let mut index = ReferenceIndex::new(&[target])?;
    replay_verified_snapshot(
        &mut index,
        &expected,
        &catalog,
        &first_file,
        &first_evidence,
    )?;
    let (_, calendar) = exposure_calendar()?;
    let first = assess_verified_lambda_exposure(
        Ok((&first_inventory, &index)),
        &calendar,
        parse_date("2031-04-05")?,
        1,
        ScopeOutcome::Complete,
    )?;
    assert_eq!(first.report.status, LambdaExposureStatus::Complete);
    assert_eq!(first.report.coverage, ScopeOutcome::Complete);
    assert_eq!(first.report.exposures.len(), 1);
    assert_eq!(
        first
            .report
            .exposures
            .first()
            .map(|exposure| &exposure.function),
        Some(&target.resource_key()?)
    );
    assert!(matches!(
        assess_verified_lambda_exposure(
            Ok((&second_inventory, &index)),
            &calendar,
            parse_date("2031-04-05")?,
            1,
            ScopeOutcome::Complete
        ),
        Err(LambdaReplayAssessmentError::ReplayInventoryMismatch)
    ));
    index.reset();
    replay_verified_snapshot(
        &mut index,
        &expected,
        &catalog,
        &second_file,
        &second_evidence,
    )?;
    let after_absence = assess_verified_lambda_exposure(
        Ok((&second_inventory, &index)),
        &calendar,
        parse_date("2031-04-05")?,
        1,
        ScopeOutcome::Complete,
    )?;
    assert_eq!(
        after_absence.report.status,
        LambdaExposureStatus::Incomplete
    );
    assert_eq!(
        index.results().first().map(|result| result.resolution()),
        Some(&Resolution::Unresolved)
    );
    assert!(first.report.exposures.iter().all(|exposure| {
        after_absence
            .report
            .exposures
            .iter()
            .all(|current| current.function != exposure.function)
    }));
    assert_eq!(after_absence.report.coverage, ScopeOutcome::Partial);
    assert!(after_absence.report.exposures.is_empty());
    assert!(!after_absence.report.absence_asserted);
    assert_eq!(
        after_absence.incomplete_references.as_slice(),
        index.results()
    );
    Ok(())
}

#[test]
fn duplicate_references_preserve_order_and_share_verified_candidates() -> TestResult {
    let first = endpoint("worker")?;
    let second = endpoint("billing")?;
    let observations = observations(&[first, second])?;
    let evidence = entries(&observations);
    let catalog_bytes = catalog_bytes()?;
    let catalog = runtime_catalog(&catalog_bytes)?;
    let file = committed_snapshot(&evidence, catalog.source_digest())?;
    let complete = inventory(&catalog, &file, &evidence)?;
    let mut index = ReferenceIndex::new(&[first, second, first])?;
    index.replay(&complete)?;
    let [a, b, c] = index.results() else {
        return Err("replay lost a reference".into());
    };
    assert_eq!(a.reference(), first);
    assert_eq!(a.resolution(), &Resolution::Resolved(first.resource_key()?));
    assert_eq!(
        b.resolution(),
        &Resolution::Resolved(second.resource_key()?)
    );
    assert_eq!(a, c);
    Ok(())
}

#[test]
fn generation_change_requires_reset_and_replaces_prior_results() -> TestResult {
    let target = endpoint("payments")?;
    let replacement = endpoint("missing")?;
    let catalog_bytes = catalog_bytes()?;
    let catalog = runtime_catalog(&catalog_bytes)?;
    let first_observations = observations(&[target, replacement])?;
    let first_evidence = entries(&first_observations);
    let first_file =
        committed_snapshot_with_state(&first_evidence, catalog.source_digest(), None, 7)?;
    let first = inventory(&catalog, &first_file, &first_evidence)?;
    let second_observations = observations(&[replacement])?;
    let second_evidence = entries(&second_observations);
    let second_file =
        committed_snapshot_with_state(&second_evidence, catalog.source_digest(), None, 8)?;
    let second = inventory(&catalog, &second_file, &second_evidence)?;
    let mut index = ReferenceIndex::new(&[target, replacement])?;
    let expected = SnapshotIdentity::for_catalog(Partition::Aws, &catalog);
    replay_verified_snapshot(
        &mut index,
        &expected,
        &catalog,
        &first_file,
        &first_evidence,
    )?;
    assert_consumer_report(
        &first,
        &index,
        &[target, replacement],
        ScopeOutcome::Complete,
    )?;
    assert!(matches!(
        replay_verified_snapshot(
            &mut index,
            &expected,
            &catalog,
            &second_file,
            &second_evidence
        ),
        Err(SnapshotError::GenerationMismatch)
    ));
    let (_, calendar) = exposure_calendar()?;
    assert!(matches!(
        assess_verified_lambda_exposure(
            Ok((&second, &index)),
            &calendar,
            parse_date("2031-04-05")?,
            1,
            ScopeOutcome::Complete
        ),
        Err(LambdaReplayAssessmentError::ReplayInventoryMismatch)
    ));
    assert_consumer_report(
        &first,
        &index,
        &[target, replacement],
        ScopeOutcome::Complete,
    )?;
    index.reset();
    assert_eq!(index.pending_count(), 2);
    assert!(
        index
            .results()
            .iter()
            .all(|result| matches!(result.resolution(), Resolution::Pending))
    );
    replay_verified_snapshot(
        &mut index,
        &expected,
        &catalog,
        &second_file,
        &second_evidence,
    )?;
    assert_eq!(
        index.results().first().map(|result| result.resolution()),
        Some(&Resolution::Unresolved)
    );
    assert_eq!(
        index.results().get(1).map(|result| result.resolution()),
        Some(&Resolution::Resolved(replacement.resource_key()?))
    );
    assert_consumer_report(&second, &index, &[replacement], ScopeOutcome::Complete)?;
    Ok(())
}

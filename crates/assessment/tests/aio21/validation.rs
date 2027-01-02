use super::support::*;
use super::*;
use inventory_assessment::snapshot::s05::ReferenceRelation;

#[test]
fn invalid_capacity_measure_does_not_contaminate_its_sibling_measure() -> Result<(), Box<dyn Error>>
{
    let negative = capacity_observation("cr-invalid-total", -1, 3)?;
    let entries = [EndpointEvidence::new(&negative, &[])];
    let scope_bytes = scope_key("ec2", "DescribeCapacityReservations")?;
    let scopes = [(
        scope_bytes.as_slice(),
        vec![key(EC2_KIND, "cr-invalid-total")?],
    )];
    let authority = native_authority(&scopes, &entries)?;
    let (directory, file) = native_file(&entries, &authority)?;
    let census = EndpointEvidenceSet::new(&entries, &directory, &file)?;
    let snapshot = sweep_snapshot(SweepCompletion::Complete, ScopeOutcome::Complete)?;
    let inventory = derive_capacity_inventory_with_census(
        std::slice::from_ref(&negative),
        &[],
        &[],
        &census,
        &snapshot,
    )?;
    check_eq!(
        inventory
            .total(
                &AccountId::parse(ACCOUNT)?,
                &Region::parse(REGION)?,
                CapacityUnit::Instances,
                CapacityMeasure::TotalInstances
            )
            .map(|total| total.state()),
        Some(CapacityTotalState::Partial)
    );
    check_eq!(
        inventory
            .total(
                &AccountId::parse(ACCOUNT)?,
                &Region::parse(REGION)?,
                CapacityUnit::Instances,
                CapacityMeasure::AvailableInstances
            )
            .map(|total| (total.state(), total.observed())),
        Some((CapacityTotalState::Complete, Some(3)))
    );
    Ok(())
}

#[test]
fn invalid_measures_and_conflicting_identifiers_remain_unknown() -> Result<(), Box<dyn Error>> {
    let negative = capacity_observation("cr-negative", -1, 3)?;
    let duplicate_first = capacity_observation("cr-conflict", 5, 2)?;
    let duplicate_second = capacity_observation("cr-conflict", 8, 4)?;
    let observations = [negative, duplicate_first, duplicate_second];
    let mut entries = vec![
        EndpointEvidence::new(
            observations.first().ok_or("missing negative observation")?,
            &[],
        ),
        EndpointEvidence::new(
            observations.get(1).ok_or("missing conflict observation")?,
            &[],
        ),
    ];
    entries.sort_unstable_by(|left, right| left.endpoint().cmp(&right.endpoint()));
    let scope_bytes = scope_key("ec2", "DescribeCapacityReservations")?;
    let authority = native_authority(
        &[(
            scope_bytes.as_slice(),
            vec![key(EC2_KIND, "cr-negative")?, key(EC2_KIND, "cr-conflict")?],
        )],
        &entries,
    )?;
    let (directory, file) = native_file(&entries, &authority)?;
    let census = EndpointEvidenceSet::new(&entries, &directory, &file)?;
    let native = NativeAuthorityEvidence::new(&census)?;
    let scopes = [
        ScopeEvidence::for_empty_target_from_native_census(
            endpoint(EC2_KIND, "cr-negative")?,
            &native,
            0,
        )?,
        ScopeEvidence::for_empty_target_from_native_census(
            endpoint(EC2_KIND, "cr-conflict")?,
            &native,
            0,
        )?,
    ];
    let snapshot = sweep_snapshot(SweepCompletion::Incomplete, ScopeOutcome::Partial)?;
    let inventory =
        derive_capacity_inventory_with_census(&observations, &[], &scopes, &census, &snapshot)?;
    check!(!inventory.is_complete());
    let retained = inventory
        .resources()
        .first()
        .ok_or("missing retained negative resource")?;
    check_eq!(
        retained.unknown_reason(CapacityMeasure::TotalInstances),
        Some(CapacityUnknownReason::NegativeMeasurement(
            CapacityMeasure::TotalInstances
        ))
    );
    check!(
        inventory
            .unresolved()
            .iter()
            .any(|row| row.reason() == CapacityUnknownReason::ConflictingResourceKey)
    );
    check_eq!(
        inventory
            .total(
                &AccountId::parse(ACCOUNT)?,
                &Region::parse(REGION)?,
                CapacityUnit::Instances,
                CapacityMeasure::TotalInstances
            )
            .map(|total| total.state()),
        Some(CapacityTotalState::Partial)
    );
    check_eq!(
        inventory
            .total(
                &AccountId::parse(ACCOUNT)?,
                &Region::parse(REGION)?,
                CapacityUnit::Instances,
                CapacityMeasure::AvailableInstances
            )
            .map(|total| (total.observed(), total.state())),
        Some((Some(3), CapacityTotalState::Partial))
    );
    Ok(())
}

#[test]
fn verified_typed_relationships_retain_provenance_and_ambiguous_claims_stay_unresolved()
-> Result<(), Box<dyn Error>> {
    let observations = [
        capacity_observation("cr-related", 9, 4)?,
        observation(
            key(TARGET_KIND, "vpc-target")?,
            &[
                (101, ValueRef::Text("vpc-target")),
                (102, ValueRef::Text("vpc-shared")),
            ],
        )?,
        observation(
            key(TARGET_KIND, "vpc-target-alt")?,
            &[
                (101, ValueRef::Text("vpc-target-alt")),
                (102, ValueRef::Text("vpc-shared")),
            ],
        )?,
    ];
    let mut entries = vec![
        EndpointEvidence::new(
            observations.first().ok_or("missing capacity observation")?,
            &[],
        ),
        EndpointEvidence::new(
            observations.get(1).ok_or("missing target observation")?,
            &[],
        ),
        EndpointEvidence::new(
            observations
                .get(2)
                .ok_or("missing alternate target observation")?,
            &[],
        ),
    ];
    entries.sort_unstable_by(|left, right| left.endpoint().cmp(&right.endpoint()));
    let scope_bytes = scope_key("ec2", "DescribeCapacityReservations")?;
    let target_scope_bytes = scope_key("ec2", "DescribeVpcs")?;
    let authority = native_authority(
        &[
            (scope_bytes.as_slice(), vec![key(EC2_KIND, "cr-related")?]),
            (
                target_scope_bytes.as_slice(),
                vec![
                    key(TARGET_KIND, "vpc-target")?,
                    key(TARGET_KIND, "vpc-target-alt")?,
                ],
            ),
        ],
        &entries,
    )?;
    let (directory, file) = native_file(&entries, &authority)?;
    let census = EndpointEvidenceSet::new(&entries, &directory, &file)?;
    let native = NativeAuthorityEvidence::new(&census)?;
    let source_endpoint = endpoint(EC2_KIND, "cr-related")?;
    let target_endpoint = endpoint(TARGET_KIND, "vpc-target")?;
    let alternate_endpoint = endpoint(TARGET_KIND, "vpc-target-alt")?;
    let target_ref = target_reference(target_endpoint, "vpc-target")?;
    let relationship = ReferenceOutcome::resolved_with_evidence(
        source_endpoint,
        &ReferenceRelation::new("uses", EdgeSource::ReviewedRule),
        target_ref,
        target_endpoint,
        &(&census, EVIDENCE_KEYS),
    )?;
    let relationships = [relationship];
    let complete_outcome = [ScopeOutcome::Complete];
    let linked_scope =
        ScopeEvidence::new(source_endpoint, 1, &complete_outcome, &relationships[0])?
            .with_native_authority(&native, 0)?;
    check_eq!(linked_scope.state(), ScopeState::Complete);
    let target_scope =
        ScopeEvidence::for_empty_target_from_native_census(target_endpoint, &native, 1)?;
    let alternate_scope =
        ScopeEvidence::for_empty_target_from_native_census(alternate_endpoint, &native, 1)?;
    let scopes = [linked_scope, target_scope, alternate_scope];
    let snapshot = sweep_snapshot(SweepCompletion::Complete, ScopeOutcome::Complete)?;
    let source_key = key(EC2_KIND, "cr-related")?;
    let inventory = derive_capacity_inventory_with_census(
        std::slice::from_ref(observations.first().ok_or("missing capacity observation")?),
        &relationships,
        &scopes,
        &census,
        &snapshot,
    )?;
    check_eq!(inventory.relationships().len(), 1);
    let grouped = inventory
        .relationships()
        .first()
        .ok_or("missing typed relationship group")?;
    check_eq!(grouped.relationship().as_str(), "uses");
    check_eq!(grouped.direction(), CapacityDirection::Outgoing);
    check_eq!(grouped.related(), &key(TARGET_KIND, "vpc-target")?);
    check_eq!(grouped.provenance(), &[EdgeSource::ReviewedRule]);
    let first_measure = grouped
        .measures()
        .first()
        .ok_or("missing relationship total measure")?;
    check_eq!(first_measure.observed(), Some(9));
    check_eq!(first_measure.state(), CapacityTotalState::Complete);
    check!(inventory.unresolved().is_empty());

    let unresolved = ReferenceOutcome::unresolved(
        source_endpoint,
        &ReferenceRelation::new("uses", EdgeSource::Model),
        target_reference(target_endpoint, "vpc-target")?,
        EVIDENCE_KEYS,
    )?;
    let adverse = derive_capacity_inventory_with_census(
        std::slice::from_ref(observations.first().ok_or("missing capacity observation")?),
        &[unresolved],
        &[],
        &census,
        &snapshot,
    )?;
    check!(!adverse.is_complete());
    check!(adverse.is_capacity_complete());
    check!(!adverse.are_relationships_complete());
    check_eq!(
        adverse
            .total(
                &AccountId::parse(ACCOUNT)?,
                &Region::parse(REGION)?,
                CapacityUnit::Instances,
                CapacityMeasure::TotalInstances
            )
            .map(|total| (total.observed(), total.state())),
        Some((Some(9), CapacityTotalState::Complete))
    );
    check_eq!(
        adverse
            .relationship_coverage()
            .first()
            .map(|row| row.state()),
        Some(RelationshipCoverageState::Missing)
    );
    let unresolved_resource = adverse
        .unresolved()
        .iter()
        .find(|row| row.resource() == &source_key)
        .ok_or("unresolved capacity resource was dropped")?;
    check_eq!(
        unresolved_resource.reason(),
        CapacityUnknownReason::UnresolvedRelationship
    );
    let adverse_report = adverse.report()?;
    check!(!adverse_report.is_complete());
    check_eq!(adverse_report.resources().len(), 1);
    check_eq!(adverse_report.unresolved().len(), 1);
    check!(
        adverse_report
            .rows()
            .iter()
            .filter(|row| row.unit() == CapacityUnit::Instances)
            .all(|row| row.resource_count() == 1
                && row.unresolved_count() == 1
                && row.state() == CapacityReportState::Complete)
    );
    check!(adverse_report.is_capacity_complete());
    check!(!adverse_report.are_relationships_complete());
    check!(
        adverse_report
            .rows()
            .iter()
            .filter(|row| row.unit() == CapacityUnit::Dpus)
            .all(|row| row.resource_count() == 0 && row.unresolved_count() == 0)
    );

    let ambiguous = ReferenceOutcome::ambiguous_with_evidence(
        source_endpoint,
        &ReferenceRelation::new("uses", EdgeSource::ReviewedRule),
        ambiguous_target_reference(target_endpoint, "vpc-shared")?,
        &[target_endpoint, alternate_endpoint],
        &(&census, EVIDENCE_KEYS),
    )?;
    let ambiguous_result = derive_capacity_inventory_with_census(
        std::slice::from_ref(observations.first().ok_or("missing capacity observation")?),
        &[ambiguous],
        &[],
        &census,
        &snapshot,
    )?;
    check!(!ambiguous_result.is_complete());
    check!(
        ambiguous_result
            .unresolved()
            .iter()
            .any(|row| row.reason() == CapacityUnknownReason::AmbiguousRelationship)
    );
    Ok(())
}

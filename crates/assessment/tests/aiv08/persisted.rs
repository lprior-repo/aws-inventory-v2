use super::*;
use inventory_assessment::snapshot::s01::{
    SectionCodec, SectionDirectory, SectionFrame, SectionKind,
};
use inventory_assessment::snapshot::s02::{
    ScopeCoverage, SweepCompletion, SweepIdentity, SweepIdentityInput, SweepMode, SweepSnapshot,
};
use inventory_assessment::snapshot::s03::{ObservationHistory, ResourceIdentity};
use inventory_assessment::snapshot::s04::TagHistory;
use inventory_assessment::snapshot::s05::{
    EndpointEvidence, EndpointEvidenceSet, Reference, ReferenceOutcome, ReferenceSection,
};
use inventory_assessment::snapshot::s06::{
    AuthorityScope, AuthoritySnapshot, RecordOutcome, ResourceScope, SweepEvidence, SweepOutcome,
};
use inventory_assessment::snapshot::s18::CompleteInventory;
use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_core::inventory::{
    AccountId, EpochMillis, OperationId, ResourceId, ScopeOutcome, ServiceId, TagCoverage,
    TagSource,
};
use inventory_fleet_core::Partition;
use sha2::{Digest, Sha256};

const CATALOG_BYTES: &[u8] = include_bytes!("../../../../catalog/aws-api.catalog");
const MAPPING_SCOPE: &[u8] =
    b"\0\0\0\x0c123456789012\0\0\0\x09us-east-1\0\0\0\x03ec2\0\0\0\x11DescribeInstances\0";

fn complete_authority(
    entries: &[EndpointEvidence<'_>],
) -> Result<AuthoritySnapshot<'static>, Box<dyn Error>> {
    let count = u32::try_from(entries.len())?;
    let scopes = vec![AuthorityScope {
        key: MAPPING_SCOPE,
        sweeps: vec![SweepOutcome {
            sweep_id: "seen",
            sequence: 1,
            outcome: RecordOutcome::Complete,
            authority_complete: true,
            selected_prefixes: vec!["arn:aws:"],
            generation: 1,
            authority_generation: 1,
        }],
        members: Vec::new(),
        retired_members: Vec::new(),
    }];
    let mut retirement_members = Vec::new();
    retirement_members.try_reserve_exact(entries.len())?;
    for (index, _) in entries.iter().enumerate() {
        retirement_members.push(ResourceScope {
            scope: 0,
            resource: u32::try_from(index)?,
            last_seen: 1,
            evidence: SweepEvidence {
                observed_sweep: "seen",
                completed_sweeps: Vec::new(),
                missing_complete: 0,
            },
            edge_retirement: None,
            parent_identity: None,
        });
    }
    Ok(AuthoritySnapshot {
        resource_count: count,
        scopes,
        parent_links: Vec::new(),
        retirement_members,
    })
}

fn regional_enumerator_scopes(
    catalog: &RuntimeCatalog<'_>,
) -> Result<Vec<(ServiceId, OperationId)>, Box<dyn Error>> {
    use inventory_core::catalog::runtime::{PlanPurpose, PlanScope};

    let Some(plan) = catalog.plans().iter().find(|plan| {
        matches!(plan.purpose(), PlanPurpose::Enumeration)
            && plan.scope() == PlanScope::Region
            && !plan.resource_emissions().is_empty()
    }) else {
        return Ok(Vec::new());
    };
    Ok(vec![(
        ServiceId::parse(plan.service_name())?,
        OperationId::parse(plan.operation_name())?,
    )])
}

fn scope_axes(
    scopes: &[(ServiceId, OperationId)],
) -> Result<(Vec<ServiceId>, Vec<OperationId>), Box<dyn Error>> {
    let mut services = Vec::<ServiceId>::new();
    let mut operations = Vec::<OperationId>::new();
    for (service, operation) in scopes {
        if !services.contains(service) {
            services.try_reserve(1)?;
            services.push(service.clone());
        }
        if !operations.contains(operation) {
            operations.try_reserve(1)?;
            operations.push(operation.clone());
        }
    }
    Ok((services, operations))
}

fn sweep_coverages(
    outcome: ScopeOutcome,
    services: &[ServiceId],
    operations: &[OperationId],
    account: &AccountId,
    region: &inventory_core::inventory::Region,
) -> Result<Vec<ScopeCoverage>, Box<dyn Error>> {
    let mut coverages = Vec::new();
    coverages.try_reserve_exact(services.len().saturating_mul(operations.len()))?;
    for service in services {
        for operation in operations {
            coverages.push(ScopeCoverage::new(
                account.clone(),
                region.clone(),
                service.clone(),
                operation.clone(),
                outcome,
            ));
        }
    }
    Ok(coverages)
}

fn sweep_bytes(
    catalog: &RuntimeCatalog<'_>,
    completion: SweepCompletion,
    outcome: ScopeOutcome,
) -> Result<Vec<u8>, Box<dyn Error>> {
    let scopes = regional_enumerator_scopes(catalog)?;
    if scopes.is_empty() {
        return Err("catalog has no regional enumeration scopes".into());
    }
    let (services, operations) = scope_axes(&scopes)?;
    let account = AccountId::parse(ACCOUNT)?;
    let region = inventory_core::inventory::Region::parse(REGION)?;
    let coverages = sweep_coverages(outcome, &services, &operations, &account, &region)?;
    let sweep_accounts = vec![account.clone()];
    let sweep_regions = vec![region.clone()];
    let identity = SweepIdentity::new(SweepIdentityInput {
        partition: Partition::Aws,
        accounts: sweep_accounts,
        regions: sweep_regions,
        services,
        operations,
        mode: SweepMode::Full,
        started_at: EpochMillis::new(0)?,
        finished_at: EpochMillis::new(1)?,
        completion,
        sweep_id: ResourceId::parse("partial")?,
    })?;
    Ok(SweepSnapshot::new(identity, coverages)?.to_bytes()?)
}

fn append_section(
    file: &mut Vec<u8>,
    kind: SectionKind,
    count: u32,
    bytes: &[u8],
) -> Result<SectionFrame, Box<dyn Error>> {
    let offset = u64::try_from(file.len())?;
    file.extend_from_slice(bytes);
    Ok(SectionFrame {
        kind,
        version: 1,
        codec: SectionCodec::Cbor,
        count,
        offset,
        length: u64::try_from(bytes.len())?,
        digest: Sha256::digest(bytes).into(),
    })
}

fn history_and_tag_sections(
    entries: &[EndpointEvidence<'_>],
) -> Result<(Vec<u8>, Vec<u8>), Box<dyn Error>> {
    let entry_count = u64::try_from(entries.len())?;
    let mut history_encoder = minicbor::Encoder::new(Vec::new());
    history_encoder.array(entry_count)?;
    let mut tag_encoder = minicbor::Encoder::new(Vec::new());
    tag_encoder.array(entry_count)?;
    for entry in entries {
        let history = ObservationHistory::new(
            ResourceIdentity::new(
                entry.endpoint().account(),
                entry.endpoint().region(),
                entry.endpoint().kind(),
                entry.endpoint().id(),
            )?,
            &[0x51; 32],
            0,
            1,
            "inventory-api",
        )?;
        let mut payload = Vec::new();
        history.encode(&mut payload)?;
        history_encoder.bytes(&payload)?;
        let tags = TagHistory::new(
            entry.endpoint().resource_key()?,
            TagCoverage::Failed,
            TagSource::Dedicated,
            1,
            None,
            Vec::new(),
        )?;
        tag_encoder.bytes(&tags.to_bytes()?)?;
    }
    Ok((history_encoder.into_writer(), tag_encoder.into_writer()))
}

fn records_section(
    entries: &[EndpointEvidence<'_>],
    grants: &[inventory_assessment::snapshot::s05::ReferenceGrants<'_>],
) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut records = Vec::new();
    if grants.is_empty() {
        EndpointEvidenceSet::encode_records(
            entries,
            inventory_assessment::snapshot::s06::RecordOutcome::Complete,
            &mut minicbor::Encoder::new(&mut records),
        )?;
    } else {
        EndpointEvidenceSet::encode_records_with_grants(
            entries,
            inventory_assessment::snapshot::s06::RecordOutcome::Complete,
            grants,
            &mut minicbor::Encoder::new(&mut records),
        )?;
    }
    Ok(records)
}

fn snapshot_file(
    catalog: &RuntimeCatalog<'_>,
    entries: &[EndpointEvidence<'_>],
    outcomes: Vec<ReferenceOutcome<'_>>,
    sweep_completion: SweepCompletion,
    sweep_outcome: ScopeOutcome,
) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut identity = Vec::new();
    minicbor::Encoder::new(&mut identity)
        .array(3)?
        .u8(1)?
        .u8(0)?
        .bytes(catalog.source_digest())?;
    let (history, tags) = history_and_tag_sections(entries)?;
    let section =
        ReferenceSection::new(outcomes).map_err(|error| format!("references: {error:?}"))?;
    let edge_count = u32::try_from(section.entries().len())?;
    let references = section
        .encode_to_vec()
        .map_err(|error| format!("reference encoding: {error:?}"))?;
    let authority = complete_authority(entries)?
        .encode()
        .map_err(|error| format!("authority encoding: {error:?}"))?;
    let sweep = sweep_bytes(catalog, sweep_completion, sweep_outcome)
        .map_err(|error| format!("sweep encoding: {error:?}"))?;
    let grants = Vec::new();
    let records = records_section(entries, &grants)
        .map_err(|error| format!("records encoding: {error:?}"))?;
    let entry_count = u32::try_from(entries.len())?;
    let mut file = vec![0; 512];
    let mut frames = Vec::new();
    for (kind, count, bytes) in [
        (SectionKind::Identity, 1, identity),
        (SectionKind::Sweep, 1, sweep),
        (SectionKind::History, entry_count, history),
        (SectionKind::Tags, entry_count, tags),
        (SectionKind::Edges, edge_count, references),
        (SectionKind::Authority, 1, authority),
        (SectionKind::Records, entry_count, records),
    ] {
        frames.push(append_section(&mut file, kind, count, &bytes)?);
    }
    let directory = SectionDirectory::build(0x7f, frames, u64::try_from(file.len())?)?;
    let header = directory.encode()?;
    file.get_mut(..header.len())
        .ok_or("snapshot directory exceeds reserved header")?
        .copy_from_slice(&header);
    Ok(file)
}

fn assert_inventory_topology(
    catalog: &RuntimeCatalog<'_>,
    file: &[u8],
    entries: &[EndpointEvidence<'_>],
    function: &ResourceKey,
    expected_state: TriggerState,
    expected_evidence: usize,
) -> TestResult {
    let identity =
        inventory_assessment::snapshot::SnapshotIdentity::for_catalog(Partition::Aws, catalog);
    inventory_assessment::snapshot::snap::open(&identity, file)
        .map_err(|error| format!("snapshot parse: {error:?}"))?;
    let inventory = CompleteInventory::open(&identity, catalog, file, entries)?;
    let view = ServerlessView::from_inventory(catalog, &inventory)?;
    let topology = view.function_topology(function)?;
    assert_eq!(topology.trigger_state, expected_state);
    assert_eq!(topology.trigger_evidence().count(), expected_evidence);
    assert_eq!(topology.resolved_triggers().count(), 0);
    assert_eq!(view.resolved_triggers().count(), 0);
    Ok(())
}

#[test]
fn persisted_inventory_without_catalog_trigger_enumerator_never_claims_complete_none() -> TestResult
{
    let catalog = RuntimeCatalog::from_bytes(CATALOG_BYTES)?;
    let first = endpoint(ACCOUNT, REGION, FUNCTION_KIND, "function-without-trigger-a")?;
    let second = endpoint(ACCOUNT, REGION, FUNCTION_KIND, "function-without-trigger-b")?;
    let mut observations = vec![
        reference_records::observation_for_endpoint(
            first,
            &Reference::new(
                ACCOUNT,
                REGION,
                FUNCTION_KIND,
                RelationTargetMode::CanonicalId,
                &[],
                first.id(),
                &[FUNCTION_KIND],
            )?,
        )?,
        reference_records::observation_for_endpoint(
            second,
            &Reference::new(
                ACCOUNT,
                REGION,
                FUNCTION_KIND,
                RelationTargetMode::CanonicalId,
                &[],
                second.id(),
                &[FUNCTION_KIND],
            )?,
        )?,
    ];
    observations.sort_unstable_by(|left, right| left.key().cmp(right.key()));
    let entries = observations
        .iter()
        .map(EndpointEvidence::unknown_context)
        .collect::<Vec<_>>();
    for (completion, outcome) in [
        (SweepCompletion::Complete, ScopeOutcome::Complete),
        (SweepCompletion::Incomplete, ScopeOutcome::Failed),
    ] {
        let file = snapshot_file(&catalog, &entries, Vec::new(), completion, outcome)?;
        if completion == SweepCompletion::Incomplete {
            let identity = inventory_assessment::snapshot::SnapshotIdentity::for_catalog(
                Partition::Aws,
                &catalog,
            );
            assert!(CompleteInventory::open(&identity, &catalog, &file, &entries).is_err());
            continue;
        }
        assert_inventory_topology(
            &catalog,
            &file,
            &entries,
            &first.resource_key()?,
            TriggerState::Unknown,
            0,
        )?;
        assert_inventory_topology(
            &catalog,
            &file,
            &entries,
            &second.resource_key()?,
            TriggerState::Unknown,
            0,
        )?;
    }
    Ok(())
}

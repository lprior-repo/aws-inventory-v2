use inventory_assessment::ops::lambda_exposure::LAMBDA_RUNTIME_FIELD;
use inventory_assessment::snapshot::s01::{
    SectionCodec, SectionDirectory, SectionFrame, SectionKind,
};
use inventory_assessment::snapshot::s02::{
    ScopeCoverage, SweepCompletion, SweepIdentity, SweepIdentityInput, SweepMode, SweepSnapshot,
};
use inventory_assessment::snapshot::s05::{
    Endpoint, EndpointEvidence, Reference, ReferenceSection,
};
use inventory_assessment::snapshot::s06::{AuthoritySnapshot, RecordOutcome};
use inventory_core::catalog::runtime::{RelationTargetMode, RuntimeCatalog};
use inventory_core::inventory::{
    AccountId, EpochMillis, Kind, Observation, OperationId, Region, ResourceId, ScopeOutcome,
    ServiceId,
};
use inventory_core::record::{Exclusions, RecordBuilder};
use inventory_fleet_core::Partition;
use sha2::{Digest, Sha256};
use std::error::Error;

#[path = "../test_support/reference_records.rs"]
mod reference_records;

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

pub(crate) fn committed_snapshot_with_catalog_sweep(
    entries: &[EndpointEvidence<'_>],
    catalog: &RuntimeCatalog<'_>,
    digest: &[u8; 32],
    finished_at_ms: i64,
    completion: SweepCompletion,
    outcome: ScopeOutcome,
) -> TestResult<Vec<u8>> {
    let edge_bytes = ReferenceSection::new(Vec::new())?.encode_to_vec()?;
    let authority = reference_records::authority_for(entries)?;
    let (source_directory, source_file) = reference_records::committed_file(
        entries,
        RecordOutcome::Complete,
        None,
        Some((0, &edge_bytes)),
        Some(&authority),
    )?;
    let records = source_directory
        .verify(SectionKind::Records, &source_file)?
        .bytes
        .to_vec();
    let authority = source_directory
        .verify(SectionKind::Authority, &source_file)?
        .bytes
        .to_vec();
    let identity = identity_bytes(digest)?;
    let (sweep, sweep_count) =
        catalog_ec2_service_sweep_bytes(catalog, finished_at_ms, completion, outcome)?;
    let authority_count = u32::try_from(
        source_directory
            .verify(SectionKind::Authority, &source_file)?
            .frame
            .count,
    )?;
    let record_count = u32::try_from(entries.len())?;
    seal_snapshot(
        &[
            identity,
            sweep,
            empty_record_list()?,
            empty_record_list()?,
            edge_bytes,
            authority,
            records,
        ],
        &[1, sweep_count, 0, 0, 0, authority_count, record_count],
    )
}

fn identity_bytes(digest: &[u8; 32]) -> TestResult<Vec<u8>> {
    let mut identity = Vec::new();
    minicbor::Encoder::new(&mut identity)
        .array(3)?
        .u8(1)?
        .u8(0)?
        .bytes(digest)?;
    Ok(identity)
}

fn catalog_ec2_service_sweep_bytes(
    catalog: &RuntimeCatalog<'_>,
    finished_at_ms: i64,
    completion: SweepCompletion,
    outcome: ScopeOutcome,
) -> TestResult<(Vec<u8>, u32)> {
    let kinds = catalog_ec2_service_resource_kinds(catalog)?;
    let sources = catalog_enumeration_sources(catalog, &kinds)?;
    let mut services = sources
        .iter()
        .map(|source| source.0.clone())
        .collect::<Vec<_>>();
    let mut operations = sources
        .iter()
        .map(|source| source.1.clone())
        .collect::<Vec<_>>();
    services.sort_unstable();
    services.dedup();
    operations.sort_unstable();
    operations.dedup();
    let coverage_count = services
        .len()
        .checked_mul(operations.len())
        .filter(|count| *count <= inventory_assessment::snapshot::s02::MAX_SWEEP_COVERAGE)
        .ok_or("catalog sweep exceeds its bounded coverage fixture")?;
    let account = AccountId::parse(ACCOUNT)?;
    let region = Region::parse(REGION)?;
    let mut coverage = Vec::new();
    coverage.try_reserve_exact(coverage_count)?;
    for service in &services {
        for operation in &operations {
            coverage.push(ScopeCoverage::new(
                account.clone(),
                region.clone(),
                service.clone(),
                operation.clone(),
                outcome,
            ));
        }
    }
    let identity = SweepIdentity::new(SweepIdentityInput {
        partition: Partition::Aws,
        accounts: vec![account],
        regions: vec![region],
        services,
        operations,
        mode: SweepMode::Full,
        started_at: EpochMillis::new(0)?,
        finished_at: EpochMillis::new(finished_at_ms)?,
        completion,
        sweep_id: ResourceId::parse("miss2")?,
    })?;
    let coverage_count = u32::try_from(coverage_count)?;
    Ok((
        SweepSnapshot::new(identity, coverage)?.to_bytes()?,
        coverage_count,
    ))
}

fn catalog_ec2_service_resource_kinds(catalog: &RuntimeCatalog<'_>) -> TestResult<Vec<Kind>> {
    use inventory_core::catalog::runtime::{Emission, PlanPurpose};

    let mut kinds = Vec::new();
    for plan in catalog.plans().iter().filter(|plan| {
        let service = plan.service();
        [
            Some(plan.service_name()),
            service.name().ok(),
            service.sdk_id().ok().flatten(),
            service.endpoint_prefix().ok().flatten(),
            service.arn_namespace().ok().flatten(),
        ]
        .into_iter()
        .flatten()
        .any(|alias| AMAZON_EC2_ALIASES.contains(&alias))
            && !matches!(
                plan.purpose(),
                PlanPurpose::RegionDiscovery { .. }
                    | PlanPurpose::TagEndpoint(_)
                    | PlanPurpose::EndpointDiscovery
            )
            && (if plan.branches().is_empty() {
                plan.effective_emission(None) == Emission::EmitMetadata
            } else {
                plan.branches()
                    .iter()
                    .any(|branch| plan.effective_emission(Some(branch)) == Emission::EmitMetadata)
            })
    }) {
        for emission in plan.resource_emissions().iter() {
            insert_fixture_kind(&mut kinds, emission.kind())?;
            if let Some(classification) = emission.classification() {
                for (_, kind) in classification.variants.iter() {
                    insert_fixture_kind(&mut kinds, kind)?;
                }
            }
        }
    }
    if kinds.is_empty() {
        return Err("catalog has no resource kinds for AmazonEC2".into());
    }
    kinds.sort_unstable_by(|left, right| left.as_str().cmp(right.as_str()));
    Ok(kinds)
}

const AMAZON_EC2_ALIASES: &[&str] = &[
    "ec2",
    "EC2",
    "AmazonEC2",
    "Amazon Elastic Compute Cloud",
    "Amazon Elastic Compute Cloud - Compute",
    "ebs",
    "EBS",
    "volume",
    "Amazon Elastic Block Store",
];

fn insert_fixture_kind(kinds: &mut Vec<Kind>, kind: &Kind) -> TestResult {
    if kinds.iter().any(|candidate| candidate == kind) {
        return Ok(());
    }
    kinds.try_reserve(1)?;
    kinds.push(kind.clone());
    Ok(())
}

fn catalog_enumeration_sources(
    catalog: &RuntimeCatalog<'_>,
    kinds: &[Kind],
) -> TestResult<Vec<(ServiceId, OperationId)>> {
    use inventory_core::catalog::runtime::PlanPurpose;

    let mut sources = Vec::new();
    for plan in catalog.plans() {
        if !matches!(plan.purpose(), PlanPurpose::Enumeration)
            || !plan
                .resource_emissions()
                .iter()
                .any(|emission| kinds.iter().any(|kind| emission.emits_kind(kind)))
        {
            continue;
        }
        let source = (
            ServiceId::parse(plan.service_name())?,
            OperationId::parse(plan.operation_name())?,
        );
        if !sources.contains(&source) {
            sources.try_reserve(1)?;
            sources.push(source);
        }
    }
    if sources.is_empty() {
        return Err("catalog has no supported enumerator for EC2 resource kinds".into());
    }
    sources.sort_unstable();
    Ok(sources)
}

pub(crate) const ACCOUNT: &str = "123456789012";
pub(crate) const REGION: &str = "us-east-1";
pub(crate) const KIND: &str = "AWS::Lambda::Function";
const LAMBDA_FUNCTION_OPERATIONS: [&str; 3] = [
    "GetFunctionConfiguration",
    "ListFunctions",
    "ListFunctionsByCodeSigningConfig",
];

pub(crate) fn endpoint(
    id: &str,
) -> Result<Endpoint<'_>, inventory_assessment::snapshot::s05::CodecError> {
    Endpoint::new(ACCOUNT, REGION, KIND, id)
}

pub(crate) fn observations(endpoints: &[Endpoint<'_>]) -> TestResult<Vec<Observation>> {
    observations_with_runtime(endpoints, Some("python3.13"))
}

pub(crate) fn observations_without_runtime(
    endpoints: &[Endpoint<'_>],
) -> TestResult<Vec<Observation>> {
    observations_with_runtime(endpoints, None)
}

pub(crate) fn observations_for_reference(
    endpoints: &[Endpoint<'_>],
    reference: &Reference<'_>,
) -> TestResult<Vec<Observation>> {
    endpoints
        .iter()
        .map(|endpoint| {
            Ok(reference_records::observation_for_endpoint(
                *endpoint, reference,
            )?)
        })
        .collect()
}

fn observations_with_runtime(
    endpoints: &[Endpoint<'_>],
    runtime: Option<&str>,
) -> TestResult<Vec<Observation>> {
    endpoints
        .iter()
        .map(|endpoint| {
            if let Some(runtime) = runtime {
                let reference = Reference::new(
                    ACCOUNT,
                    REGION,
                    KIND,
                    RelationTargetMode::SelectedFields,
                    &[LAMBDA_RUNTIME_FIELD],
                    runtime,
                    &[KIND],
                )?;
                Ok(reference_records::observation_for_endpoint(
                    *endpoint, &reference,
                )?)
            } else {
                let mut builder = RecordBuilder::new(64, 4, 2)?;
                builder.begin_map(None)?;
                builder.end()?;
                Ok(Observation::new(
                    endpoint.resource_key()?,
                    builder.finish()?,
                    &Exclusions::none(),
                    None,
                )?)
            }
        })
        .collect()
}

pub(crate) fn entries(observations: &[Observation]) -> Vec<EndpointEvidence<'_>> {
    let mut entries: Vec<_> = observations
        .iter()
        .map(|observation| reference_records::endpoint_evidence(observation, &[]))
        .collect();
    entries.sort_unstable_by_key(EndpointEvidence::endpoint);
    entries
}

fn sweep_bytes() -> TestResult<Vec<u8>> {
    sweep_bytes_with_outcome(ScopeOutcome::Complete)
}

fn sweep_bytes_with_outcome(outcome: ScopeOutcome) -> TestResult<Vec<u8>> {
    sweep_bytes_with_completion(outcome, outcome == ScopeOutcome::Complete)
}

fn sweep_bytes_with_completion(outcome: ScopeOutcome, complete: bool) -> TestResult<Vec<u8>> {
    let completion = if complete {
        SweepCompletion::Complete
    } else {
        SweepCompletion::Incomplete
    };
    let identity = SweepIdentity::new(SweepIdentityInput {
        partition: Partition::Aws,
        accounts: vec![AccountId::parse(ACCOUNT)?],
        regions: vec![Region::parse(REGION)?],
        services: vec![ServiceId::parse("lambda")?],
        operations: LAMBDA_FUNCTION_OPERATIONS
            .iter()
            .map(|operation| OperationId::parse(operation))
            .collect::<Result<Vec<_>, _>>()?,
        mode: SweepMode::Full,
        started_at: EpochMillis::new(0)?,
        finished_at: EpochMillis::new(1)?,
        completion,
        sweep_id: ResourceId::parse("miss2")?,
    })?;
    let coverage = LAMBDA_FUNCTION_OPERATIONS
        .iter()
        .map(|operation| {
            Ok(ScopeCoverage::new(
                AccountId::parse(ACCOUNT)?,
                Region::parse(REGION)?,
                ServiceId::parse("lambda")?,
                OperationId::parse(operation)?,
                outcome,
            ))
        })
        .collect::<TestResult<Vec<_>>>()?;
    Ok(SweepSnapshot::new(identity, coverage)?.to_bytes()?)
}

fn empty_record_list() -> TestResult<Vec<u8>> {
    let mut bytes = Vec::new();
    minicbor::Encoder::new(&mut bytes).array(0)?;
    Ok(bytes)
}

pub(crate) fn committed_snapshot(
    entries: &[EndpointEvidence<'_>],
    digest: &[u8; 32],
) -> TestResult<Vec<u8>> {
    committed_snapshot_with_state(entries, digest, None, 7)
}

pub(crate) fn committed_snapshot_with_state(
    entries: &[EndpointEvidence<'_>],
    digest: &[u8; 32],
    retired_resource: Option<u32>,
    authority_generation: u64,
) -> TestResult<Vec<u8>> {
    let edges = ReferenceSection::new(Vec::new())?;
    committed_snapshot_with_references_and_state(
        entries,
        digest,
        retired_resource,
        authority_generation,
        &edges,
    )
}

pub(crate) fn committed_snapshot_with_references(
    entries: &[EndpointEvidence<'_>],
    digest: &[u8; 32],
    edges: &ReferenceSection<'_>,
) -> TestResult<Vec<u8>> {
    committed_snapshot_with_references_and_state(entries, digest, None, 7, edges)
}

pub(crate) fn committed_snapshot_with_outcome(
    entries: &[EndpointEvidence<'_>],
    digest: &[u8; 32],
    edges: &ReferenceSection<'_>,
    outcome: ScopeOutcome,
) -> TestResult<Vec<u8>> {
    committed_snapshot_with_sweep(
        entries,
        digest,
        edges,
        outcome,
        outcome == ScopeOutcome::Complete,
    )
}

pub(crate) fn committed_snapshot_with_completion(
    entries: &[EndpointEvidence<'_>],
    digest: &[u8; 32],
    edges: &ReferenceSection<'_>,
    outcome: ScopeOutcome,
    complete: bool,
) -> TestResult<Vec<u8>> {
    committed_snapshot_with_sweep(entries, digest, edges, outcome, complete)
}
const LAMBDA_LIST_FUNCTIONS_SCOPE: &[u8] =
    b"\0\0\0\x0c123456789012\0\0\0\x09us-east-1\0\0\0\x06lambda\0\0\0\x0dListFunctions\0";

pub(crate) fn committed_miss_tracker_snapshot(
    entries: &[EndpointEvidence<'_>],
    digest: &[u8; 32],
    sweep_id: &'static str,
    sequence: u64,
    list_functions_outcome: ScopeOutcome,
) -> TestResult<Vec<u8>> {
    committed_miss_tracker_snapshot_with_generation(
        entries,
        digest,
        sweep_id,
        sequence,
        list_functions_outcome,
        7,
    )
}

#[derive(Clone, Copy)]
pub(crate) struct MissTrackerClaim {
    pub(crate) sweep_id: &'static str,
    pub(crate) sequence: u64,
    pub(crate) list_functions_outcome: ScopeOutcome,
    pub(crate) generation: u64,
    pub(crate) authority_outcome: RecordOutcome,
    pub(crate) authority_complete: bool,
    pub(crate) authority_generation: u64,
}

pub(crate) fn miss_tracker_authority(
    entries: &[EndpointEvidence<'_>],
    claim: &MissTrackerClaim,
) -> TestResult<AuthoritySnapshot<'static>> {
    use inventory_assessment::snapshot::s06::{MAX_SCOPE_SWEEPS, SweepOutcome};
    let MissTrackerClaim {
        sweep_id,
        sequence,
        list_functions_outcome,
        generation,
        authority_outcome,
        authority_complete,
        authority_generation,
    } = *claim;

    // Persisted decode (verify_coverage) rejects a scope whose highest-sequence
    // authority sweep is not Complete and authority_complete, so a partial or
    // non-authority-complete claim is represented genuinely: the caller's row
    // is persisted below a Complete baseline row, and observe_miss_tracker must
    // reject the caller's row on its own gates rather than the decoder.
    let mut authority = reference_records::authority_with_blank_baseline(entries)?;
    let scope = authority
        .scopes
        .first_mut()
        .ok_or("missing authority scope")?;
    scope.key = LAMBDA_LIST_FUNCTIONS_SCOPE;
    let recorded = list_functions_outcome == ScopeOutcome::Complete
        && authority_outcome == RecordOutcome::Complete
        && authority_complete
        && generation != 0
        && generation == authority_generation;
    // A genuine complete claim must itself be the scope's highest-sequence
    // row (the persisted-decode invariant): its baseline is dropped so the
    // claim stays maximal. Any other claim is one the decoder would refuse as
    // a scope maximum, so it is persisted below the baseline row and
    // observe_miss_tracker must reject it on its own gates.
    if recorded {
        scope
            .sweeps
            .retain(|sweep| sweep.sweep_id != reference_records::BASELINE_SWEEP_ID);
        if sequence == 0 {
            return Err("claimed sweep sequence must be positive".into());
        }
    } else if sequence <= 1 {
        return Err("non-complete claims persist above the baseline sequence".into());
    }
    if !scope.sweeps.iter().any(|sweep| sweep.sweep_id == sweep_id)
        && scope.sweeps.len() < MAX_SCOPE_SWEEPS
    {
        scope.sweeps.push(SweepOutcome {
            sweep_id,
            sequence,
            outcome: authority_outcome,
            authority_complete,
            selected_prefixes: vec!["arn:aws:"],
            generation,
            authority_generation,
        });
    }
    // A recorded claim is itself Complete and maximal, so no baseline is
    // needed; adding one would strand members observed under the claim.
    if !recorded {
        reference_records::ensure_decode_survivable(&mut authority)?;
    }
    let baseline_sweep = reference_records::baseline_sweep_id();
    // Only scope0 received the claimed sweep; members of independent scopes
    // keep their own sweep evidence so multi-account censuses stay valid.
    for member in authority
        .retirement_members
        .iter_mut()
        .filter(|member| member.scope == 0)
    {
        if recorded {
            member.evidence.observed_sweep = sweep_id;
            member.evidence.completed_sweeps.clear();
            member.evidence.missing_complete = 0;
        } else {
            // The member was last observed under a sweep no longer in the
            // authority and missed the current baseline completion: encode
            // that as a genuine two-miss absence so persisted decode accepts
            // the census and membership resolves through enumeration.
            member.evidence.observed_sweep = baseline_sweep;
            member.evidence.completed_sweeps.clear();
            member.evidence.missing_complete = 2;
        }
    }
    Ok(authority)
}

pub(crate) fn committed_miss_tracker_snapshot_with_authority(
    entries: &[EndpointEvidence<'_>],
    digest: &[u8; 32],
    claim: &MissTrackerClaim,
) -> TestResult<Vec<u8>> {
    let authority = miss_tracker_authority(entries, claim)?;
    let MissTrackerClaim {
        sweep_id,
        list_functions_outcome,
        ..
    } = *claim;
    let edges = ReferenceSection::new(Vec::new())?;
    let edge_bytes = edges.encode_to_vec()?;
    let edge_count = u32::try_from(edges.entries().len())?;
    let (source_directory, source_file) = reference_records::committed_file(
        entries,
        RecordOutcome::Complete,
        None,
        Some((edge_count, &edge_bytes)),
        Some(&authority),
    )?;
    let records = source_directory
        .verify(SectionKind::Records, &source_file)?
        .bytes
        .to_vec();
    let authority = source_directory
        .verify(SectionKind::Authority, &source_file)?
        .bytes
        .to_vec();
    let mut identity = Vec::new();
    minicbor::Encoder::new(&mut identity)
        .array(3)?
        .u8(1)?
        .u8(0)?
        .bytes(digest)?;
    let completion = list_functions_outcome == ScopeOutcome::Complete;
    let sweep = sweep_bytes_for_miss_tracker(sweep_id, list_functions_outcome, completion)?;
    let authority_count = source_directory
        .verify(SectionKind::Authority, &source_file)?
        .frame
        .count;
    let record_count = u32::try_from(entries.len())?;
    let payloads = vec![
        identity,
        sweep,
        empty_record_list()?,
        empty_record_list()?,
        edge_bytes,
        authority,
        records,
    ];
    let counts = [
        1,
        u32::try_from(LAMBDA_FUNCTION_OPERATIONS.len())?,
        0,
        0,
        edge_count,
        authority_count,
        record_count,
    ];
    seal_snapshot(&payloads, &counts)
}

pub(crate) fn committed_miss_tracker_snapshot_with_generation(
    entries: &[EndpointEvidence<'_>],
    digest: &[u8; 32],
    sweep_id: &'static str,
    sequence: u64,
    list_functions_outcome: ScopeOutcome,
    generation: u64,
) -> TestResult<Vec<u8>> {
    committed_miss_tracker_snapshot_with_authority(
        entries,
        digest,
        &MissTrackerClaim {
            sweep_id,
            sequence,
            list_functions_outcome,
            generation,
            authority_outcome: if list_functions_outcome == ScopeOutcome::Complete {
                RecordOutcome::Complete
            } else {
                RecordOutcome::Failed
            },
            authority_complete: list_functions_outcome == ScopeOutcome::Complete,
            authority_generation: generation,
        },
    )
}

fn sweep_bytes_for_miss_tracker(
    sweep_id: &str,
    list_functions_outcome: ScopeOutcome,
    complete: bool,
) -> TestResult<Vec<u8>> {
    let identity = SweepIdentity::new(SweepIdentityInput {
        partition: Partition::Aws,
        accounts: vec![AccountId::parse(ACCOUNT)?],
        regions: vec![Region::parse(REGION)?],
        services: vec![ServiceId::parse("lambda")?],
        operations: LAMBDA_FUNCTION_OPERATIONS
            .iter()
            .map(|operation| OperationId::parse(operation))
            .collect::<Result<Vec<_>, _>>()?,
        mode: SweepMode::Full,
        started_at: EpochMillis::new(0)?,
        finished_at: EpochMillis::new(1)?,
        completion: if complete {
            SweepCompletion::Complete
        } else {
            SweepCompletion::Incomplete
        },
        sweep_id: ResourceId::parse(sweep_id)?,
    })?;
    let coverage = LAMBDA_FUNCTION_OPERATIONS
        .iter()
        .map(|operation| {
            Ok(ScopeCoverage::new(
                AccountId::parse(ACCOUNT)?,
                Region::parse(REGION)?,
                ServiceId::parse("lambda")?,
                OperationId::parse(operation)?,
                if *operation == "ListFunctions" {
                    list_functions_outcome
                } else {
                    ScopeOutcome::Complete
                },
            ))
        })
        .collect::<TestResult<Vec<_>>>()?;
    Ok(SweepSnapshot::new(identity, coverage)?.to_bytes()?)
}

fn committed_snapshot_with_sweep(
    entries: &[EndpointEvidence<'_>],
    digest: &[u8; 32],
    edges: &ReferenceSection<'_>,
    outcome: ScopeOutcome,
    complete: bool,
) -> TestResult<Vec<u8>> {
    let edge_bytes = edges.encode_to_vec()?;
    let authority = reference_records::authority_for(entries)?;
    let edge_count = u32::try_from(edges.entries().len())?;
    let (source_directory, source_file) = reference_records::committed_file(
        entries,
        RecordOutcome::Complete,
        None,
        Some((edge_count, &edge_bytes)),
        Some(&authority),
    )?;
    let records = source_directory
        .verify(SectionKind::Records, &source_file)?
        .bytes
        .to_vec();
    let authority = source_directory
        .verify(SectionKind::Authority, &source_file)?
        .bytes
        .to_vec();
    let mut identity = Vec::new();
    minicbor::Encoder::new(&mut identity)
        .array(3)?
        .u8(1)?
        .u8(0)?
        .bytes(digest)?;
    let sweep = sweep_bytes_with_completion(outcome, complete)?;
    let authority_count = u32::try_from(
        source_directory
            .verify(SectionKind::Authority, &source_file)?
            .frame
            .count,
    )?;
    let record_count = u32::try_from(entries.len())?;
    let payloads = vec![
        identity,
        sweep,
        empty_record_list()?,
        empty_record_list()?,
        edge_bytes,
        authority,
        records,
    ];
    let counts = [
        1,
        LAMBDA_FUNCTION_OPERATIONS.len() as u32,
        0,
        0,
        edge_count,
        authority_count,
        record_count,
    ];
    seal_snapshot(&payloads, &counts)
}

fn committed_snapshot_with_references_and_state(
    entries: &[EndpointEvidence<'_>],
    digest: &[u8; 32],
    retired_resource: Option<u32>,
    authority_generation: u64,
    edges: &ReferenceSection<'_>,
) -> TestResult<Vec<u8>> {
    let edge_bytes = edges.encode_to_vec()?;
    let mut authority = reference_records::authority_for(entries)?;
    set_authority_generation(&mut authority, authority_generation);
    retire_resource(&mut authority, retired_resource)?;
    let edge_count = u32::try_from(edges.entries().len())?;
    let (source_directory, source_file) = reference_records::committed_file(
        entries,
        RecordOutcome::Complete,
        None,
        Some((edge_count, &edge_bytes)),
        Some(&authority),
    )?;
    let records = source_directory
        .verify(SectionKind::Records, &source_file)?
        .bytes
        .to_vec();
    let authority = source_directory
        .verify(SectionKind::Authority, &source_file)?
        .bytes
        .to_vec();
    let mut identity = Vec::new();
    minicbor::Encoder::new(&mut identity)
        .array(3)?
        .u8(1)?
        .u8(0)?
        .bytes(digest)?;
    let payloads = vec![
        identity,
        sweep_bytes()?,
        empty_record_list()?,
        empty_record_list()?,
        edge_bytes,
        authority,
        records,
    ];
    let authority_count = u32::try_from(
        source_directory
            .verify(SectionKind::Authority, &source_file)?
            .frame
            .count,
    )?;
    let record_count = u32::try_from(entries.len())?;
    let counts = [
        1,
        LAMBDA_FUNCTION_OPERATIONS.len() as u32,
        0,
        0,
        edge_count,
        authority_count,
        record_count,
    ];
    seal_snapshot(&payloads, &counts)
}

fn set_authority_generation(authority: &mut AuthoritySnapshot<'_>, generation: u64) {
    for scope in &mut authority.scopes {
        for sweep in &mut scope.sweeps {
            sweep.generation = generation;
            sweep.authority_generation = generation;
        }
    }
}

fn retire_resource(authority: &mut AuthoritySnapshot<'_>, resource: Option<u32>) -> TestResult {
    let Some(resource) = resource else {
        return Ok(());
    };
    let row = authority
        .retirement_members
        .iter_mut()
        .find(|row| row.resource == resource)
        .ok_or("retired resource is outside the census")?;
    row.evidence.observed_sweep = "seen";
    row.evidence.completed_sweeps = vec!["miss1", "miss2"];
    row.evidence.missing_complete = 2;
    Ok(())
}

fn seal_snapshot(payloads: &[Vec<u8>], counts: &[u32; 7]) -> TestResult<Vec<u8>> {
    let kinds = [
        SectionKind::Identity,
        SectionKind::Sweep,
        SectionKind::History,
        SectionKind::Tags,
        SectionKind::Edges,
        SectionKind::Authority,
        SectionKind::Records,
    ];
    let mut directory_length = 4096_u64;
    for _ in 0..8 {
        let mut offset = directory_length;
        let mut frames = Vec::new();
        frames.try_reserve_exact(kinds.len())?;
        for ((kind, payload), count) in kinds.iter().zip(payloads).zip(counts) {
            let length = u64::try_from(payload.len())?;
            frames.push(SectionFrame {
                kind: *kind,
                version: 1,
                codec: SectionCodec::Cbor,
                count: *count,
                offset,
                length,
                digest: Sha256::digest(payload).into(),
            });
            offset = offset.checked_add(length).ok_or("snapshot size overflow")?;
        }
        let directory = SectionDirectory::build(0x7f, frames, offset)?;
        let header = directory.encode()?;
        if u64::try_from(header.len())? == directory_length {
            let mut file = header;
            for payload in payloads {
                file.try_reserve(payload.len())?;
                file.extend_from_slice(payload);
            }
            return Ok(file);
        }
        directory_length = u64::try_from(header.len())?;
    }
    Err("snapshot directory size did not converge".into())
}

pub(crate) fn catalog_bytes() -> TestResult<Vec<u8>> {
    Ok(std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../catalog/aws-api.catalog"
    ))?)
}

pub(crate) fn runtime_catalog<'a>(
    bytes: &'a [u8],
) -> Result<RuntimeCatalog<'a>, inventory_core::catalog::runtime::RuntimeCatalogError> {
    RuntimeCatalog::from_bytes(bytes)
}

use inventory_assessment::snapshot::s02::{
    ScopeCoverage, SweepCodecError, SweepCompletion, SweepIdentity, SweepIdentityInput, SweepMode,
    SweepSnapshot,
};
use inventory_core::inventory::{
    AccountId, EpochMillis, OperationId, Region, ResourceId, ScopeOutcome, ServiceId,
};
use inventory_fleet_core::Partition;

fn identity(
    partition: Partition,
    region: Region,
    completion: SweepCompletion,
    start: i64,
    finish: i64,
) -> Result<SweepIdentity, SweepCodecError> {
    SweepIdentity::new(SweepIdentityInput {
        partition,
        accounts: vec![AccountId::parse("111111111111").map_err(|_| SweepCodecError::Invalid)?],
        regions: vec![region],
        services: vec![ServiceId::parse("s3").map_err(|_| SweepCodecError::Invalid)?],
        operations: vec![OperationId::parse("ListBuckets").map_err(|_| SweepCodecError::Invalid)?],
        mode: SweepMode::Full,
        started_at: EpochMillis::new(start).map_err(|_| SweepCodecError::Invalid)?,
        finished_at: EpochMillis::new(finish).map_err(|_| SweepCodecError::Invalid)?,
        completion,
        sweep_id: ResourceId::parse("sweep-0001").map_err(|_| SweepCodecError::Invalid)?,
    })
}

fn coverage(region: Region, outcome: ScopeOutcome) -> Result<ScopeCoverage, SweepCodecError> {
    Ok(ScopeCoverage::new(
        AccountId::parse("111111111111").map_err(|_| SweepCodecError::Invalid)?,
        region,
        ServiceId::parse("s3").map_err(|_| SweepCodecError::Invalid)?,
        OperationId::parse("ListBuckets").map_err(|_| SweepCodecError::Invalid)?,
        outcome,
    ))
}

#[test]
fn selected_scope_survives_encoding_and_consuming_decode() -> Result<(), SweepCodecError> {
    let identity = identity(
        Partition::AwsCn,
        Region::parse("cn-north-1").map_err(|_| SweepCodecError::Invalid)?,
        SweepCompletion::Complete,
        1700000000000,
        1700000000001,
    )?;
    let scope = coverage(
        Region::parse("cn-north-1").map_err(|_| SweepCodecError::Invalid)?,
        ScopeOutcome::Complete,
    )?;
    let snapshot = SweepSnapshot::new(identity, vec![scope])?;
    let bytes = snapshot.to_bytes()?;
    let reopened = SweepSnapshot::decode(&bytes)?;
    assert_eq!(reopened, snapshot);
    assert_eq!(reopened.identity().partition(), Partition::AwsCn);
    assert_eq!(reopened.identity().accounts()[0].as_str(), "111111111111");
    assert_eq!(reopened.identity().regions(), &[Region::parse("cn-north-1").map_err(|_| SweepCodecError::Invalid)?]);
    assert_eq!(reopened.identity().services()[0].as_str(), "s3");
    assert_eq!(reopened.identity().operations()[0].as_str(), "ListBuckets");
    assert_eq!(reopened.identity().mode(), SweepMode::Full);
    assert_eq!(reopened.identity().started_at().value(), 1700000000000);
    assert_eq!(reopened.identity().finished_at().value(), 1700000000001);
    assert_eq!(reopened.identity().completion(), SweepCompletion::Complete);
    assert_eq!(reopened.identity().sweep_id().as_str(), "sweep-0001");
    assert_eq!(reopened.coverage()[0].outcome(), ScopeOutcome::Complete);
    Ok(())
}

#[test]
fn reversed_interval_is_rejected_immediately_after_valid_decode() -> Result<(), SweepCodecError> {
    let valid_identity = identity(
        Partition::Aws,
        Region::Global,
        SweepCompletion::Complete,
        10,
        11,
    )?;
    let valid = SweepSnapshot::new(
        valid_identity,
        vec![coverage(Region::Global, ScopeOutcome::Complete)?],
    )?;
    let accepted_bytes = valid.to_bytes()?;
    assert_eq!(SweepSnapshot::decode(&accepted_bytes)?, valid);
    let rejected = identity(
        Partition::Aws,
        Region::Global,
        SweepCompletion::Incomplete,
        12,
        11,
    );
    assert_eq!(rejected, Err(SweepCodecError::Invalid));
    let unchanged = SweepSnapshot::decode(&accepted_bytes)?;
    assert_eq!(unchanged.identity().finished_at().value(), 11);
    Ok(())
}

#[test]
fn global_scope_has_one_partition_scoped_coverage_record() -> Result<(), SweepCodecError> {
    let identity = identity(
        Partition::AwsUsGov,
        Region::Global,
        SweepCompletion::Complete,
        1,
        1,
    )?;
    let entry = coverage(Region::Global, ScopeOutcome::Complete)?;
    let accepted = SweepSnapshot::new(identity.clone(), vec![entry.clone()])?;
    assert_eq!(accepted.coverage().len(), 1);
    assert_eq!(accepted.identity().partition(), Partition::AwsUsGov);
    let repeated = SweepSnapshot::new(identity, vec![entry.clone(), entry]);
    assert_eq!(repeated, Err(SweepCodecError::Invalid));
    Ok(())
}

#[test]
fn completed_sweep_rejects_partial_missing_and_unselected_coverage() -> Result<(), SweepCodecError> {
    let selected = identity(
        Partition::Aws,
        Region::Global,
        SweepCompletion::Complete,
        1,
        2,
    )?;
    assert_eq!(SweepSnapshot::new(selected.clone(), Vec::new()), Err(SweepCodecError::Invalid));
    assert_eq!(
        SweepSnapshot::new(selected.clone(), vec![coverage(Region::Global, ScopeOutcome::Partial)?]),
        Err(SweepCodecError::Invalid),
    );
    let outside = coverage(
        Region::parse("us-east-1").map_err(|_| SweepCodecError::Invalid)?,
        ScopeOutcome::Complete,
    )?;
    assert_eq!(SweepSnapshot::new(selected, vec![outside]), Err(SweepCodecError::Invalid));
    let partial_identity = identity(
        Partition::Aws,
        Region::Global,
        SweepCompletion::Incomplete,
        1,
        2,
    )?;
    let incomplete = SweepSnapshot::new(
        partial_identity,
        vec![coverage(Region::Global, ScopeOutcome::Unobserved)?],
    )?;
    assert_eq!(incomplete.coverage()[0].outcome(), ScopeOutcome::Unobserved);
    Ok(())
}

#[test]
fn partition_and_scope_selection_follow_inventory_identifier_rules() -> Result<(), SweepCodecError> {
    let mismatched_partition = identity(
        Partition::Aws,
        Region::parse("cn-north-1").map_err(|_| SweepCodecError::Invalid)?,
        SweepCompletion::Incomplete,
        1,
        2,
    );
    assert_eq!(mismatched_partition, Err(SweepCodecError::Invalid));
    let duplicate_accounts = SweepIdentity::new(SweepIdentityInput {
        partition: Partition::Aws,
        accounts: vec![
            AccountId::parse("111111111111").map_err(|_| SweepCodecError::Invalid)?,
            AccountId::parse("111111111111").map_err(|_| SweepCodecError::Invalid)?,
        ],
        regions: vec![Region::Global],
        services: vec![ServiceId::parse("s3").map_err(|_| SweepCodecError::Invalid)?],
        operations: vec![OperationId::parse("ListBuckets").map_err(|_| SweepCodecError::Invalid)?],
        mode: SweepMode::Selected,
        started_at: EpochMillis::new(1).map_err(|_| SweepCodecError::Invalid)?,
        finished_at: EpochMillis::new(2).map_err(|_| SweepCodecError::Invalid)?,
        completion: SweepCompletion::Incomplete,
        sweep_id: ResourceId::parse("sweep-1").map_err(|_| SweepCodecError::Invalid)?,
    });
    assert_eq!(duplicate_accounts, Err(SweepCodecError::Invalid));
    Ok(())
}

#[test]
fn decode_rejects_trailing_bytes_and_unknown_version() -> Result<(), SweepCodecError> {
    let snapshot = SweepSnapshot::new(
        identity(Partition::Aws, Region::Global, SweepCompletion::Complete, 0, 0)?,
        vec![coverage(Region::Global, ScopeOutcome::Complete)?],
    )?;
    let bytes = snapshot.to_bytes()?;
    let mut trailing = bytes.clone();
    trailing.push(0);
    assert_eq!(SweepSnapshot::decode(&trailing), Err(SweepCodecError::Invalid));
    let mut unknown_version = minicbor::Decoder::new(&bytes);
    let _ = unknown_version.array().map_err(|_| SweepCodecError::Invalid)?;
    let version_offset = unknown_version.position();
    let mut changed = bytes;
    let version_byte = changed.get_mut(version_offset).ok_or(SweepCodecError::Invalid)?;
    *version_byte = 2;
    assert_eq!(SweepSnapshot::decode(&changed), Err(SweepCodecError::Invalid));
    Ok(())
}
#[test]
fn decoded_fields_reject_invalid_time_and_unknown_coverage_status() -> Result<(), Box<dyn std::error::Error>> {
    let make_bytes = |start: i64, finish: i64, status: u8| {
        let mut encoder = minicbor::Encoder::new(Vec::new());
        encoder.array(12)?.u32(1)?.u8(0)?;
        encoder.array(1)?.str("111111111111")?;
        encoder.array(1)?.str("global")?;
        encoder.array(1)?.str("s3")?;
        encoder.array(1)?.str("ListBuckets")?;
        encoder.u8(0)?.i64(start)?.i64(finish)?.u8(0)?.str("sweep-1")?;
        encoder.array(1)?.array(5)?.str("111111111111")?.str("global")?
            .str("s3")?.str("ListBuckets")?.u8(status)?;
        Ok::<Vec<u8>, minicbor::encode::Error<std::convert::Infallible>>(encoder.into_writer())
    };
    assert_eq!(
        SweepSnapshot::decode(&make_bytes(2, 1, 0)?),
        Err(SweepCodecError::Invalid),
    );
    assert_eq!(
        SweepSnapshot::decode(&make_bytes(1, 1, 99)?),
        Err(SweepCodecError::Invalid),
    );
    Ok(())
}

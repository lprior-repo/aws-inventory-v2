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

use inventory_assessment::snapshot::s02::{
    MAX_SWEEP_ACCOUNTS, MAX_SWEEP_CODEC_BYTES, MAX_SWEEP_COVERAGE, MAX_SWEEP_OPERATIONS,
    MAX_SWEEP_REGIONS, MAX_SWEEP_SERVICES, ScopeCoverage, SweepCodecError, SweepCompletion,
    SweepIdentity, SweepIdentityInput, SweepMode, SweepSnapshot,
};
use inventory_core::inventory::{
    AccountId, EpochMillis, OperationId, Region, ResourceId, ScopeOutcome, ServiceId,
};
use inventory_fleet_core::Partition;
use proptest::prelude::*;

proptest! {
    #![proptest_config(ProptestConfig {
        rng_seed: proptest::test_runner::RngSeed::Fixed(7391),
        ..ProptestConfig::default()
    })]

    #[test]
    fn arbitrary_bytes_decode_to_errors_or_canonical_snapshots(
        bytes in prop::collection::vec(any::<u8>(), 0..2048)
    ) {
        if let Ok(snapshot) = SweepSnapshot::decode(&bytes) {
            let canonical = snapshot.to_bytes().expect("valid decoded snapshot encodes");
            prop_assert_eq!(
                SweepSnapshot::decode_for_identity(&canonical, snapshot.identity()),
                Ok(snapshot),
            );
        }
    }

    #[test]
    fn generated_valid_sweeps_roundtrip(
        partition_code in 0_u8..3,
        account_number in 0_u64..1_000_000_000_000,
        started_at in 0_i64..i64::MAX - 1,
        selected in any::<bool>(),
    ) {
        let partition = match partition_code {
            0 => Partition::Aws,
            1 => Partition::AwsCn,
            _ => Partition::AwsUsGov,
        };
        let account = AccountId::parse(&format!("{account_number:012}"))
            .expect("generated account is 12 digits");
        let inner_started_at = EpochMillis::new(started_at).expect("generated time is nonnegative");
        let finished_at = EpochMillis::new(inner_started_at.value() + 1)
            .expect("generated adjacent time is nonnegative");
        let sweep_identity = SweepIdentity::new(SweepIdentityInput {
            partition,
            accounts: vec![account.clone()],
            regions: vec![Region::Global],
            services: vec![ServiceId::parse("s3").expect("fixed service is valid")],
            operations: vec![OperationId::parse("ListBuckets").expect("fixed operation is valid")],
            mode: if selected { SweepMode::Selected } else { SweepMode::Full },
            started_at: inner_started_at,
            finished_at,
            completion: SweepCompletion::Complete,
            sweep_id: ResourceId::parse("sweep-generated").expect("fixed sweep id is valid"),
        })
        .expect("generated selection is valid");
        let generated_coverage = ScopeCoverage::new(
            account,
            Region::Global,
            ServiceId::parse("s3").expect("fixed service is valid"),
            OperationId::parse("ListBuckets").expect("fixed operation is valid"),
            ScopeOutcome::Complete,
        );
        let snapshot = SweepSnapshot::new(sweep_identity.clone(), vec![generated_coverage])
        .expect("complete scope is covered");
        let encoded = snapshot.to_bytes().expect("bounded snapshot encodes");
        prop_assert_eq!(
            SweepSnapshot::decode_for_identity(&encoded, &sweep_identity),
            Ok(snapshot),
        );
    }
}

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

#[derive(Clone, Copy)]
enum IdentityField {
    Partition,
    Accounts,
    Regions,
    Services,
    Operations,
    Mode,
    StartedAt,
    FinishedAt,
    Completion,
    SweepId,
}

fn identity_changed(
    base: &SweepIdentity,
    field: IdentityField,
) -> Result<SweepIdentity, SweepCodecError> {
    let start = base.started_at().value();
    let finish = base.finished_at().value();
    SweepIdentity::new(SweepIdentityInput {
        partition: if matches!(field, IdentityField::Partition) {
            Partition::AwsUsGov
        } else {
            base.partition()
        },
        accounts: if matches!(field, IdentityField::Accounts) {
            vec![AccountId::parse("222222222222").map_err(|_| SweepCodecError::Invalid)?]
        } else {
            base.accounts().to_vec()
        },
        regions: if matches!(field, IdentityField::Regions) {
            vec![Region::parse("us-east-1").map_err(|_| SweepCodecError::Invalid)?]
        } else {
            base.regions().to_vec()
        },
        services: if matches!(field, IdentityField::Services) {
            vec![ServiceId::parse("ec2").map_err(|_| SweepCodecError::Invalid)?]
        } else {
            base.services().to_vec()
        },
        operations: if matches!(field, IdentityField::Operations) {
            vec![OperationId::parse("GetBucketLocation").map_err(|_| SweepCodecError::Invalid)?]
        } else {
            base.operations().to_vec()
        },
        mode: if matches!(field, IdentityField::Mode) {
            SweepMode::Selected
        } else {
            base.mode()
        },
        started_at: EpochMillis::new(if matches!(field, IdentityField::StartedAt) {
            start.checked_add(1).ok_or(SweepCodecError::Invalid)?
        } else {
            start
        })
        .map_err(|_| SweepCodecError::Invalid)?,
        finished_at: EpochMillis::new(if matches!(field, IdentityField::FinishedAt) {
            finish.checked_add(1).ok_or(SweepCodecError::Invalid)?
        } else {
            finish
        })
        .map_err(|_| SweepCodecError::Invalid)?,
        completion: if matches!(field, IdentityField::Completion) {
            SweepCompletion::Incomplete
        } else {
            base.completion()
        },
        sweep_id: if matches!(field, IdentityField::SweepId) {
            ResourceId::parse("sweep-0002").map_err(|_| SweepCodecError::Invalid)?
        } else {
            base.sweep_id().clone()
        },
    })
}

fn oversized_list_bytes(field: u8) -> Result<Vec<u8>, SweepCodecError> {
    let mut encoder = minicbor::Encoder::new(Vec::new());
    encoder
        .array(12)
        .map_err(|_| SweepCodecError::Encode)?
        .u32(1)
        .map_err(|_| SweepCodecError::Encode)?
        .u8(0)
        .map_err(|_| SweepCodecError::Encode)?;
    let account_count =
        u64::try_from(MAX_SWEEP_ACCOUNTS + 1).map_err(|_| SweepCodecError::Bounds)?;
    let region_count = u64::try_from(MAX_SWEEP_REGIONS + 1).map_err(|_| SweepCodecError::Bounds)?;
    let service_count =
        u64::try_from(MAX_SWEEP_SERVICES + 1).map_err(|_| SweepCodecError::Bounds)?;
    let operation_count =
        u64::try_from(MAX_SWEEP_OPERATIONS + 1).map_err(|_| SweepCodecError::Bounds)?;
    let coverage_count =
        u64::try_from(MAX_SWEEP_COVERAGE + 1).map_err(|_| SweepCodecError::Bounds)?;
    if field == 0 {
        encoder
            .array(account_count)
            .map_err(|_| SweepCodecError::Encode)?;
        return Ok(encoder.into_writer());
    }
    encoder
        .array(1)
        .map_err(|_| SweepCodecError::Encode)?
        .str("111111111111")
        .map_err(|_| SweepCodecError::Encode)?;
    if field == 1 {
        encoder
            .array(region_count)
            .map_err(|_| SweepCodecError::Encode)?;
        return Ok(encoder.into_writer());
    }
    encoder
        .array(1)
        .map_err(|_| SweepCodecError::Encode)?
        .str("global")
        .map_err(|_| SweepCodecError::Encode)?;
    if field == 2 {
        encoder
            .array(service_count)
            .map_err(|_| SweepCodecError::Encode)?;
        return Ok(encoder.into_writer());
    }
    encoder
        .array(1)
        .map_err(|_| SweepCodecError::Encode)?
        .str("s3")
        .map_err(|_| SweepCodecError::Encode)?;
    if field == 3 {
        encoder
            .array(operation_count)
            .map_err(|_| SweepCodecError::Encode)?;
        return Ok(encoder.into_writer());
    }
    encoder
        .array(1)
        .map_err(|_| SweepCodecError::Encode)?
        .str("ListBuckets")
        .map_err(|_| SweepCodecError::Encode)?
        .u8(0)
        .map_err(|_| SweepCodecError::Encode)?
        .i64(1)
        .map_err(|_| SweepCodecError::Encode)?
        .i64(1)
        .map_err(|_| SweepCodecError::Encode)?
        .u8(0)
        .map_err(|_| SweepCodecError::Encode)?
        .str("sweep-1")
        .map_err(|_| SweepCodecError::Encode)?;
    encoder
        .array(coverage_count)
        .map_err(|_| SweepCodecError::Encode)?;
    Ok(encoder.into_writer())
}

fn swap_encoded_text(bytes: &mut [u8], left: &str, right: &str) -> Result<(), SweepCodecError> {
    if left.len() != right.len() {
        return Err(SweepCodecError::Invalid);
    }
    let left_start = bytes
        .windows(left.len())
        .position(|window| window == left.as_bytes())
        .ok_or(SweepCodecError::Invalid)?;
    let right_start = bytes
        .windows(right.len())
        .position(|window| window == right.as_bytes())
        .ok_or(SweepCodecError::Invalid)?;
    let left_end = left_start
        .checked_add(left.len())
        .ok_or(SweepCodecError::Invalid)?;
    let right_end = right_start
        .checked_add(right.len())
        .ok_or(SweepCodecError::Invalid)?;
    bytes
        .get_mut(left_start..left_end)
        .ok_or(SweepCodecError::Invalid)?
        .copy_from_slice(right.as_bytes());
    bytes
        .get_mut(right_start..right_end)
        .ok_or(SweepCodecError::Invalid)?
        .copy_from_slice(left.as_bytes());
    Ok(())
}
fn read_single_text_list(
    decoder: &mut minicbor::Decoder<'_>,
    expected: &str,
) -> Result<(), SweepCodecError> {
    if decoder.array().map_err(|_| SweepCodecError::Invalid)? != Some(1)
        || decoder.str().map_err(|_| SweepCodecError::Invalid)? != expected
    {
        return Err(SweepCodecError::Invalid);
    }
    Ok(())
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
    let expected = snapshot.identity().clone();
    let reopened = SweepSnapshot::decode_for_identity(&bytes, &expected)?;
    assert_eq!(reopened, snapshot);
    assert_eq!(reopened.identity().partition(), Partition::AwsCn);
    assert_eq!(reopened.identity().accounts()[0].as_str(), "111111111111");
    assert_eq!(
        reopened.identity().regions(),
        &[Region::parse("cn-north-1").map_err(|_| SweepCodecError::Invalid)?]
    );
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
fn decoding_rejects_each_changed_identity_field() -> Result<(), SweepCodecError> {
    let base = identity(
        Partition::Aws,
        Region::Global,
        SweepCompletion::Complete,
        10,
        11,
    )?;
    let snapshot = SweepSnapshot::new(
        base.clone(),
        vec![coverage(Region::Global, ScopeOutcome::Complete)?],
    )?;
    let bytes = snapshot.to_bytes()?;
    assert_eq!(SweepSnapshot::decode_for_identity(&bytes, &base)?, snapshot,);
    for field in [
        IdentityField::Partition,
        IdentityField::Accounts,
        IdentityField::Regions,
        IdentityField::Services,
        IdentityField::Operations,
        IdentityField::Mode,
        IdentityField::StartedAt,
        IdentityField::FinishedAt,
        IdentityField::Completion,
        IdentityField::SweepId,
    ] {
        let changed = identity_changed(&base, field)?;
        assert_eq!(
            SweepSnapshot::decode_for_identity(&bytes, &changed),
            Err(SweepCodecError::Invalid),
        );
    }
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
    let mut decoder = minicbor::Decoder::new(&accepted_bytes);
    if decoder.array().map_err(|_| SweepCodecError::Invalid)? != Some(12) {
        return Err(SweepCodecError::Invalid);
    }
    decoder.u32().map_err(|_| SweepCodecError::Invalid)?;
    decoder.u8().map_err(|_| SweepCodecError::Invalid)?;
    read_single_text_list(&mut decoder, "111111111111")?;
    read_single_text_list(&mut decoder, "global")?;
    read_single_text_list(&mut decoder, "s3")?;
    read_single_text_list(&mut decoder, "ListBuckets")?;
    decoder.u8().map_err(|_| SweepCodecError::Invalid)?;
    let started_at_offset = decoder.position();
    assert_eq!(decoder.i64().map_err(|_| SweepCodecError::Invalid)?, 10);
    let finished_at_offset = decoder.position();
    assert_eq!(decoder.i64().map_err(|_| SweepCodecError::Invalid)?, 11);
    let mut reversed_bytes = accepted_bytes.clone();
    *reversed_bytes
        .get_mut(started_at_offset)
        .ok_or(SweepCodecError::Invalid)? = 11;
    *reversed_bytes
        .get_mut(finished_at_offset)
        .ok_or(SweepCodecError::Invalid)? = 10;
    assert_eq!(
        SweepSnapshot::decode(&reversed_bytes),
        Err(SweepCodecError::Invalid),
    );
    let unchanged = SweepSnapshot::decode(&accepted_bytes)?;
    assert_eq!(unchanged.identity().finished_at().value(), 11);
    Ok(())
}

#[test]
fn global_scope_has_one_partition_scoped_coverage_record() -> Result<(), SweepCodecError> {
    for partition in [Partition::Aws, Partition::AwsCn, Partition::AwsUsGov] {
        let identity = identity(partition, Region::Global, SweepCompletion::Complete, 1, 1)?;
        let entry = coverage(Region::Global, ScopeOutcome::Complete)?;
        let accepted = SweepSnapshot::new(identity.clone(), vec![entry.clone()])?;
        let reopened = SweepSnapshot::decode(&accepted.to_bytes()?)?;
        assert_eq!(reopened.coverage().len(), 1);
        assert_eq!(reopened.identity().partition(), partition);
        let repeated = SweepSnapshot::new(identity, vec![entry.clone(), entry]);
        assert_eq!(repeated, Err(SweepCodecError::Invalid));
    }
    Ok(())
}

#[test]
fn completed_sweep_rejects_partial_missing_and_unselected_coverage() -> Result<(), SweepCodecError>
{
    let selected = identity(
        Partition::Aws,
        Region::Global,
        SweepCompletion::Complete,
        1,
        2,
    )?;
    assert_eq!(
        SweepSnapshot::new(selected.clone(), Vec::new()),
        Err(SweepCodecError::Invalid)
    );
    assert_eq!(
        SweepSnapshot::new(
            selected.clone(),
            vec![coverage(Region::Global, ScopeOutcome::Partial)?]
        ),
        Err(SweepCodecError::Invalid),
    );
    let outside = coverage(
        Region::parse("us-east-1").map_err(|_| SweepCodecError::Invalid)?,
        ScopeOutcome::Complete,
    )?;
    assert_eq!(
        SweepSnapshot::new(selected, vec![outside]),
        Err(SweepCodecError::Invalid)
    );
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
fn reopening_commercial_sweeps_rejects_isolated_and_sovereign_regions()
-> Result<(), Box<dyn std::error::Error>> {
    let selected = identity(
        Partition::Aws,
        Region::parse("eu-west-1")?,
        SweepCompletion::Incomplete,
        1,
        2,
    )?;
    let original = SweepSnapshot::new(selected, Vec::new())?;
    let encoded = original.to_bytes()?;
    assert_eq!(SweepSnapshot::decode(&encoded)?, original);
    let field = minicbor::to_vec("eu-west-1")?;
    let start = encoded
        .windows(field.len())
        .position(|w| w == field)
        .ok_or("region missing from sweep")?;
    let reopen = |region: &str| -> Result<_, Box<dyn std::error::Error>> {
        let mut wire = encoded.clone();
        wire.splice(start..start + field.len(), minicbor::to_vec(region)?);
        Ok(SweepSnapshot::decode(&wire))
    };
    assert_eq!(
        reopen("eu-central-1")??.identity().regions(),
        &[Region::parse("eu-central-1")?]
    );
    for region in [
        "eu-isoe-west-1",
        "eu-isoe-west-2",
        "eusc-de-east-1",
        "eusc-de-east-2",
        "us-gov-west-1",
    ] {
        assert_eq!(reopen(region)?, Err(SweepCodecError::Invalid), "{region}");
    }
    Ok(())
}

#[test]
fn partition_and_scope_selection_follow_inventory_identifier_rules() -> Result<(), SweepCodecError>
{
    for region in ["cn-north-1", "eu-isoe-west-1", "eusc-de-east-1"] {
        let mismatched_partition = identity(
            Partition::Aws,
            Region::parse(region).map_err(|_| SweepCodecError::Invalid)?,
            SweepCompletion::Incomplete,
            1,
            2,
        );
        assert_eq!(
            mismatched_partition,
            Err(SweepCodecError::Invalid),
            "{region}"
        );
    }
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
fn complete_sweep_scope_product_over_coverage_bound_fails_closed() -> Result<(), SweepCodecError> {
    let operations = (0..513)
        .map(|index| {
            OperationId::parse(&format!("Operation{index}")).map_err(|_| SweepCodecError::Invalid)
        })
        .collect::<Result<Vec<_>, _>>()?;
    let build_identity = |completion| {
        SweepIdentity::new(SweepIdentityInput {
            partition: Partition::Aws,
            accounts: vec![
                AccountId::parse("111111111111").map_err(|_| SweepCodecError::Invalid)?,
                AccountId::parse("222222222222").map_err(|_| SweepCodecError::Invalid)?,
            ],
            regions: vec![
                Region::Global,
                Region::parse("us-east-1").map_err(|_| SweepCodecError::Invalid)?,
            ],
            services: vec![
                ServiceId::parse("ec2").map_err(|_| SweepCodecError::Invalid)?,
                ServiceId::parse("s3").map_err(|_| SweepCodecError::Invalid)?,
            ],
            operations: operations.clone(),
            mode: SweepMode::Full,
            started_at: EpochMillis::new(1).map_err(|_| SweepCodecError::Invalid)?,
            finished_at: EpochMillis::new(2).map_err(|_| SweepCodecError::Invalid)?,
            completion,
            sweep_id: ResourceId::parse("sweep-bound").map_err(|_| SweepCodecError::Invalid)?,
        })
    };
    assert_eq!(2 * 2 * 2 * operations.len(), MAX_SWEEP_COVERAGE + 8);
    let complete = build_identity(SweepCompletion::Complete)?;
    assert_eq!(
        SweepSnapshot::new(complete, Vec::new()),
        Err(SweepCodecError::Bounds),
    );
    let incomplete = SweepSnapshot::new(build_identity(SweepCompletion::Incomplete)?, Vec::new())?;
    assert!(incomplete.to_bytes()?.len() <= MAX_SWEEP_CODEC_BYTES);
    Ok(())
}

#[test]
fn decoder_rejects_over_limit_lists_and_byte_budget() -> Result<(), SweepCodecError> {
    for field in 0..=4 {
        let bytes = oversized_list_bytes(field)?;
        assert_eq!(SweepSnapshot::decode(&bytes), Err(SweepCodecError::Bounds));
    }
    let at_limit = vec![0; MAX_SWEEP_CODEC_BYTES];
    assert_eq!(
        SweepSnapshot::decode(&at_limit),
        Err(SweepCodecError::Invalid),
    );
    let over_limit = vec![0; MAX_SWEEP_CODEC_BYTES + 1];
    assert_eq!(
        SweepSnapshot::decode(&over_limit),
        Err(SweepCodecError::Bytes),
    );
    Ok(())
}

#[test]
fn decoder_rejects_unsorted_identity_lists() -> Result<(), SweepCodecError> {
    let identity = SweepIdentity::new(SweepIdentityInput {
        partition: Partition::Aws,
        accounts: vec![
            AccountId::parse("111111111111").map_err(|_| SweepCodecError::Invalid)?,
            AccountId::parse("222222222222").map_err(|_| SweepCodecError::Invalid)?,
        ],
        regions: vec![
            Region::parse("us-east-1").map_err(|_| SweepCodecError::Invalid)?,
            Region::parse("us-west-1").map_err(|_| SweepCodecError::Invalid)?,
        ],
        services: vec![
            ServiceId::parse("ec2").map_err(|_| SweepCodecError::Invalid)?,
            ServiceId::parse("rds").map_err(|_| SweepCodecError::Invalid)?,
        ],
        operations: vec![
            OperationId::parse("ListBuckets").map_err(|_| SweepCodecError::Invalid)?,
            OperationId::parse("ListObjects").map_err(|_| SweepCodecError::Invalid)?,
        ],
        mode: SweepMode::Full,
        started_at: EpochMillis::new(1).map_err(|_| SweepCodecError::Invalid)?,
        finished_at: EpochMillis::new(2).map_err(|_| SweepCodecError::Invalid)?,
        completion: SweepCompletion::Incomplete,
        sweep_id: ResourceId::parse("sweep-unsorted").map_err(|_| SweepCodecError::Invalid)?,
    })?;
    let snapshot = SweepSnapshot::new(identity, Vec::new())?;
    let bytes = snapshot.to_bytes()?;
    assert_eq!(SweepSnapshot::decode(&bytes)?, snapshot);
    for (left, right) in [
        ("111111111111", "222222222222"),
        ("us-east-1", "us-west-1"),
        ("ec2", "rds"),
        ("ListBuckets", "ListObjects"),
    ] {
        let mut unsorted = bytes.clone();
        swap_encoded_text(&mut unsorted, left, right)?;
        assert_eq!(
            SweepSnapshot::decode(&unsorted),
            Err(SweepCodecError::Invalid),
        );
    }
    Ok(())
}

#[test]
fn repeated_scope_with_different_outcomes_is_rejected() -> Result<(), SweepCodecError> {
    let identity = identity(
        Partition::Aws,
        Region::Global,
        SweepCompletion::Complete,
        1,
        2,
    )?;
    let complete = coverage(Region::Global, ScopeOutcome::Complete)?;
    let partial = coverage(Region::Global, ScopeOutcome::Partial)?;
    assert_eq!(
        SweepSnapshot::new(identity, vec![complete, partial]),
        Err(SweepCodecError::Invalid),
    );
    Ok(())
}

#[test]
fn decode_rejects_trailing_bytes_and_unknown_version() -> Result<(), SweepCodecError> {
    let snapshot = SweepSnapshot::new(
        identity(
            Partition::Aws,
            Region::Global,
            SweepCompletion::Complete,
            0,
            0,
        )?,
        vec![coverage(Region::Global, ScopeOutcome::Complete)?],
    )?;
    let bytes = snapshot.to_bytes()?;
    assert_eq!(SweepSnapshot::decode(&bytes)?, snapshot);
    assert_eq!(
        SweepSnapshot::decode_for_identity(&bytes, snapshot.identity())?,
        snapshot,
    );
    let mut truncated = bytes.clone();
    truncated.truncate(bytes.len().saturating_sub(1));
    assert_eq!(
        SweepSnapshot::decode(&truncated),
        Err(SweepCodecError::Invalid),
    );
    let mut bit_flipped = bytes.clone();
    let status_offset = bit_flipped
        .len()
        .checked_sub(1)
        .ok_or(SweepCodecError::Invalid)?;
    *bit_flipped
        .get_mut(status_offset)
        .ok_or(SweepCodecError::Invalid)? ^= 1;
    assert_eq!(
        SweepSnapshot::decode(&bit_flipped),
        Err(SweepCodecError::Invalid),
    );
    assert_eq!(
        SweepSnapshot::decode_for_identity(&bit_flipped, snapshot.identity()),
        Err(SweepCodecError::Invalid),
    );
    let mut wrong_arity = bytes.clone();
    *wrong_arity.first_mut().ok_or(SweepCodecError::Invalid)? ^= 1;
    assert_eq!(
        SweepSnapshot::decode(&wrong_arity),
        Err(SweepCodecError::Invalid),
    );
    let mut trailing = bytes.clone();
    trailing.push(0);
    assert_eq!(
        SweepSnapshot::decode(&trailing),
        Err(SweepCodecError::Invalid)
    );
    let mut unknown_version = minicbor::Decoder::new(&bytes);
    let _ = unknown_version
        .array()
        .map_err(|_| SweepCodecError::Invalid)?;
    let version_offset = unknown_version.position();
    let mut changed = bytes;
    let version_byte = changed
        .get_mut(version_offset)
        .ok_or(SweepCodecError::Invalid)?;
    *version_byte = 2;
    assert_eq!(
        SweepSnapshot::decode(&changed),
        Err(SweepCodecError::Invalid)
    );
    Ok(())
}
#[test]
fn decoded_fields_reject_invalid_time_and_unknown_coverage_status()
-> Result<(), Box<dyn std::error::Error>> {
    let make_bytes = |mode: u8, start: i64, finish: i64, status: u8| {
        let mut encoder = minicbor::Encoder::new(Vec::new());
        encoder.array(12)?.u32(1)?.u8(0)?;
        encoder.array(1)?.str("111111111111")?;
        encoder.array(1)?.str("global")?;
        encoder.array(1)?.str("s3")?;
        encoder.array(1)?.str("ListBuckets")?;
        encoder
            .u8(mode)?
            .i64(start)?
            .i64(finish)?
            .u8(0)?
            .str("sweep-0001")?;
        encoder
            .array(1)?
            .array(5)?
            .str("111111111111")?
            .str("global")?
            .str("s3")?
            .str("ListBuckets")?
            .u8(status)?;
        Ok::<Vec<u8>, minicbor::encode::Error<std::convert::Infallible>>(encoder.into_writer())
    };
    let valid_control = SweepSnapshot::new(
        identity(
            Partition::Aws,
            Region::Global,
            SweepCompletion::Complete,
            1,
            1,
        )?,
        vec![coverage(Region::Global, ScopeOutcome::Complete)?],
    )?;
    assert_eq!(
        SweepSnapshot::decode(&make_bytes(0, 1, 1, 0)?),
        Ok(valid_control),
    );
    let selected_wire = make_bytes(1, 1, 1, 0)?;
    let selected = SweepSnapshot::decode(&selected_wire)?;
    assert_eq!(selected.identity().mode(), SweepMode::Selected);
    assert_eq!(selected.to_bytes()?, selected_wire);
    for invalid in [2, u8::MAX] {
        assert_eq!(
            SweepSnapshot::decode(&make_bytes(invalid, 1, 1, 0)?),
            Err(SweepCodecError::Invalid)
        );
    }
    assert_eq!(
        SweepSnapshot::decode(&make_bytes(0, 2, 1, 0)?),
        Err(SweepCodecError::Invalid),
    );
    assert_eq!(
        SweepSnapshot::decode(&make_bytes(0, 1, 1, 99)?),
        Err(SweepCodecError::Invalid),
    );
    Ok(())
}

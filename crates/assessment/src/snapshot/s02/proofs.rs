use super::{
    ScopeCoverage, SweepCompletion, SweepIdentity, SweepIdentityInput, SweepMode, SweepSnapshot,
};
use inventory_core::inventory::{
    AccountId, EpochMillis, OperationId, Region, ResourceId, ScopeOutcome, ServiceId,
};
use inventory_fleet_core::Partition;
fn fixture_identity(start: i64, finish: i64) -> Result<SweepIdentity, super::SweepCodecError> {
    SweepIdentity::new(SweepIdentityInput {
        partition: Partition::Aws,
        accounts: vec![
            AccountId::parse("111111111111").map_err(|_| super::SweepCodecError::Invalid)?,
        ],
        regions: vec![Region::Global],
        services: vec![ServiceId::parse("s3").map_err(|_| super::SweepCodecError::Invalid)?],
        operations: vec![
            OperationId::parse("ListBuckets").map_err(|_| super::SweepCodecError::Invalid)?,
        ],
        mode: SweepMode::Full,
        started_at: EpochMillis::new(start).map_err(|_| super::SweepCodecError::Invalid)?,
        finished_at: EpochMillis::new(finish).map_err(|_| super::SweepCodecError::Invalid)?,
        completion: SweepCompletion::Complete,
        sweep_id: ResourceId::parse("sweep-1").map_err(|_| super::SweepCodecError::Invalid)?,
    })
}

fn changed_identity(field: u8) -> Option<SweepIdentity> {
    let mut identity = fixture_identity(10, 11).ok()?;
    match field {
        0 => identity.partition = Partition::AwsUsGov,
        1 => *identity.accounts.first_mut()? = AccountId::parse("222222222222").ok()?,
        2 => *identity.regions.first_mut()? = Region::parse("us-east-1").ok()?,
        3 => *identity.services.first_mut()? = ServiceId::parse("ec2").ok()?,
        4 => *identity.operations.first_mut()? = OperationId::parse("GetObject").ok()?,
        5 => identity.mode = SweepMode::Selected,
        6 => identity.started_at = EpochMillis::new(11).ok()?,
        7 => identity.finished_at = EpochMillis::new(12).ok()?,
        8 => identity.completion = SweepCompletion::Incomplete,
        9 => identity.sweep_id = ResourceId::parse("sweep-2").ok()?,
        _ => return None,
    }
    Some(identity)
}

fn assert_field_mismatch(base: &SweepIdentity, field: u8) {
    let changed = match changed_identity(field) {
        Some(value) => value,
        None => {
            assert!(false);
            return;
        }
    };
    let matches = super::compare_identity_fields(base, &changed);
    kani::cover!(
        matches.is_err(),
        "production identity field mismatch excluded"
    );
    assert!(matches.is_err());
}

#[kani::proof]
#[kani::unwind(16)]
fn global_scope_is_once_per_partition() {
    let selector: u8 = kani::any();
    let partition = match super::decode_partition(selector) {
        Ok(value) => value,
        Err(error) => {
            kani::cover!(selector == 3, "first unknown partition code rejected");
            kani::cover!(
                selector == u8::MAX,
                "maximum unknown partition code rejected"
            );
            assert_eq!(error, super::SweepCodecError::Invalid);
            assert!(selector > 2);
            return;
        }
    };
    assert!(selector <= 2);
    kani::cover!(selector == 0, "aws partition selected");
    kani::cover!(selector == 1, "china partition selected");
    kani::cover!(selector == 2, "government partition selected");
    let account = match AccountId::parse("111111111111") {
        Ok(value) => value,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let service = match ServiceId::parse("s3") {
        Ok(value) => value,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let operation = match OperationId::parse("ListBuckets") {
        Ok(value) => value,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let sweep_id = match ResourceId::parse("sweep-1") {
        Ok(value) => value,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let timestamp = match EpochMillis::new(1) {
        Ok(value) => value,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let identity = match SweepIdentity::new(SweepIdentityInput {
        partition,
        accounts: vec![account.clone()],
        regions: vec![Region::Global],
        services: vec![service.clone()],
        operations: vec![operation.clone()],
        mode: SweepMode::Full,
        started_at: timestamp,
        finished_at: timestamp,
        completion: SweepCompletion::Complete,
        sweep_id,
    }) {
        Ok(value) => value,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let scope = ScopeCoverage::new(
        account,
        Region::Global,
        service,
        operation,
        ScopeOutcome::Complete,
    );
    let accepted = match SweepSnapshot::new(identity.clone(), vec![scope.clone()]) {
        Ok(value) => value,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(accepted.coverage().len(), 1);
    assert_eq!(accepted.identity().partition(), partition);
    assert!(SweepSnapshot::new(identity, vec![scope.clone(), scope]).is_err());
}

#[kani::proof]
#[kani::unwind(16)]
fn identity_matcher_accepts_valid_identity_and_excludes_actual_field_changes() {
    let base = match fixture_identity(10, 11) {
        Ok(value) => value,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    kani::cover!(
        super::compare_identity_fields(&base, &base).is_ok(),
        "valid production identity roundtrip"
    );
    assert!(super::compare_identity_fields(&base, &base).is_ok());
    let field = kani::any::<u8>() % 10;
    assert_field_mismatch(&base, field);
    kani::cover!(field == 0, "partition differs");
    kani::cover!(field == 1, "account differs");
    kani::cover!(field == 2, "region differs");
    kani::cover!(field == 3, "service differs");
    kani::cover!(field == 4, "operation differs");
    kani::cover!(field == 5, "mode differs");
    kani::cover!(field == 6, "start differs");
    kani::cover!(field == 7, "finish differs");
    kani::cover!(field == 8, "completion differs");
    kani::cover!(field == 9, "sweep id differs");
}

#[kani::proof]
#[kani::unwind(16)]
fn production_identity_constructor_rejects_symbolic_reversed_timestamps() {
    let start: i64 = kani::any();
    let finish: i64 = kani::any();
    let result = fixture_identity(start, finish);
    kani::cover!(
        start >= 0 && finish >= 0 && start == finish && result.is_ok(),
        "symbolic equal timestamps accepted"
    );
    kani::cover!(
        start >= 0 && finish > start && result.is_ok(),
        "symbolic ordered timestamps accepted"
    );
    kani::cover!(
        start >= 0 && finish >= 0 && start > finish,
        "symbolic reversed timestamps are reachable"
    );
    if start >= 0 && start <= finish {
        assert!(result.is_ok());
    } else {
        assert!(matches!(result, Err(super::SweepCodecError::Invalid)));
    }
}

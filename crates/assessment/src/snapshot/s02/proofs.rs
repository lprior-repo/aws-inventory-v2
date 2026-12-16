use super::{
    ScopeCoverage, SweepCompletion, SweepIdentity, SweepIdentityInput, SweepMode, SweepSnapshot,
};
use inventory_core::inventory::{
    AccountId, EpochMillis, OperationId, Region, ResourceId, ScopeOutcome, ServiceId,
};
use inventory_fleet_core::Partition;

#[kani::proof]
#[kani::unwind(16)]
fn global_scope_is_once_per_partition() {
    let selector: u8 = kani::any();
    let partition = match selector {
        0 => Partition::Aws,
        1 => Partition::AwsCn,
        _ => Partition::AwsUsGov,
    };
    kani::cover!(selector == 0, "aws partition selected");
    kani::cover!(selector == 1, "china partition selected");
    kani::cover!(selector == 2, "government partition selected");
    let account = match AccountId::parse("111111111111") {
        Ok(value) => value,
        Err(_) => { assert!(false); return; }
    };
    let service = match ServiceId::parse("s3") {
        Ok(value) => value,
        Err(_) => { assert!(false); return; }
    };
    let operation = match OperationId::parse("ListBuckets") {
        Ok(value) => value,
        Err(_) => { assert!(false); return; }
    };
    let sweep_id = match ResourceId::parse("sweep-1") {
        Ok(value) => value,
        Err(_) => { assert!(false); return; }
    };
    let timestamp = match EpochMillis::new(1) {
        Ok(value) => value,
        Err(_) => { assert!(false); return; }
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
        Err(_) => { assert!(false); return; }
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
        Err(_) => { assert!(false); return; }
    };
    assert_eq!(accepted.coverage().len(), 1);
    assert_eq!(accepted.identity().partition(), partition);
    assert!(SweepSnapshot::new(identity, vec![scope.clone(), scope]).is_err());
}

#[kani::proof]
#[kani::unwind(8)]
fn reversed_interval_rejected_by_identity_constructor() {
    let account = match AccountId::parse("111111111111") {
        Ok(value) => value,
        Err(_) => { assert!(false); return; }
    };
    let service = match ServiceId::parse("s3") {
        Ok(value) => value,
        Err(_) => { assert!(false); return; }
    };
    let operation = match OperationId::parse("ListBuckets") {
        Ok(value) => value,
        Err(_) => { assert!(false); return; }
    };
    let sweep_id = match ResourceId::parse("sweep-1") {
        Ok(value) => value,
        Err(_) => { assert!(false); return; }
    };
    let start: i64 = kani::any();
    let finish: i64 = kani::any();
    let valid = start >= 0 && finish >= start;
    let result = match (EpochMillis::new(start), EpochMillis::new(finish)) {
        (Ok(started_at), Ok(finished_at)) => SweepIdentity::new(SweepIdentityInput {
            partition: Partition::Aws,
            accounts: vec![account],
            regions: vec![Region::Global],
            services: vec![service],
            operations: vec![operation],
            mode: SweepMode::Selected,
            started_at,
            finished_at,
            completion: SweepCompletion::Incomplete,
            sweep_id,
        }),
        (Err(_), _) | (_, Err(_)) => Err(super::SweepCodecError::Invalid),
    };
    kani::cover!(valid, "valid nonnegative interval in constructor domain");
    kani::cover!(!valid && start > finish, "reversed interval rejected");
    kani::cover!(!valid && start < 0, "negative epoch rejected");
    assert_eq!(result.is_ok(), valid);
}

use inventory_fleet_core::{
    BudgetSpec, CredentialSpec, FleetPlan, Partition, PlanSpec, Shard, TargetSpec,
};

fn target(account: &str) -> TargetSpec {
    TargetSpec {
        account: account.to_owned(),
        home_region: "us-east-1".to_owned(),
        partition: Partition::Aws,
        regions: None,
        credentials: CredentialSpec::Default,
    }
}

fn spec(targets: Vec<TargetSpec>) -> PlanSpec {
    PlanSpec {
        version: 1,
        targets,
        services: Vec::new(),
        budget: BudgetSpec::default(),
    }
}

#[test]
fn plan_order_is_canonical_and_target_ids_are_dense() -> Result<(), Box<dyn std::error::Error>> {
    let mut first = spec(vec![target("222222222222"), target("111111111111")]);
    first.services = vec![
        "ec2".to_owned(),
        "s3:ListBuckets".to_owned(),
        "ec2".to_owned(),
    ];
    let mut second = first.clone();
    second.targets.reverse();
    second.services.reverse();
    let left = FleetPlan::new(first, &HOST)?;
    let right = FleetPlan::new(second, &HOST)?;
    assert_eq!(left.fingerprint(), right.fingerprint());
    assert_eq!(
        left.targets()
            .first()
            .map(|t| (t.account(), t.id().ordinal())),
        Some(("111111111111", 0))
    );
    assert_eq!(left.targets().last().map(|t| t.id().ordinal()), Some(1));
    Ok(())
}

#[test]
fn account_contract_is_stable_across_runtime_budget_changes()
-> Result<(), Box<dyn std::error::Error>> {
    let first = spec(vec![target("111111111111")]);
    let mut second = first.clone();
    second.budget.active_accounts = 64;
    let left = FleetPlan::new(first, &HOST)?;
    let right = FleetPlan::new(second, &HOST)?;
    let id = left.targets().first().ok_or("missing target")?.id();
    assert_ne!(left.fingerprint(), right.fingerprint());
    assert_eq!(
        left.account_contract(id, &[1; 32])?,
        right.account_contract(id, &[1; 32])?
    );
    assert_ne!(
        left.account_contract(id, &[1; 32])?,
        right.account_contract(id, &[2; 32])?
    );
    Ok(())
}

#[test]
fn changes_to_region_or_credentials_change_account_contract()
-> Result<(), Box<dyn std::error::Error>> {
    let first = spec(vec![target("111111111111")]);
    let mut second = first.clone();
    let changed = second.targets.first_mut().ok_or("missing target")?;
    changed.regions = Some(vec!["us-east-1".to_owned()]);
    let left = FleetPlan::new(first, &HOST)?;
    let right = FleetPlan::new(second, &HOST)?;
    let id = left.targets().first().ok_or("missing target")?.id();
    assert_ne!(
        left.account_contract(id, &[1; 32])?,
        right.account_contract(id, &[1; 32])?
    );
    Ok(())
}

#[test]
fn empty_invalid_duplicate_and_unknown_inputs_fail_closed() {
    assert!(FleetPlan::new(spec(Vec::new()), &HOST).is_err());
    assert!(FleetPlan::new(spec(vec![target("123")]), &HOST).is_err());
    assert!(
        FleetPlan::new(
            spec(vec![target("111111111111"), target("111111111111")]),
            &HOST
        )
        .is_err()
    );
    assert!(
        FleetPlan::from_toml(
            br#"version = 1
targets = []
surprise = true"#,
            &HOST
        )
        .is_err()
    );
    assert!(FleetPlan::from_toml(br#"version = 2
targets = []"#, &HOST).is_err());
    assert!(FleetPlan::from_toml(br#"{"version":1,"targets":[]}"#, &HOST).is_err());
}

#[test]
fn partition_and_role_account_must_match_the_target() {
    let mut t = target("111111111111");
    t.home_region = "cn-north-1".to_owned();
    assert!(FleetPlan::new(spec(vec![t.clone()]), &HOST).is_err());
    t.partition = Partition::AwsCn;
    assert!(FleetPlan::new(spec(vec![t.clone()]), &HOST).is_ok());
    t.credentials = CredentialSpec::Role {
        arn: "arn:aws-cn:iam::222222222222:role/Inventory".to_owned(),
        source_profile: None,
        external_id_env: None,
        session_name: "inventory-fleet".to_owned(),
        duration_seconds: 3600,
    };
    assert!(FleetPlan::new(spec(vec![t]), &HOST).is_err());
}

#[test]
fn secret_values_cannot_be_embedded_in_role_plans() {
    assert!(FleetPlan::from_toml(
        br#"version = 1
targets = [{ account = "111111111111", home_region = "us-east-1", credentials = { kind = "role", arn = "arn:aws:iam::111111111111:role/Inventory", external_id = "secret" } }]"#,
        &HOST
    )
    .is_err());
}

#[test]
fn whole_account_shards_cover_each_target_exactly_once() -> Result<(), Box<dyn std::error::Error>> {
    let targets = (0_u64..10_000)
        .map(|number| target(&format!("{number:012}")))
        .collect();
    let plan = FleetPlan::new(spec(targets), &HOST)?;
    let mut seen = std::collections::BTreeSet::new();
    for index in 0..17 {
        let shard = Shard::new(index, 17)?;
        for t in plan.selected(shard) {
            assert!(seen.insert(t.id()));
        }
    }
    assert_eq!(seen.len(), 10_000);
    Ok(())
}

#[test]
fn invalid_shard_json_cannot_bypass_validation() {
    assert!(serde_json::from_str::<Shard>(r#"{"index":0,"count":0}"#).is_err());
    assert!(serde_json::from_str::<Shard>(r#"{"index":3,"count":3}"#).is_err());
    assert!(serde_json::from_str::<Shard>(r#"{"index":0,"count":1025}"#).is_err());
}

proptest::proptest! {
    #[test]
    fn arbitrary_bytes_never_escape_plan_validation(bytes in proptest::collection::vec(proptest::num::u8::ANY, 0..8192)) {
        let _result = FleetPlan::from_toml(&bytes, &HOST);
    }
}

/// Host with no readable memory files and unknown parallelism: deterministic fallbacks.
const HOST: inventory_fleet_core::Host = inventory_fleet_core::Host {
    memory: inventory_fleet_core::HostMemory {
        bytes: inventory_fleet_core::FALLBACK_PAGE_MEMORY,
        source: inventory_fleet_core::MemorySource::Fallback,
    },
    parallelism: inventory_fleet_core::Parallelism::Unavailable,
};

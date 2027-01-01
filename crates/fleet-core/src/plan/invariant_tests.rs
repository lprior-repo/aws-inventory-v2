use super::{FleetPlan, PlanSpec, TargetId, TargetSpec};
use crate::{
    BudgetSpec, CredentialSpec, Error, FALLBACK_PAGE_MEMORY, Host, HostMemory, MemorySource,
    Parallelism, Partition, Shard, bounds,
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const HOST: Host = Host {
    memory: HostMemory {
        bytes: FALLBACK_PAGE_MEMORY,
        source: MemorySource::Fallback,
    },
    parallelism: Parallelism::Unavailable,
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
        version: bounds::PLAN_VERSION,
        targets,
        services: Vec::new(),
        budget: BudgetSpec::default(),
    }
}

#[test]
fn wrong_version_and_empty_targets_are_refused() {
    for version in [0, bounds::PLAN_VERSION + 1] {
        let mut candidate = spec(vec![target("111111111111")]);
        candidate.version = version;
        let result = FleetPlan::new(candidate, &HOST);
        assert!(matches!(result, Err(Error::Version(value)) if value == version));
    }
    assert!(matches!(
        FleetPlan::new(spec(Vec::new()), &HOST),
        Err(Error::Setting("target count must be 1..=100000"))
    ));
}

#[test]
fn accounts_are_canonically_ordered_and_duplicates_refused() -> TestResult {
    let plan = FleetPlan::new(
        spec(vec![
            target("333333333333"),
            target("111111111111"),
            target("222222222222"),
        ]),
        &HOST,
    )?;
    let accounts: Vec<&str> = plan.targets().iter().map(|entry| entry.account()).collect();
    assert_eq!(accounts, ["111111111111", "222222222222", "333333333333"]);
    let numbers: Vec<u64> = plan
        .targets()
        .iter()
        .map(|entry| entry.account_number())
        .collect();
    assert_eq!(numbers, [111_111_111_111, 222_222_222_222, 333_333_333_333]);
    let duplicated = spec(vec![
        target("333333333333"),
        target("111111111111"),
        target("222222222222"),
        target("111111111111"),
    ]);
    let result = FleetPlan::new(duplicated, &HOST);
    assert!(matches!(result, Err(Error::DuplicateAccount(name)) if name == "111111111111"));
    Ok(())
}

#[test]
fn target_ids_are_dense_ordinals_and_lookup_roundtrips() -> TestResult {
    let plan = FleetPlan::new(
        spec(vec![
            target("999999999999"),
            target("000000000001"),
            target("555555555555"),
            target("000000000000"),
        ]),
        &HOST,
    )?;
    assert_eq!(plan.targets().len(), 4);
    for (index, entry) in plan.targets().iter().enumerate() {
        let ordinal = u32::try_from(index)?;
        assert_eq!(entry.id().ordinal(), ordinal);
        let found = plan.target(entry.id()).ok_or("lookup returned None")?;
        assert_eq!(found.account_number(), entry.account_number());
        assert_eq!(found.account(), entry.account());
    }
    assert!(plan.target(TargetId(4)).is_none());
    assert!(plan.target(TargetId(u32::MAX)).is_none());
    Ok(())
}

#[test]
fn spec_roundtrip_preserves_fingerprint_and_every_target_field() -> TestResult {
    let mut first = target("111111111111");
    first.regions = Some(vec![
        "us-east-1".to_owned(),
        "eu-west-1".to_owned(),
        "us-east-1".to_owned(),
    ]);
    let mut second = target("222222222222");
    second.partition = Partition::AwsCn;
    second.home_region = "cn-north-1".to_owned();
    second.regions = Some(vec!["cn-north-1".to_owned()]);
    let mut candidate = spec(vec![first, second]);
    candidate.services = vec![
        "s3:ListBuckets".to_owned(),
        "ec2".to_owned(),
        "ec2".to_owned(),
    ];
    candidate.budget.max_pages = 17;
    let original = FleetPlan::new(candidate, &HOST)?;
    let snapshot = original.spec();
    assert_eq!(snapshot.version, bounds::PLAN_VERSION);
    assert_eq!(snapshot.services, ["ec2", "s3:ListBuckets"]);
    assert_eq!(snapshot.budget.max_pages, 17);
    assert_eq!(snapshot.targets.len(), 2);
    let canonical = snapshot.targets.first().ok_or("missing canonical target")?;
    assert_eq!(
        canonical.regions,
        Some(vec!["eu-west-1".to_owned(), "us-east-1".to_owned()])
    );
    let round = FleetPlan::new(snapshot, &HOST)?;
    assert_equivalent_plans(&original, &round);
    Ok(())
}

fn assert_equivalent_plans(original: &FleetPlan, round: &FleetPlan) {
    assert_eq!(original.fingerprint(), round.fingerprint());
    assert_eq!(original.services(), round.services());
    assert_eq!(original.targets().len(), round.targets().len());
    for (left, right) in original.targets().iter().zip(round.targets().iter()) {
        assert_eq!(left.id(), right.id());
        assert_eq!(left.account(), right.account());
        assert_eq!(left.account_number(), right.account_number());
        assert_eq!(left.home_region(), right.home_region());
        assert_eq!(left.partition(), right.partition());
        assert_eq!(left.regions(), right.regions());
        assert_eq!(left.credentials(), right.credentials());
    }
}

#[test]
fn account_contract_is_deterministic_and_sensitive_to_inputs() -> TestResult {
    let mut with_ec2 = spec(vec![target("111111111111"), target("222222222222")]);
    with_ec2.services = vec!["ec2".to_owned()];
    let mut with_s3 = with_ec2.clone();
    with_s3.services = vec!["s3".to_owned()];
    let plan_ec2 = FleetPlan::new(with_ec2, &HOST)?;
    let plan_s3 = FleetPlan::new(with_s3, &HOST)?;
    let ids: Vec<TargetId> = plan_ec2.targets().iter().map(|entry| entry.id()).collect();
    let first_id = *ids.first().ok_or("missing first target")?;
    let second_id = *ids.get(1).ok_or("missing second target")?;
    let zero_catalog = [0_u8; 32];
    let other_catalog = [7_u8; 32];
    let baseline = plan_ec2.account_contract(first_id, &zero_catalog)?;
    let rebuilt = FleetPlan::new(plan_ec2.spec(), &HOST)?;
    let repeated = rebuilt.account_contract(first_id, &zero_catalog)?;
    let other_catalog_digest = plan_ec2.account_contract(first_id, &other_catalog)?;
    let other_target = plan_ec2.account_contract(second_id, &zero_catalog)?;
    let other_services = plan_s3.account_contract(first_id, &zero_catalog)?;
    assert_eq!(baseline, repeated);
    assert_ne!(baseline, other_catalog_digest);
    assert_ne!(baseline, other_target);
    assert_ne!(baseline, other_services);
    let unknown = plan_ec2.account_contract(TargetId(u32::MAX), &zero_catalog);
    assert!(matches!(unknown, Err(Error::UnknownTarget)));
    Ok(())
}

#[test]
fn shard_selection_partitions_targets_exactly_once() -> TestResult {
    let accounts = [
        "000000000000",
        "000000000001",
        "000000000002",
        "000000000003",
        "000000000004",
        "000000000005",
    ];
    let plan = FleetPlan::new(
        spec(accounts.iter().map(|account| target(account)).collect()),
        &HOST,
    )?;
    assert_eq!(plan.targets().len(), 6);
    for count in [1_u16, 2, 3, 6] {
        let mut total = 0_usize;
        for index in 0..count {
            let shard = Shard::new(index, count)?;
            let selected: Vec<&str> = plan.selected(shard).map(|entry| entry.account()).collect();
            let expected: Vec<&str> = plan
                .targets()
                .iter()
                .filter(|entry| entry.account_number() % u64::from(count) == u64::from(index))
                .map(|entry| entry.account())
                .collect();
            assert_eq!(selected, expected);
            assert_eq!(plan.selected_count(shard), expected.len());
            total += plan.selected_count(shard);
        }
        assert_eq!(total, plan.targets().len());
    }
    Ok(())
}

#[test]
fn validation_reports_input_position_before_sorting() {
    for (account, regions, expected) in [
        ("00000000000x", None, "account ID"),
        ("000000000001", Some(Vec::new()), "region count"),
        (
            "000000000001",
            Some(vec!["cn-north-1".to_owned()]),
            "requested region/partition",
        ),
    ] {
        let mut invalid = target(account);
        invalid.regions = regions;
        let candidate = spec(vec![target("999999999999"), invalid]);
        assert!(
            matches!(FleetPlan::new(candidate,&HOST), Err(Error::Target {index:1,field}) if field == expected)
        );
    }
}

#[test]
fn account_contract_ignores_ordinal_and_budget_but_plan_fingerprint_does_not() -> crate::Result<()>
{
    let original = FleetPlan::new(spec(vec![target("222222222222")]), &HOST)?;
    let mut changed = original.spec();
    changed.budget.max_pages = 7;
    let tuned = FleetPlan::new(changed.clone(), &HOST)?;
    changed.targets.push(target("111111111111"));
    let expanded = FleetPlan::new(changed, &HOST)?;
    let catalog = [3; 32];
    let contract = original.account_contract(TargetId(0), &catalog)?;
    assert_eq!(contract, tuned.account_contract(TargetId(0), &catalog)?);
    assert_eq!(contract, expanded.account_contract(TargetId(1), &catalog)?);
    assert_ne!(original.fingerprint(), tuned.fingerprint());
    assert_ne!(tuned.fingerprint(), expanded.fingerprint());
    Ok(())
}

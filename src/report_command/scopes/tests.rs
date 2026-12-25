#![allow(
    clippy::panic_in_result_fn,
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    reason = "test assertions and fixture arithmetic in fallible tests, as in the other command tests"
)]

use super::*;
use proptest::prelude::*;

type TestResult = Result<(), Box<dyn std::error::Error>>;

const A: &str = "111111111111";
const B: &str = "222222222222";
const EAST: &str = "us-east-1";

fn op(service: &str, operation: &str) -> Result<Operation, Box<dyn std::error::Error>> {
    Ok((ServiceId::parse(service)?, OperationId::parse(operation)?))
}

fn kind(name: &str) -> Result<Kind, Box<dyn std::error::Error>> {
    Ok(Kind::parse(name)?)
}

/// Instances have two root operations, volumes one, and attachments are
/// enumerated only under a parent.
fn plans() -> Result<Plans, Box<dyn std::error::Error>> {
    let mut plans = Plans::default();
    plans.roots.insert(
        kind("AWS::EC2::Instance")?,
        [
            op("ec2", "DescribeInstances")?,
            op("ec2", "DescribeInstanceImageMetadata")?,
        ]
        .into(),
    );
    plans.roots.insert(
        kind("AWS::EC2::Volume")?,
        [op("ec2", "DescribeVolumes")?].into(),
    );
    plans.fallback.insert(
        kind("AWS::Example::Attachment")?,
        op("example", "ListAttachments")?,
    );
    Ok(plans)
}

fn row(
    account: &str,
    service: &str,
    operation: &str,
    outcome: ScopeOutcome,
) -> Result<ScopeRow, Box<dyn std::error::Error>> {
    Ok(ScopeRow {
        account: AccountId::parse(account)?,
        region: Region::parse(EAST)?,
        service: ServiceId::parse(service)?,
        operation: OperationId::parse(operation)?,
        outcome,
    })
}

fn resource(
    account: &str,
    kind_name: &str,
    id: &str,
) -> Result<ResourceKey, Box<dyn std::error::Error>> {
    Ok(ResourceKey {
        account: AccountId::parse(account)?,
        region: Region::parse(EAST)?,
        kind: kind(kind_name)?,
        id: inventory_core::inventory::ResourceId::parse(id)?,
    })
}

fn outcomes(scopes: &[SectionScope]) -> Vec<(String, String, ScopeOutcome)> {
    scopes
        .iter()
        .map(|scope| {
            (
                scope.key.account().as_str().to_owned(),
                scope.key.operation().as_str().to_owned(),
                scope.outcome,
            )
        })
        .collect()
}

#[test]
fn a_secondary_kind_emitted_by_an_alarm_listing_is_scoped_under_that_listing() -> TestResult {
    let catalog = RuntimeCatalog::from_bytes(include_bytes!("../../../catalog/aws-api.catalog"))?;
    let plans = super::plans(&catalog)?;
    let composite = kind("AWS::CloudWatch::CompositeAlarm")?;
    let describe = op("cloudwatch", "DescribeAlarms")?;
    assert!(
        plans
            .roots
            .get(&composite)
            .is_some_and(|operations| operations.contains(&describe))
    );
    let resources = [resource(A, "AWS::CloudWatch::CompositeAlarm", "alarm-1")?];
    let scopes = section_scopes(&[], &resources, &plans)?;
    assert_eq!(
        outcomes(&scopes),
        [(
            A.to_owned(),
            "DescribeAlarms".to_owned(),
            ScopeOutcome::Unobserved
        )]
    );
    Ok(())
}

#[test]
fn every_planned_root_operation_is_a_scope_and_a_gap_is_unobserved() -> TestResult {
    let plans = plans()?;
    let rows = [row(A, "ec2", "DescribeInstances", ScopeOutcome::Complete)?];
    let resources = [resource(A, "AWS::EC2::Instance", "i-1")?];
    let scopes = section_scopes(&rows, &resources, &plans)?;
    assert_eq!(
        outcomes(&scopes),
        [
            (
                A.to_owned(),
                "DescribeInstanceImageMetadata".to_owned(),
                ScopeOutcome::Unobserved
            ),
            (
                A.to_owned(),
                "DescribeInstances".to_owned(),
                ScopeOutcome::Complete
            ),
        ]
    );
    assert!(scopes.iter().all(|scope| scope.key.parent().is_none()));
    Ok(())
}

#[test]
fn stored_keys_fold_and_only_all_complete_is_complete() -> TestResult {
    let plans = plans()?;
    let rows = [
        row(A, "ec2", "DescribeVolumes", ScopeOutcome::Complete)?,
        row(A, "ec2", "DescribeVolumes", ScopeOutcome::Failed)?,
        row(B, "ec2", "DescribeVolumes", ScopeOutcome::Inaccessible)?,
        row(B, "ec2", "DescribeVolumes", ScopeOutcome::Inaccessible)?,
    ];
    let scopes = section_scopes(&rows, &[], &plans)?;
    assert_eq!(
        outcomes(&scopes),
        [
            (
                A.to_owned(),
                "DescribeVolumes".to_owned(),
                ScopeOutcome::Partial
            ),
            (
                B.to_owned(),
                "DescribeVolumes".to_owned(),
                ScopeOutcome::Inaccessible
            ),
        ]
    );
    Ok(())
}

#[test]
fn a_kind_seen_only_through_its_rows_still_gets_every_root_operation() -> TestResult {
    let plans = plans()?;
    let rows = [row(
        A,
        "ec2",
        "DescribeInstanceImageMetadata",
        ScopeOutcome::Complete,
    )?];
    let scopes = section_scopes(&rows, &[], &plans)?;
    assert_eq!(scopes.len(), 2);
    assert_eq!(
        scopes
            .iter()
            .filter(|scope| scope.outcome == ScopeOutcome::Unobserved)
            .count(),
        1
    );
    Ok(())
}

#[test]
fn orphans_are_unobserved_and_rows_of_other_operations_are_ignored() -> TestResult {
    let plans = plans()?;
    let rows = [
        row(A, "example", "ListAttachments", ScopeOutcome::Complete)?,
        row(A, "sts", "GetCallerIdentity", ScopeOutcome::Complete)?,
    ];
    let resources = [
        resource(A, "AWS::Example::Attachment", "att-1")?,
        resource(B, "AWS::EC2::Volume", "vol-1")?,
    ];
    let scopes = section_scopes(&rows, &resources, &plans)?;
    assert_eq!(
        outcomes(&scopes),
        [
            (
                A.to_owned(),
                "ListAttachments".to_owned(),
                ScopeOutcome::Unobserved
            ),
            (
                B.to_owned(),
                "DescribeVolumes".to_owned(),
                ScopeOutcome::Unobserved
            ),
        ]
    );
    let unplanned = [resource(A, "AWS::Example::Unplanned", "u-1")?];
    let refused = section_scopes(&[], &unplanned, &plans).map_err(|refusal| refusal.reason);
    assert_eq!(refused, Err(Reason::Catalog));
    Ok(())
}

#[test]
fn snapshot_rows_keep_root_operations_of_the_selection() -> TestResult {
    let plans = plans()?;
    let entries = vec![
        row(A, "ec2", "DescribeVolumes", ScopeOutcome::Complete)?,
        row(B, "ec2", "DescribeVolumes", ScopeOutcome::Complete)?,
        row(A, "example", "ListAttachments", ScopeOutcome::Complete)?,
    ];
    let account = AccountId::parse(A)?;
    let kept = snapshot_rows(entries.clone(), &plans, Some(&account));
    assert_eq!(kept, entries[..1]);
    assert_eq!(snapshot_rows(entries, &plans, None).len(), 2);
    Ok(())
}

#[test]
fn explanations_fit_the_view_bound() {
    for outcome in [
        ScopeOutcome::Partial,
        ScopeOutcome::Inaccessible,
        ScopeOutcome::Unsupported,
        ScopeOutcome::Failed,
        ScopeOutcome::Unobserved,
    ] {
        let text = explanation(outcome);
        assert!(!text.is_empty() && text.len() <= 1_024);
    }
}

#[test]
fn production_catalog_plans_every_root_kind_once() -> TestResult {
    let catalog = RuntimeCatalog::from_bytes(aws_inventory::catalog::embedded())?;
    let plans = plans_of(&catalog)?;
    assert!(!plans.roots.is_empty());
    assert!(
        plans
            .roots
            .keys()
            .all(|kind| !plans.fallback.contains_key(kind))
    );
    // A kind with no root plan falls back to its smallest enumeration operation.
    let mut smallest: BTreeMap<Kind, Operation> = BTreeMap::new();
    for plan in catalog.plans() {
        if !matches!(plan.purpose(), PlanPurpose::Enumeration) {
            continue;
        }
        // Every emitted kind, including classification variants, needs a plan.
        let emitted = plan.resource_emissions().iter().flat_map(|emission| {
            std::iter::once(emission.kind()).chain(
                emission
                    .classification()
                    .into_iter()
                    .flat_map(|rule| rule.variants.iter().map(|(_, kind)| kind)),
            )
        });
        for kind in emitted.filter(|kind| !plans.roots.contains_key(kind)) {
            let candidate = op(plan.service_name(), plan.operation_name())?;
            let slot = smallest
                .entry(kind.clone())
                .or_insert_with(|| candidate.clone());
            if candidate < *slot {
                *slot = candidate;
            }
        }
    }
    assert_eq!(plans.fallback, smallest);
    assert!(
        catalog.plans().iter().any(|plan| {
            matches!(plan.purpose(), PlanPurpose::Enumeration)
                && smallest
                    .get(plan.kind())
                    .is_some_and(|operation| operation.1.as_str() != plan.operation_name())
        }),
        "some fallback kind has more than one enumeration operation"
    );
    let instance = kind("AWS::EC2::Instance")?;
    let describe = op("ec2", "DescribeInstances")?;
    assert!(
        plans
            .roots
            .get(&instance)
            .is_some_and(|ops| ops.contains(&describe))
    );
    Ok(())
}

fn plans_of(catalog: &RuntimeCatalog<'_>) -> Result<Plans, Refusal> {
    super::plans(catalog)
}

fn outcome() -> impl Strategy<Value = ScopeOutcome> {
    prop_oneof![
        Just(ScopeOutcome::Complete),
        Just(ScopeOutcome::Partial),
        Just(ScopeOutcome::Inaccessible),
        Just(ScopeOutcome::Unsupported),
        Just(ScopeOutcome::Failed),
        Just(ScopeOutcome::Unobserved),
    ]
}

const OPERATIONS: [(&str, &str); 4] = [
    ("ec2", "DescribeInstances"),
    ("ec2", "DescribeInstanceImageMetadata"),
    ("ec2", "DescribeVolumes"),
    ("sts", "GetCallerIdentity"),
];
const KINDS: [&str; 3] = [
    "AWS::EC2::Instance",
    "AWS::EC2::Volume",
    "AWS::Example::Attachment",
];

proptest! {
    /// `CoverageHonest`: a scope is complete only when stored keys of its
    /// operation exist and all are complete; row order never matters.
    #[test]
    fn section_scopes_are_honest_and_order_free(
        stored in proptest::collection::vec((0..2_usize, 0..4_usize, outcome()), 0..12),
        held in proptest::collection::vec((0..2_usize, 0..3_usize), 0..6),
    ) {
        let plans = plans().map_err(|error| TestCaseError::fail(error.to_string()))?;
        let accounts = [A, B];
        let build = || -> Result<(Vec<ScopeRow>, Vec<ResourceKey>), Box<dyn std::error::Error>> {
            let rows = stored
                .iter()
                .map(|(account, operation, outcome)| {
                    let (service, name) = OPERATIONS[*operation];
                    row(accounts[*account], service, name, *outcome)
                })
                .collect::<Result<Vec<_>, _>>()?;
            let resources = held
                .iter()
                .enumerate()
                .map(|(index, (account, kind))| resource(accounts[*account], KINDS[*kind], &format!("r-{index}")))
                .collect::<Result<Vec<_>, _>>()?;
            Ok((rows, resources))
        };
        let (rows, resources) = build().map_err(|error| TestCaseError::fail(error.to_string()))?;
        let scopes = section_scopes(&rows, &resources, &plans).map_err(|refusal| TestCaseError::fail(refusal.to_string()))?;
        for scope in &scopes {
            let keys = rows
                .iter()
                .filter(|row| row.account == *scope.key.account() && row.service == *scope.key.service() && row.operation == *scope.key.operation())
                .collect::<Vec<_>>();
            if scope.outcome == ScopeOutcome::Complete {
                prop_assert!(!keys.is_empty());
                prop_assert!(keys.iter().all(|row| row.outcome == ScopeOutcome::Complete));
            }
            if keys.is_empty() {
                prop_assert_eq!(scope.outcome, ScopeOutcome::Unobserved);
            }
        }
        // Every held resource of a root kind is under every root operation of its kind.
        for key in &resources {
            if let Some(operations) = plans.roots.get(&key.kind) {
                for (service, operation) in operations {
                    prop_assert!(scopes.iter().any(|scope| scope.key.account() == &key.account && scope.key.service() == service && scope.key.operation() == operation));
                }
            }
        }
        let mut reversed = rows.clone();
        reversed.reverse();
        let again = section_scopes(&reversed, resources.iter().rev(), &plans).map_err(|refusal| TestCaseError::fail(refusal.to_string()))?;
        prop_assert_eq!(again, scopes);
    }
}

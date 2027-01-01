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

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

use inventory_assessment::release::z01::{
    Capture, CollectionMode, KindDelta, Presence, ReleaseError, Reproduction, Resource,
    ScopeTransition, delta,
};
use inventory_core::inventory::{
    AccountId, Kind, OperationId, Region, ResourceId, ResourceKey, ScopeKey, ScopeOutcome,
    ServiceId,
};
use proptest::prelude::*;

type TestResult = Result<(), Box<dyn Error>>;

const ACCOUNT_A: &str = "000000000001";
const ACCOUNT_B: &str = "000000000002";
const REGION: &str = "us-east-1";
const EC2_KIND: &str = "AWS::EC2::Instance";
const S3_KIND: &str = "AWS::S3::Bucket";
const IAM_KIND: &str = "AWS::IAM::Role";
const ELB_LISTENER_KIND: &str = "AWS::ElasticLoadBalancingV2::Listener";
const EVENTS_RULE_KIND: &str = "AWS::Events::Rule";

fn canonical_service(kind: &str) -> Option<&'static str> {
    match kind {
        EC2_KIND => Some("ec2"),
        S3_KIND => Some("s3"),
        IAM_KIND => Some("iam"),
        ELB_LISTENER_KIND => Some("elastic-load-balancing-v2"),
        EVENTS_RULE_KIND => Some("cloudwatch-events"),
        _ => None,
    }
}

fn key(account: &str, kind: &str, id: &str) -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse(account)?,
        region: Region::parse(REGION)?,
        kind: Kind::parse(kind)?,
        id: ResourceId::parse(id)?,
    })
}

fn scope(
    account: &str,
    service: &str,
    outcome: ScopeOutcome,
) -> Result<(ScopeKey, ScopeOutcome), Box<dyn Error>> {
    let key = ScopeKey::new(
        AccountId::parse(account)?,
        Region::parse(REGION)?,
        ServiceId::parse(service)?,
        OperationId::parse("Describe")?,
        None,
    )?;
    Ok((key, outcome))
}

fn reproduction(seed: u64, mode: CollectionMode) -> Reproduction {
    Reproduction { seed, mode }
}

fn full(seed: u64) -> Reproduction {
    reproduction(seed, CollectionMode::Full)
}

fn capture(
    reproduction: Reproduction,
    scopes: Vec<(ScopeKey, ScopeOutcome)>,
    kinds: Vec<(&str, Presence)>,
    resources: Vec<(ResourceKey, Resource)>,
) -> Result<Capture, Box<dyn Error>> {
    let inner_kinds: BTreeMap<Kind, Presence> = kinds
        .into_iter()
        .map(
            |(kind, presence)| -> Result<(Kind, Presence), Box<dyn Error>> {
                Ok((Kind::parse(kind)?, presence))
            },
        )
        .collect::<Result<_, Box<dyn Error>>>()?;
    let mut services = BTreeMap::new();
    for kind in inner_kinds.keys() {
        if let Some(service) = canonical_service(kind.as_str()) {
            services.insert(kind.clone(), ServiceId::parse(service)?);
        }
    }
    Ok(Capture {
        reproduction,
        scopes: scopes.into_iter().collect(),
        kinds: inner_kinds,
        services,
        resources: resources.into_iter().collect(),
    })
}

fn resource(state: &str, actionable: bool) -> Resource {
    Resource {
        fields: BTreeMap::from([("state".to_owned(), state.to_owned())]),
        tags: BTreeMap::new(),
        relations: BTreeSet::new(),
        actionable,
    }
}

fn complete_ec2(account: &str) -> Result<(ScopeKey, ScopeOutcome), Box<dyn Error>> {
    scope(account, "ec2", ScopeOutcome::Complete)
}

#[test]
fn comparable_captures_produce_per_kind_delta() -> TestResult {
    let base = capture(
        full(7),
        vec![complete_ec2(ACCOUNT_A)?],
        vec![(EC2_KIND, Presence::Present(2))],
        vec![
            (key(ACCOUNT_A, EC2_KIND, "i-1")?, resource("running", true)),
            (key(ACCOUNT_A, EC2_KIND, "i-2")?, resource("running", true)),
        ],
    )?;
    let head = capture(
        full(7),
        vec![complete_ec2(ACCOUNT_A)?],
        vec![(EC2_KIND, Presence::Present(3))],
        vec![
            (key(ACCOUNT_A, EC2_KIND, "i-1")?, resource("stopped", false)),
            (key(ACCOUNT_A, EC2_KIND, "i-2")?, resource("running", true)),
            (key(ACCOUNT_A, EC2_KIND, "i-3")?, resource("running", true)),
        ],
    )?;

    let delta = delta(&base, &head)?;

    assert_eq!(
        delta.kinds.get(&Kind::parse(EC2_KIND)?),
        Some(&KindDelta::Changed(1))
    );
    assert_eq!(
        delta.added,
        BTreeSet::from([key(ACCOUNT_A, EC2_KIND, "i-3")?])
    );
    assert!(delta.removed.is_empty());
    assert!(delta.unproven.is_empty());
    assert_eq!(delta.fields_changed, 1);
    assert_eq!(delta.actionability_changed, 1);
    assert_eq!(delta.reproduction, full(7));
    Ok(())
}

#[test]
fn same_resource_id_in_two_accounts_is_two_identities() -> TestResult {
    let base = capture(
        full(1),
        vec![complete_ec2(ACCOUNT_A)?, complete_ec2(ACCOUNT_B)?],
        vec![(EC2_KIND, Presence::Present(1))],
        vec![(key(ACCOUNT_A, EC2_KIND, "i-1")?, resource("running", true))],
    )?;
    let head = capture(
        full(1),
        vec![complete_ec2(ACCOUNT_A)?, complete_ec2(ACCOUNT_B)?],
        vec![(EC2_KIND, Presence::Present(1))],
        vec![(key(ACCOUNT_B, EC2_KIND, "i-1")?, resource("running", true))],
    )?;

    let delta = delta(&base, &head)?;

    assert_eq!(
        delta.kinds.get(&Kind::parse(EC2_KIND)?),
        Some(&KindDelta::Unchanged)
    );
    assert_eq!(
        delta.removed,
        BTreeSet::from([key(ACCOUNT_A, EC2_KIND, "i-1")?])
    );
    assert_eq!(
        delta.added,
        BTreeSet::from([key(ACCOUNT_B, EC2_KIND, "i-1")?])
    );
    assert!(delta.unproven.is_empty());
    Ok(())
}

#[test]
fn identical_count_replacement_is_not_reported_as_unchanged_identity() -> TestResult {
    let base = capture(
        full(2),
        vec![complete_ec2(ACCOUNT_A)?],
        vec![(EC2_KIND, Presence::Present(1))],
        vec![(
            key(ACCOUNT_A, EC2_KIND, "i-old")?,
            resource("running", true),
        )],
    )?;
    let head = capture(
        full(2),
        vec![complete_ec2(ACCOUNT_A)?],
        vec![(EC2_KIND, Presence::Present(1))],
        vec![(
            key(ACCOUNT_A, EC2_KIND, "i-new")?,
            resource("running", true),
        )],
    )?;

    let delta = delta(&base, &head)?;

    assert_eq!(
        delta.kinds.get(&Kind::parse(EC2_KIND)?),
        Some(&KindDelta::Unchanged)
    );
    assert_eq!(
        delta.removed,
        BTreeSet::from([key(ACCOUNT_A, EC2_KIND, "i-old")?])
    );
    assert_eq!(
        delta.added,
        BTreeSet::from([key(ACCOUNT_A, EC2_KIND, "i-new")?])
    );
    Ok(())
}

#[test]
fn partial_head_scope_makes_common_identity_and_kind_unproven_not_equal() -> TestResult {
    let id = key(ACCOUNT_A, EC2_KIND, "i-1")?;
    let base = capture(
        full(3),
        vec![complete_ec2(ACCOUNT_A)?],
        vec![(EC2_KIND, Presence::Present(1))],
        vec![(id.clone(), resource("running", true))],
    )?;
    let head = capture(
        full(3),
        vec![scope(ACCOUNT_A, "ec2", ScopeOutcome::Partial)?],
        vec![(EC2_KIND, Presence::Present(1))],
        vec![(id.clone(), resource("stopped", true))],
    )?;

    let delta = delta(&base, &head)?;

    assert_eq!(delta.unproven, BTreeSet::from([id]));
    assert_eq!(
        delta.kinds.get(&Kind::parse(EC2_KIND)?),
        Some(&KindDelta::Unproven)
    );
    assert_eq!(delta.fields_changed, 0);
    assert!(delta.added.is_empty() && delta.removed.is_empty());
    let transition = delta
        .scope_changes
        .get(&scope(ACCOUNT_A, "ec2", ScopeOutcome::Complete)?.0)
        .copied();
    assert_eq!(
        transition,
        Some(ScopeTransition {
            base: Some(ScopeOutcome::Complete),
            head: Some(ScopeOutcome::Partial),
        })
    );
    Ok(())
}

#[test]
fn missing_head_scope_makes_removal_unproven_not_deleted() -> TestResult {
    let id = key(ACCOUNT_A, EC2_KIND, "i-1")?;
    let base = capture(
        full(3),
        vec![complete_ec2(ACCOUNT_A)?],
        vec![(EC2_KIND, Presence::Present(1))],
        vec![(id.clone(), resource("running", true))],
    )?;
    let head = capture(
        full(3),
        vec![],
        vec![(EC2_KIND, Presence::Present(0))],
        vec![],
    )?;

    let delta = delta(&base, &head)?;

    assert_eq!(delta.unproven, BTreeSet::from([id]));
    assert!(delta.removed.is_empty());
    assert_eq!(
        delta.kinds.get(&Kind::parse(EC2_KIND)?),
        Some(&KindDelta::Unproven)
    );
    let transition = delta
        .scope_changes
        .get(&scope(ACCOUNT_A, "ec2", ScopeOutcome::Complete)?.0)
        .copied();
    assert_eq!(
        transition,
        Some(ScopeTransition {
            base: Some(ScopeOutcome::Complete),
            head: None,
        })
    );
    Ok(())
}

#[test]
fn partial_account_scope_leaves_its_identities_and_kind_unproven() -> TestResult {
    let partial = key(ACCOUNT_A, EC2_KIND, "i-1")?;
    let comparable = key(ACCOUNT_B, EC2_KIND, "i-2")?;
    let added = key(ACCOUNT_B, EC2_KIND, "i-3")?;
    let base = capture(
        full(10),
        vec![complete_ec2(ACCOUNT_A)?, complete_ec2(ACCOUNT_B)?],
        vec![(EC2_KIND, Presence::Present(2))],
        vec![
            (partial.clone(), resource("running", true)),
            (comparable.clone(), resource("running", true)),
        ],
    )?;
    let head = capture(
        full(10),
        vec![
            scope(ACCOUNT_A, "ec2", ScopeOutcome::Partial)?,
            complete_ec2(ACCOUNT_B)?,
        ],
        vec![(EC2_KIND, Presence::Present(3))],
        vec![
            (partial.clone(), resource("stopped", false)),
            (comparable, resource("running", true)),
            (added.clone(), resource("running", true)),
        ],
    )?;

    let delta = delta(&base, &head)?;

    assert_eq!(
        delta.kinds.get(&Kind::parse(EC2_KIND)?),
        Some(&KindDelta::Unproven)
    );
    assert_eq!(delta.unproven, BTreeSet::from([partial]));
    assert_eq!(delta.added, BTreeSet::from([added]));
    assert!(delta.removed.is_empty());
    assert_eq!(delta.fields_changed, 0);
    assert_eq!(delta.actionability_changed, 0);
    Ok(())
}

#[test]
fn kind_declared_on_one_side_only_is_unobserved_and_its_identities_unproven() -> TestResult {
    let bucket = key(ACCOUNT_A, S3_KIND, "bucket")?;
    let declared = capture(
        full(11),
        vec![scope(ACCOUNT_A, "s3", ScopeOutcome::Complete)?],
        vec![
            (EC2_KIND, Presence::Absent),
            (S3_KIND, Presence::Present(1)),
        ],
        vec![(bucket.clone(), resource("present", true))],
    )?;
    let undeclared = capture(full(11), vec![], vec![(EC2_KIND, Presence::Absent)], vec![])?;

    for (base, head) in [(&declared, &undeclared), (&undeclared, &declared)] {
        let delta = delta(base, head)?;

        assert_eq!(
            delta.kinds.get(&Kind::parse(S3_KIND)?),
            Some(&KindDelta::Unobserved)
        );
        assert_eq!(delta.unproven, BTreeSet::from([bucket.clone()]));
        assert!(delta.added.is_empty() && delta.removed.is_empty());
    }
    Ok(())
}

#[test]
fn aliased_kinds_are_compared_through_their_declared_service() -> TestResult {
    for (kind, service) in [
        (ELB_LISTENER_KIND, "elastic-load-balancing-v2"),
        (EVENTS_RULE_KIND, "cloudwatch-events"),
    ] {
        let scopes =
            || Ok::<_, Box<dyn Error>>(vec![scope(ACCOUNT_A, service, ScopeOutcome::Complete)?]);
        let base = capture(
            full(12),
            scopes()?,
            vec![(kind, Presence::Present(1))],
            vec![(key(ACCOUNT_A, kind, "old")?, resource("enabled", true))],
        )?;
        let head = capture(
            full(12),
            scopes()?,
            vec![(kind, Presence::Present(1))],
            vec![(key(ACCOUNT_A, kind, "new")?, resource("enabled", true))],
        )?;

        let delta = delta(&base, &head)?;

        assert_eq!(
            delta.kinds.get(&Kind::parse(kind)?),
            Some(&KindDelta::Unchanged)
        );
        assert_eq!(
            delta.removed,
            BTreeSet::from([key(ACCOUNT_A, kind, "old")?])
        );
        assert_eq!(delta.added, BTreeSet::from([key(ACCOUNT_A, kind, "new")?]));
        assert!(delta.unproven.is_empty());
    }
    Ok(())
}

#[test]
fn disagreeing_service_mapping_leaves_kind_and_identity_unproven() -> TestResult {
    let id = key(ACCOUNT_A, EC2_KIND, "i-1")?;
    let base = capture(
        full(13),
        vec![complete_ec2(ACCOUNT_A)?],
        vec![(EC2_KIND, Presence::Present(1))],
        vec![(id.clone(), resource("running", true))],
    )?;
    let mut head = capture(
        full(13),
        vec![complete_ec2(ACCOUNT_A)?],
        vec![(EC2_KIND, Presence::Present(1))],
        vec![(id.clone(), resource("running", true))],
    )?;
    head.services
        .insert(Kind::parse(EC2_KIND)?, ServiceId::parse("s3")?);

    let delta = delta(&base, &head)?;

    assert_eq!(
        delta.kinds.get(&Kind::parse(EC2_KIND)?),
        Some(&KindDelta::Unproven)
    );
    assert_eq!(delta.unproven, BTreeSet::from([id]));
    assert_eq!(delta.fields_changed, 0);
    Ok(())
}

#[test]
fn unmapped_kind_has_no_comparable_identity() -> TestResult {
    let id = key(ACCOUNT_A, EC2_KIND, "i-1")?;
    let mut base = capture(
        full(13),
        vec![complete_ec2(ACCOUNT_A)?],
        vec![(EC2_KIND, Presence::Present(1))],
        vec![(id.clone(), resource("running", true))],
    )?;
    let mut head = capture(
        full(13),
        vec![complete_ec2(ACCOUNT_A)?],
        vec![(EC2_KIND, Presence::Present(1))],
        vec![(id.clone(), resource("running", true))],
    )?;
    base.services.clear();
    head.services.clear();

    let delta = delta(&base, &head)?;

    assert_eq!(
        delta.kinds.get(&Kind::parse(EC2_KIND)?),
        Some(&KindDelta::Unproven)
    );
    assert_eq!(delta.unproven, BTreeSet::from([id]));
    Ok(())
}

#[test]
fn unsupported_is_not_absence_or_a_zero_change() -> TestResult {
    let base = capture(full(4), vec![], vec![(S3_KIND, Presence::Absent)], vec![])?;
    let head = capture(
        full(4),
        vec![],
        vec![(S3_KIND, Presence::Unsupported)],
        vec![],
    )?;

    let delta = delta(&base, &head)?;

    assert_eq!(
        delta.kinds.get(&Kind::parse(S3_KIND)?),
        Some(&KindDelta::Unsupported)
    );
    Ok(())
}

#[test]
fn unsupported_outranks_unproven() -> TestResult {
    let bucket = key(ACCOUNT_A, S3_KIND, "bucket")?;
    let base = capture(
        full(4),
        vec![scope(ACCOUNT_A, "s3", ScopeOutcome::Complete)?],
        vec![(S3_KIND, Presence::Present(1))],
        vec![(bucket.clone(), resource("present", true))],
    )?;
    let head = capture(
        full(4),
        vec![scope(ACCOUNT_A, "s3", ScopeOutcome::Complete)?],
        vec![(S3_KIND, Presence::Unsupported)],
        vec![],
    )?;

    let delta = delta(&base, &head)?;

    assert_eq!(
        delta.kinds.get(&Kind::parse(S3_KIND)?),
        Some(&KindDelta::Unsupported)
    );
    assert_eq!(delta.unproven, BTreeSet::from([bucket]));
    Ok(())
}

#[test]
fn unsupported_kind_with_a_resource_is_a_count_mismatch() -> TestResult {
    let base = capture(full(4), vec![], vec![(S3_KIND, Presence::Absent)], vec![])?;
    let head = capture(
        full(4),
        vec![],
        vec![(S3_KIND, Presence::Unsupported)],
        vec![(key(ACCOUNT_A, S3_KIND, "bucket")?, Resource::default())],
    )?;

    assert_eq!(
        delta(&base, &head),
        Err(ReleaseError::CountMismatch(Kind::parse(S3_KIND)?))
    );
    Ok(())
}

#[test]
fn limit_reached_is_not_an_exact_count_and_leaves_identities_unproven() -> TestResult {
    let id = key(ACCOUNT_A, EC2_KIND, "i-2")?;
    let base = capture(
        full(5),
        vec![complete_ec2(ACCOUNT_A)?],
        vec![(EC2_KIND, Presence::Present(1))],
        vec![(key(ACCOUNT_A, EC2_KIND, "i-1")?, resource("running", true))],
    )?;
    let head = capture(
        full(5),
        vec![complete_ec2(ACCOUNT_A)?],
        vec![(EC2_KIND, Presence::Truncated(2))],
        vec![
            (key(ACCOUNT_A, EC2_KIND, "i-1")?, resource("running", true)),
            (id.clone(), resource("running", true)),
        ],
    )?;

    let delta = delta(&base, &head)?;

    assert_eq!(
        delta.kinds.get(&Kind::parse(EC2_KIND)?),
        Some(&KindDelta::LimitReached)
    );
    assert_eq!(
        delta.unproven,
        BTreeSet::from([key(ACCOUNT_A, EC2_KIND, "i-1")?, id])
    );
    assert!(delta.added.is_empty() && delta.removed.is_empty());
    Ok(())
}

#[test]
fn truncated_count_must_match_its_exact_resource_total() -> TestResult {
    let base = capture(full(5), vec![], vec![(EC2_KIND, Presence::Absent)], vec![])?;
    let head = capture(
        full(5),
        vec![],
        vec![(EC2_KIND, Presence::Truncated(2))],
        vec![(key(ACCOUNT_A, EC2_KIND, "i-1")?, Resource::default())],
    )?;

    assert_eq!(
        delta(&base, &head),
        Err(ReleaseError::CountMismatch(Kind::parse(EC2_KIND)?))
    );
    Ok(())
}

#[test]
fn unequal_collection_modes_are_flagged_before_any_delta() -> TestResult {
    let base = capture(
        reproduction(6, CollectionMode::Full),
        vec![],
        vec![(EC2_KIND, Presence::Absent)],
        vec![],
    )?;
    let head = capture(
        reproduction(6, CollectionMode::Sampled),
        vec![],
        vec![(EC2_KIND, Presence::Absent)],
        vec![],
    )?;

    assert_eq!(delta(&base, &head), Err(ReleaseError::UnequalModes));
    Ok(())
}

#[test]
fn unequal_seeds_are_flagged_as_unreproducible() -> TestResult {
    let base = capture(full(6), vec![], vec![(EC2_KIND, Presence::Absent)], vec![])?;
    let head = capture(full(7), vec![], vec![(EC2_KIND, Presence::Absent)], vec![])?;

    assert_eq!(delta(&base, &head), Err(ReleaseError::UnequalSeeds));
    Ok(())
}

#[test]
fn resource_under_undeclared_kind_is_rejected() -> TestResult {
    let base = capture(full(8), vec![], vec![], vec![])?;
    let head = capture(
        full(8),
        vec![],
        vec![],
        vec![(key(ACCOUNT_A, EC2_KIND, "i-1")?, Resource::default())],
    )?;

    assert_eq!(
        delta(&base, &head),
        Err(ReleaseError::UndeclaredKind(Kind::parse(EC2_KIND)?))
    );
    Ok(())
}

#[test]
fn counts_mismatching_declared_presence_are_rejected() -> TestResult {
    let base = capture(
        full(8),
        vec![],
        vec![(EC2_KIND, Presence::Present(2))],
        vec![(key(ACCOUNT_A, EC2_KIND, "i-1")?, Resource::default())],
    )?;
    let head = capture(full(8), vec![], vec![(EC2_KIND, Presence::Absent)], vec![])?;

    assert_eq!(
        delta(&base, &head),
        Err(ReleaseError::CountMismatch(Kind::parse(EC2_KIND)?))
    );
    Ok(())
}

#[test]
fn field_tag_relation_and_actionability_changes_are_counted_per_identity() -> TestResult {
    let id = key(ACCOUNT_A, EC2_KIND, "i-1")?;
    let target = key(ACCOUNT_A, S3_KIND, "bucket")?;
    let mut base_resource = resource("running", true);
    base_resource
        .tags
        .insert("env".to_owned(), "prod".to_owned());
    let mut head_resource = resource("stopped", false);
    head_resource
        .tags
        .insert("env".to_owned(), "dev".to_owned());
    head_resource.relations.insert(target.clone());

    let base = capture(
        full(9),
        vec![complete_ec2(ACCOUNT_A)?],
        vec![
            (EC2_KIND, Presence::Present(1)),
            (S3_KIND, Presence::Absent),
        ],
        vec![(id.clone(), base_resource)],
    )?;
    let head = capture(
        full(9),
        vec![complete_ec2(ACCOUNT_A)?],
        vec![
            (EC2_KIND, Presence::Present(1)),
            (S3_KIND, Presence::Absent),
        ],
        vec![(id, head_resource)],
    )?;

    let delta = delta(&base, &head)?;

    assert_eq!(delta.fields_changed, 1);
    assert_eq!(delta.tags_changed, 1);
    assert_eq!(delta.relations_changed, 1);
    assert_eq!(delta.actionability_changed, 1);
    Ok(())
}

fn universe() -> Result<Vec<ResourceKey>, Box<dyn Error>> {
    let mut keys = Vec::new();
    for account in [ACCOUNT_A, ACCOUNT_B] {
        for kind in [EC2_KIND, S3_KIND] {
            for id in ["a", "b", "c"] {
                keys.push(key(account, kind, id)?);
            }
        }
    }
    Ok(keys)
}

fn complete_capture(
    seed: u64,
    keys: &[ResourceKey],
    selected: &[bool],
) -> Result<Capture, Box<dyn Error>> {
    let mut scopes = Vec::new();
    for account in [ACCOUNT_A, ACCOUNT_B] {
        scopes.push(scope(account, "ec2", ScopeOutcome::Complete)?);
        scopes.push(scope(account, "s3", ScopeOutcome::Complete)?);
    }
    let mut ec2 = 0_u32;
    let mut s3 = 0_u32;
    let mut resources = Vec::new();
    for (key, chosen) in keys.iter().zip(selected) {
        if !chosen {
            continue;
        }
        if key.kind.as_str() == EC2_KIND {
            ec2 += 1;
        } else {
            s3 += 1;
        }
        resources.push((key.clone(), Resource::default()));
    }
    capture(
        full(seed),
        scopes,
        vec![
            (EC2_KIND, Presence::Present(ec2)),
            (S3_KIND, Presence::Present(s3)),
        ],
        resources,
    )
}

proptest! {
    #[test]
    fn identity_sets_match_an_independent_set_difference(
        base_mask in proptest::collection::vec(any::<bool>(), 12),
        head_mask in proptest::collection::vec(any::<bool>(), 12),
    ) {
        let keys = universe().map_err(|error| TestCaseError::fail(error.to_string()))?;
        let base = complete_capture(1, &keys, &base_mask).map_err(|error| TestCaseError::fail(error.to_string()))?;
        let head = complete_capture(1, &keys, &head_mask).map_err(|error| TestCaseError::fail(error.to_string()))?;

        let delta = delta(&base, &head).map_err(|error| TestCaseError::fail(error.to_string()))?;

        let base_set: BTreeSet<ResourceKey> = base.resources.keys().cloned().collect();
        let head_set: BTreeSet<ResourceKey> = head.resources.keys().cloned().collect();
        prop_assert_eq!(&delta.added, &head_set.difference(&base_set).cloned().collect::<BTreeSet<_>>());
        prop_assert_eq!(&delta.removed, &base_set.difference(&head_set).cloned().collect::<BTreeSet<_>>());
        prop_assert!(delta.unproven.is_empty());

        for kind in [EC2_KIND, S3_KIND] {
            let parsed_kind = Kind::parse(kind).map_err(|error| TestCaseError::fail(error.to_string()))?;
            let count = |capture: &Capture| -> Result<i64, TestCaseError> {
                i64::try_from(capture.resources.keys().filter(|key| key.kind == parsed_kind).count())
                    .map_err(|error| TestCaseError::fail(error.to_string()))
            };
            let change = count(&head)? - count(&base)?;
            let expected = if change == 0 { KindDelta::Unchanged } else { KindDelta::Changed(change) };
            prop_assert_eq!(delta.kinds.get(&parsed_kind).copied(), Some(expected));
        }
    }
}

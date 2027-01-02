use super::*;
use crate::inventory::{SweepId, WorkLease, work::LeasePayload};
use inventory_core::{
    catalog::runtime::{
        ReferenceOwnerRule, RelationPathMode, RelationScope, RelationSource, RelationTargetMode,
        RelationshipPlan,
    },
    inventory::{
        AccountId, Edge, EdgeSource, Kind, Observation, OperationId, Region, Relation, ResourceId,
        ResourceKey, ScopeKey, ServiceId, UnresolvedReference,
    },
    record::{Exclusions, FieldId, Key, Record, Value},
};
use std::collections::BTreeMap;

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

#[test]
fn given_two_ec2_instance_mappings_when_volume_targets_are_observed_then_each_edge_is_authorized()
-> TestResult {
    let fixture = NestedFixture::new()?;
    let source = nested_source(
        &fixture,
        vec![mapping(Some("vol-a"), None)?, mapping(Some("vol-b"), None)?],
    )?;
    for id in ["vol-a", "vol-b"] {
        let target = nested_target(id, fixture.account.clone(), fixture.region.clone())?;
        let reference = fixture
            .authorize(&source, &target)?
            .ok_or("exact nested volume reference was not authorized")?;
        assert_eq!(reference.target.value().as_str(), id);
        assert!(reference_matches_observation(
            &reference,
            &target,
            fixture.lease.bindings()
        )?);
    }
    Ok(())
}

#[test]
fn given_two_instance_mappings_when_volume_is_absent_or_siblings_are_joined_then_no_edge_is_authorized()
-> TestResult {
    let fixture = NestedFixture::new()?;
    let source = nested_source(
        &fixture,
        vec![mapping(Some("vol-a"), None)?, mapping(Some("vol-b"), None)?],
    )?;
    let absent = nested_target("vol-c", fixture.account.clone(), fixture.region.clone())?;
    assert!(fixture.authorize(&source, &absent)?.is_none());

    let sibling_decoy = nested_source(
        &fixture,
        vec![
            mapping(Some("vol-other"), None)?,
            mapping(None, Some("vol-a"))?,
        ],
    )?;
    let joined = nested_target("vol-a", fixture.account.clone(), fixture.region.clone())?;
    assert!(fixture.authorize(&sibling_decoy, &joined)?.is_none());
    Ok(())
}

#[test]
fn given_malformed_mapping_when_rejected_then_valid_nested_authority_recovers() -> TestResult {
    let fixture = NestedFixture::new()?;
    let malformed = nested_source(&fixture, vec![Value::Text("not a mapping".into())])?;
    let target = nested_target("vol-a", fixture.account.clone(), fixture.region.clone())?;
    assert!(fixture.authorize(&malformed, &target).is_err());
    let malformed_ebs = nested_source(
        &fixture,
        vec![Value::Map(BTreeMap::from([(
            Key::Field(field(8567)?),
            Value::Text("not an Ebs structure".into()),
        )]))],
    )?;
    assert!(fixture.authorize(&malformed_ebs, &target).is_err());

    let valid = nested_source(&fixture, vec![mapping(Some("vol-a"), None)?])?;
    assert!(fixture.authorize(&valid, &target)?.is_some());
    Ok(())
}

#[test]
fn given_nested_volume_match_when_target_account_region_kind_or_source_path_differs_then_no_edge_is_authorized()
-> TestResult {
    let fixture = NestedFixture::new()?;
    let source = nested_source(&fixture, vec![mapping(Some("vol-a"), None)?])?;
    let wrong_path_fixture =
        NestedFixture::with_path(vec![field(3013)?, field(8567)?, field(30012)?])?;
    let wrong_path_source =
        nested_source(&wrong_path_fixture, vec![mapping(Some("vol-a"), None)?])?;
    let wrong_path_target = nested_target(
        "vol-a",
        wrong_path_fixture.account.clone(),
        wrong_path_fixture.region.clone(),
    )?;
    assert!(
        wrong_path_fixture
            .authorize(&wrong_path_source, &wrong_path_target)?
            .is_none()
    );

    for target in [
        nested_target(
            "vol-a",
            AccountId::parse("210987654321")?,
            fixture.region.clone(),
        )?,
        nested_target(
            "vol-a",
            fixture.account.clone(),
            Region::parse("us-west-2")?,
        )?,
        nested_target_kind(
            "vol-a",
            fixture.account.clone(),
            fixture.region.clone(),
            "AWS::EC2::Snapshot",
        )?,
    ] {
        assert!(fixture.authorize(&source, &target)?.is_none());
    }
    Ok(())
}

struct NestedFixture {
    rule: RelationshipPlan,
    lease: WorkLease,
    account: AccountId,
    region: Region,
    source_key: ResourceKey,
}

impl NestedFixture {
    fn new() -> TestResult<Self> {
        Self::with_path(vec![field(3013)?, field(8567)?, field(30011)?])
    }

    fn with_path(source_path: Vec<FieldId>) -> TestResult<Self> {
        let account = AccountId::parse("123456789012")?;
        let region = Region::parse("us-east-1")?;
        let source_kind = Kind::parse("AWS::EC2::Instance")?;
        let target_kind = Kind::parse("AWS::EC2::Volume")?;
        let source_key = ResourceKey {
            account: account.clone(),
            region: region.clone(),
            kind: source_kind.clone(),
            id: ResourceId::parse("i-source")?,
        };
        let rule = RelationshipPlan {
            source_kind,
            source: RelationSource::SelectedOutput,
            edge_source: EdgeSource::ReviewedRule,
            source_path: source_path.into_boxed_slice(),
            target_kind: target_kind.clone(),
            target_kinds: vec![target_kind].into_boxed_slice(),
            target_path: vec![field(30011)?].into_boxed_slice(),
            relation: Relation::parse("attached-to")?,
            scope: RelationScope::AccountRegion,
            owner: ReferenceOwnerRule::ExecutionAccount,
            source_path_mode: RelationPathMode::Fields,
            target_mode: RelationTargetMode::SelectedFields,
            guard: None,
            components: Box::new([]),
    json_doc: None,
        json_doc: None,
        };
        let scope = ScopeKey::new(
            account.clone(),
            region.clone(),
            ServiceId::parse("ec2")?,
            OperationId::parse("DescribeInstances")?,
            None,
        )?;
        let lease = WorkLease {
            sweep: SweepId::new("typed-nested-authority".into())?,
            payload: LeasePayload::shared(scope, Vec::new(), Vec::new()),
            generation: 1,
            token: None,
            lease_until_ms: 100,
            pending_work: None,
            coordinator: None,
        };
        Ok(Self {
            rule,
            lease,
            account,
            region,
            source_key,
        })
    }

    fn authorize(
        &self,
        source: &Observation,
        target: &Observation,
    ) -> Result<Option<UnresolvedReference>, StoreError> {
        let edge = Edge {
            from: self.source_key.clone(),
            to: target.key().clone(),
            relation: self.rule.relation.clone(),
            source: EdgeSource::ReviewedRule,
        };
        rule_reference(&self.rule, &self.lease, source, target, &edge)
    }
}

fn field(value: u32) -> TestResult<FieldId> {
    Ok(FieldId::new(value)?)
}

fn mapping(ebs_volume: Option<&str>, direct_volume: Option<&str>) -> TestResult<Value> {
    let mut fields = BTreeMap::new();
    if let Some(volume) = ebs_volume {
        fields.insert(
            Key::Field(field(8567)?),
            Value::Map(BTreeMap::from([(
                Key::Field(field(30011)?),
                Value::Text(volume.to_owned()),
            )])),
        );
    }
    if let Some(volume) = direct_volume {
        fields.insert(Key::Field(field(30011)?), Value::Text(volume.to_owned()));
    }
    Ok(Value::Map(fields))
}

fn nested_source(fixture: &NestedFixture, mappings: Vec<Value>) -> TestResult<Observation> {
    let record = Record::encode(&Value::Map(BTreeMap::from([(
        Key::Field(field(3013)?),
        Value::List(mappings),
    )])))?;
    Ok(Observation::new(
        fixture.source_key.clone(),
        record,
        &Exclusions::none(),
        None,
    )?)
}

fn nested_target(id: &str, account: AccountId, region: Region) -> TestResult<Observation> {
    nested_target_kind(id, account, region, "AWS::EC2::Volume")
}

fn nested_target_kind(
    id: &str,
    account: AccountId,
    region: Region,
    kind: &str,
) -> TestResult<Observation> {
    let key = ResourceKey {
        account,
        region,
        kind: Kind::parse(kind)?,
        id: ResourceId::parse(id)?,
    };
    let record = Record::encode(&Value::Map(BTreeMap::from([(
        Key::Field(field(30011)?),
        Value::Text(id.to_owned()),
    )])))?;
    Ok(Observation::new(key, record, &Exclusions::none(), None)?)
}

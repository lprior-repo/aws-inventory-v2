use super::*;
use inventory_core::inventory::{AccountId, Relation, ResourceId, UnresolvedReference};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

fn source(region: Region) -> TestResult<ResourceKey> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region,
        kind: Kind::parse("AWS::Oam::Link")?,
        id: ResourceId::parse("arn:aws:oam:us-east-1:123456789012:link/source")?,
    })
}

#[test]
fn given_execution_account_rule_when_arn_claims_foreign_owner_region_partition_or_wildcard_then_it_is_not_authority()
-> TestResult {
    let source = source(Region::parse("us-east-1")?)?;
    assert!(execution_arn_matches(
        &source,
        &source.region,
        "arn:aws:oam:us-east-1:123456789012:sink/target"
    ));
    for forged in [
        "arn:aws:oam:us-east-1:210987654321:sink/target",
        "arn:aws:oam:us-west-2:123456789012:sink/target",
        "arn:aws-cn:oam:us-east-1:123456789012:sink/target",
        "arn:aws:oam:us-east-1:123456789012:sink/*",
        "arn:aws:oam:us-east-1:123456789012:sink/targe?",
        "arn:aws:oam:us-east-1:123456789012:",
    ] {
        assert!(
            !execution_arn_matches(&source, &source.region, forged),
            "{forged}"
        );
    }
    Ok(())
}

#[test]
fn given_regional_source_when_arn_names_no_region_then_it_is_owned_but_other_regions_and_global_claims_stay_forged()
-> TestResult {
    let regional = source(Region::parse("us-east-1")?)?;
    assert!(execution_arn_matches(
        &regional,
        &regional.region,
        "arn:aws:oam::123456789012:sink/target"
    ));
    assert!(!execution_arn_matches(
        &regional,
        &regional.region,
        "arn:aws:oam:us-west-2:123456789012:sink/target"
    ));
    let global = source(Region::Global)?;
    assert!(!execution_arn_matches(
        &global,
        &global.region,
        "arn:aws:oam:us-east-1:123456789012:sink/target"
    ));
    Ok(())
}

#[test]
fn given_global_source_without_execution_home_when_home_region_is_claimed_then_no_region_is_invented()
-> TestResult {
    let source = source(Region::Global)?;
    let target_kind = Kind::parse("AWS::Oam::Sink")?;
    let rule = RelationshipPlan {
        source_kind: source.kind.clone(),
        source: RelationSource::Request,
        edge_source: inventory_core::inventory::EdgeSource::ReviewedRule,
        source_path: vec![FieldId::new(1)?].into_boxed_slice(),
        target_kind: target_kind.clone(),
        target_kinds: vec![target_kind].into_boxed_slice(),
        target_path: vec![FieldId::new(1)?].into_boxed_slice(),
        relation: Relation::parse("TARGETS_SINK")?,
        scope: RelationScope::HomeRegion,
        owner: ReferenceOwnerRule::ExecutionAccount,
        source_path_mode: inventory_core::catalog::runtime::RelationPathMode::Fields,
        target_mode: inventory_core::catalog::runtime::RelationTargetMode::SelectedFields,
        guard: None,
        components: Box::new([]),
        json_doc: None,
    };
    assert!(!owner_matches(OwnerMatch {
        rule: &rule,
        from: &source,
        account: &source.account,
        region: &Region::parse("us-east-1")?,
        value: "target",
    }));
    assert!(!owner_matches(OwnerMatch {
        rule: &rule,
        from: &source,
        account: &source.account,
        region: &Region::parse("us-west-2")?,
        value: "target",
    }));
    Ok(())
}

#[test]
fn given_global_source_when_arn_region_rule_names_regional_arn_then_only_same_account_regional_arns_are_authority()
-> TestResult {
    let source = source(Region::Global)?;
    let target_kind = Kind::parse("AWS::KMS::Key")?;
    let rule = RelationshipPlan {
        source_kind: source.kind.clone(),
        source: RelationSource::Request,
        edge_source: inventory_core::inventory::EdgeSource::ReviewedRule,
        source_path: vec![FieldId::new(1)?].into_boxed_slice(),
        target_kind: target_kind.clone(),
        target_kinds: vec![target_kind].into_boxed_slice(),
        target_path: vec![FieldId::new(1)?].into_boxed_slice(),
        relation: Relation::parse("USES_KEY")?,
        scope: RelationScope::ArnRegion,
        owner: ReferenceOwnerRule::ExecutionAccount,
        source_path_mode: inventory_core::catalog::runtime::RelationPathMode::Fields,
        target_mode: inventory_core::catalog::runtime::RelationTargetMode::SelectedFields,
        guard: None,
        components: Box::new([]),
        json_doc: None,
    };
    let key = "arn:aws:kms:us-east-1:123456789012:key/11111111-2222-3333-4444-555555555555";
    let us_east = Region::parse("us-east-1")?;
    assert!(owner_matches(OwnerMatch {
        rule: &rule,
        from: &source,
        account: &source.account,
        region: &us_east,
        value: key,
    }));
    assert!(!owner_matches(OwnerMatch {
        rule: &rule,
        from: &source,
        account: &source.account,
        region: &Region::Global,
        value: key,
    }));
    assert!(!owner_matches(OwnerMatch {
        rule: &rule,
        from: &source,
        account: &AccountId::parse("210987654321")?,
        region: &us_east,
        value: key,
    }));
    assert!(!owner_matches(OwnerMatch {
        rule: &rule,
        from: &source,
        account: &source.account,
        region: &Region::parse("us-west-2")?,
        value: key,
    }));
    assert!(!owner_matches(OwnerMatch {
        rule: &rule,
        from: &source,
        account: &source.account,
        region: &us_east,
        value: "11111111-2222-3333-4444-555555555555",
    }));
    Ok(())
}

pub(super) fn declared_rule() -> TestResult<RelationshipPlan> {
    use inventory_core::catalog::runtime::{RelationPathMode, RelationTargetMode};
    let target = Kind::parse("AWS::Oam::Sink")?;
    Ok(RelationshipPlan {
        source_kind: Kind::parse("AWS::Oam::Link")?,
        source: RelationSource::SelectedOutput,
        edge_source: inventory_core::inventory::EdgeSource::ReviewedRule,
        source_path: vec![FieldId::new(1)?].into_boxed_slice(),
        source_path_mode: RelationPathMode::Fields,
        target_kind: target.clone(),
        target_kinds: vec![target].into_boxed_slice(),
        target_path: vec![FieldId::new(2)?].into_boxed_slice(),
        relation: Relation::parse("REFERENCES")?,
        target_mode: RelationTargetMode::SelectedFields,
        guard: None,
        components: Box::new([]),
        json_doc: None,
        scope: RelationScope::AccountRegion,
        owner: ReferenceOwnerRule::ExecutionAccount,
    })
}

#[test]
fn given_identical_relation_shapes_when_provenance_differs_then_authority_does_not_match()
-> TestResult {
    use inventory_core::inventory::{EdgeSource, ReferenceTarget, ReferenceTargetInput};
    let mut rule = declared_rule()?;
    let source = source(Region::parse("us-east-1")?)?;
    let mut reference = UnresolvedReference {
        from: source.clone(),
        relation: rule.relation.clone(),
        source: EdgeSource::ReviewedRule,
        target: ReferenceTarget::typed(ReferenceTargetInput {
            account: source.account,
            region: source.region,
            kind: rule.target_kind.clone(),
            path: rule.target_path.to_vec(),
            value: ResourceId::parse("sink")?,
            mode: rule.target_mode,
        })?,
    };
    assert!(matches_reference(&rule, &reference));
    rule.edge_source = EdgeSource::Model;
    assert!(!matches_reference(&rule, &reference));
    reference.source = EdgeSource::Model;
    assert!(matches_reference(&rule, &reference));
    rule.edge_source = EdgeSource::ReviewedRule;
    assert!(!matches_reference(&rule, &reference));
    Ok(())
}

fn catalog_plan<'a>(
    catalog: &'a crate::inventory::CompleteCatalog<'a>,
    operation: &str,
) -> TestResult<&'a inventory_core::catalog::runtime::CallablePlan<'a>> {
    catalog
        .plans()
        .iter()
        .find(|plan| plan.service_name() == "ec2" && plan.operation_name() == operation)
        .ok_or_else(|| format!("ec2 {operation} plan absent").into())
}

fn fixed_request(plan: &inventory_core::catalog::runtime::CallablePlan<'_>) -> TestResult<Vec<u8>> {
    use inventory_core::catalog::runtime::{BindingSource, BindingValue};
    use inventory_core::record::Key;
    let mut fields = std::collections::BTreeMap::new();
    for binding in plan.bindings() {
        let BindingSource::Fixed(BindingValue::Boolean(value)) = &binding.source else {
            return Err("expected a fixed boolean catalog binding".into());
        };
        let field = *binding.path.first().ok_or("binding path is empty")?;
        fields.insert(
            Key::Field(field),
            inventory_core::record::Value::Bool(*value),
        );
    }
    Ok(
        inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields))?
            .into_bytes(),
    )
}

#[test]
fn describe_instances_empty_request_is_rejected_until_fixed_bindings_are_present() -> TestResult {
    let bytes = std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/aws-api.catalog"),
    )?;
    let catalog = crate::inventory::CompleteCatalog::from_bytes(&bytes)?;
    let instances = catalog_plan(&catalog, "DescribeInstances")?;
    let volumes = catalog_plan(&catalog, "DescribeVolumes")?;
    let vpcs = catalog_plan(&catalog, "DescribeVpcs")?;
    let empty = [0xa0];
    bindings::validate(&bindings::compile(instances, None)?, &empty)
        .expect_err("empty DescribeInstances request must be refused");
    bindings::validate(&bindings::compile(volumes, None)?, &[])
        .expect_err("empty DescribeVolumes request must be refused");
    bindings::validate(&bindings::compile(vpcs, None)?, &empty)?;
    bindings::validate(
        &bindings::compile(instances, None)?,
        &fixed_request(instances)?,
    )?;
    bindings::validate(&bindings::compile(volumes, None)?, &fixed_request(volumes)?)?;
    Ok(())
}

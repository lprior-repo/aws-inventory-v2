use super::RuntimeCatalogCompileError;
use crate::{
    kind_map::KindMap,
    overlay::{
        CallableOperation, CheckError, CheckedOverlays, Emission, Identity, ItemSelector,
        KindClassification, MapKeyExclusion, MemberPath, OperationOverlay, ResourceProjection,
        SkipEvidence,
    },
};
use inventory_core::catalog::runtime::{
    CallablePlan, Emission as RuntimeEmission, IdentityFieldPlan, IdentityLeafPlan, IdentityPlan,
    PlanScope, RelationSource, ResourceEmissionPlan, RuntimeCatalog,
};
use std::collections::BTreeSet;

pub(crate) fn validate(checked: &CheckedOverlays, kinds: &KindMap) -> Result<(), CheckError> {
    checked.services().iter().try_for_each(|service| {
        service.callable().iter().try_for_each(|parent| {
            parent.plan().skip.iter().try_for_each(|target| {
                let name = target.as_str();
                if !enumeration(parent, kinds) {
                    return Err(invalid(
                        parent,
                        name,
                        "only enumeration plans can carry skips",
                    ));
                }
                let child = service.callable().iter().find(|op| op.operation() == name);
                let Some(present_child) = child else {
                    return Err(invalid(parent, name, "skip child is not callable"));
                };
                if !enumeration(present_child, kinds) {
                    return Err(invalid(
                        parent,
                        name,
                        "skip child is not an enumeration plan",
                    ));
                }
                if !parent
                    .plan()
                    .skip_evidence
                    .get(target)
                    .is_some_and(|receipt| {
                        receipt.service == parent.service()
                            && receipt.list.as_str() == parent.operation()
                            && receipt.describe.as_str() == name
                    })
                {
                    return Err(invalid(
                        parent,
                        name,
                        "skip receipt is for a different operation pair",
                    ));
                }
                validate_emissions(parent, present_child, kinds)
            })
        })
    })
}

fn enumeration(operation: &CallableOperation, kinds: &KindMap) -> bool {
    let plan = operation.plan();
    !plan.endpoint_discovery
        && plan.tag_endpoint.is_none()
        && kinds
            .bootstrap_for(operation.service(), operation.operation())
            .is_none()
}

fn invalid(parent: &CallableOperation, value: &str, rule: &'static str) -> CheckError {
    CheckError::Invalid {
        service: parent.service().to_owned(),
        operation: parent.operation().to_owned(),
        key: "skip".to_owned(),
        value: value.to_owned(),
        rule,
    }
}

struct Resource<'a> {
    kind: &'a str,
    items: Option<&'a ItemSelector>,
    identity: Option<&'a Identity>,
    classification: Option<&'a KindClassification>,
    tags: Option<&'a MemberPath>,
    projection: Option<&'a ResourceProjection>,
    exclusions: &'a [MemberPath],
    map_exclusions: &'a [MapKeyExclusion],
    queryable: &'a [MemberPath],
}

fn resources<'a>(
    callable: &'a CallableOperation,
    kinds: &'a KindMap,
) -> impl Iterator<Item = Resource<'a>> {
    let plan = callable.plan();
    let primary = kinds
        .operations()
        .iter()
        .find(|row| row.service == callable.service() && row.operation == callable.operation());
    primary
        .into_iter()
        .map(move |row| Resource {
            kind: &row.kind,
            items: plan.items.as_ref(),
            identity: plan.identity.as_ref(),
            classification: plan.classification.as_ref(),
            tags: plan.tags.as_ref(),
            projection: plan.projection.as_ref(),
            exclusions: &plan.exclude_from_hash,
            map_exclusions: &plan.exclude_map_keys,
            queryable: &plan.queryable,
        })
        .chain(plan.additional_resources.iter().filter_map(move |extra| {
            let kind = kinds.additional_emission_kind(
                callable.service(),
                callable.operation(),
                &extra.key,
            )?;
            Some(Resource {
                kind,
                items: Some(&extra.items),
                identity: Some(&extra.identity),
                classification: extra.classification.as_ref(),
                tags: extra.tags.as_ref(),
                projection: extra.projection.as_ref(),
                exclusions: &extra.exclude_from_hash,
                map_exclusions: &extra.exclude_map_keys,
                queryable: &extra.queryable,
            })
        }))
}

fn validate_emissions(
    parent: &CallableOperation,
    child: &CallableOperation,
    kinds: &KindMap,
) -> Result<(), CheckError> {
    let child_name = child.operation();
    let mut emissions = resources(child, kinds).peekable();
    if emissions.peek().is_none() {
        return Err(invalid(
            parent,
            child_name,
            "skip child has no resource emission",
        ));
    }
    emissions.try_for_each(|emission| {
        let reject = |rule| invalid(parent, &format!("{child_name} -> {}", emission.kind), rule);
        let producer = resources(parent, kinds)
            .find(|candidate| candidate.kind == emission.kind)
            .ok_or_else(|| reject("skip parent does not emit child kind"))?;
        if let Some(reason) = missing_emission(parent.plan(), child.plan(), &producer, &emission) {
            return Err(reject(reason));
        }
        Ok(())
    })?;
    if !metadata_for_all_branches(parent.plan()) {
        return Err(invalid(
            parent,
            child_name,
            "skip parent has a branch without metadata emission",
        ));
    }
    if [parent.plan(), child.plan()]
        .into_iter()
        .any(filters_emissions)
    {
        return Err(invalid(
            parent,
            child_name,
            "skip cannot prove row-policy emission equivalence",
        ));
    }
    if parent.plan().exclude_response_members != child.plan().exclude_response_members {
        return Err(invalid(
            parent,
            child_name,
            "skip response member exclusions differ",
        ));
    }
    Ok(())
}

fn missing_emission(
    parent: &OperationOverlay,
    child: &OperationOverlay,
    producer: &Resource<'_>,
    emission: &Resource<'_>,
) -> Option<&'static str> {
    if producer.items != parent.items.as_ref() || emission.items != child.items.as_ref() {
        return Some("skip resource selector is outside the compared rows");
    }
    if producer.classification != emission.classification {
        return Some("skip parent does not preserve child classification");
    }
    if producer.identity != emission.identity {
        return Some("skip parent does not preserve child identity");
    }
    if emission.tags.is_some() && producer.tags != emission.tags {
        return Some("skip parent does not preserve child tag source");
    }
    if producer.projection != emission.projection {
        return Some("skip parent does not preserve child projection");
    }
    if producer.exclusions != emission.exclusions
        || producer.map_exclusions != emission.map_exclusions
    {
        return Some("skip parent does not preserve child hash exclusions");
    }
    if !emission
        .queryable
        .iter()
        .all(|path| producer.queryable.contains(path))
    {
        return Some("skip parent does not preserve child queryable fields");
    }
    None
}

fn metadata_for_all_branches(plan: &OperationOverlay) -> bool {
    if plan.branches.is_empty() {
        return plan.emission == Emission::EmitMetadata;
    }
    plan.branches.iter().all(|branch| match branch.emission {
        Some(emission) => emission == Emission::EmitMetadata,
        None => plan.emission == Emission::EmitMetadata,
    })
}

fn filters_emissions(plan: &OperationOverlay) -> bool {
    let filters = |policy: &crate::overlay::RowPolicy| {
        policy.owned.is_some() || !policy.assertions.is_empty()
    };
    filters(&plan.row_policy)
        || plan
            .branches
            .iter()
            .any(|branch| branch.row_policy.as_ref().is_some_and(filters))
}

pub(super) fn validate_receipts(
    catalog: &RuntimeCatalog<'_>,
    checked: &CheckedOverlays,
) -> Result<(), RuntimeCatalogCompileError> {
    checked
        .services()
        .iter()
        .flat_map(|service| service.callable())
        .try_for_each(|parent| {
            parent
                .plan()
                .skip_evidence
                .values()
                .try_for_each(|receipt| {
                    let reject = |path| RuntimeCatalogCompileError::CapabilityContext {
                        service: parent.service().to_owned(),
                        operation: parent.operation().to_owned(),
                        path,
                    };
                    let child = receipt.describe.as_str();
                    let digest = SkipEvidence::fingerprint(
                        catalog,
                        &receipt.service,
                        receipt.list.as_str(),
                        child,
                    )
                    .map_err(|error| reject(format!("skip {child} receipt: {error}")))?;
                    if digest != receipt.inputs_sha256 {
                        return Err(reject(format!(
                            "skip {child} receipt input SHA-256 does not match"
                        )));
                    }
                    validate_compiled_emissions(catalog, receipt).map_err(reject)
                })
        })
}

fn validate_compiled_emissions(
    catalog: &RuntimeCatalog<'_>,
    receipt: &SkipEvidence,
) -> Result<(), String> {
    let lookup = |name| {
        catalog
            .lookup(&receipt.service, name)
            .ok_or_else(|| format!("skip callable {name} is missing"))
    };
    let parent = lookup(receipt.list.as_str())?;
    let child = lookup(receipt.describe.as_str())?;
    let context = child.context_projection();
    if !context.selected.is_empty() || !context.response.is_empty() || !context.request.is_empty() {
        return Err(format!(
            "skip {} produces downstream context",
            child.operation_name()
        ));
    }
    if parent.routing() != child.routing() || stages_differ(parent, child) {
        return Err(format!(
            "skip {} branch resource scope or emission differs",
            child.operation_name()
        ));
    }
    child.resource_emissions().iter().try_for_each(|emission| {
        let producer = parent
            .resource_emissions()
            .iter()
            .find(|candidate| candidate.kind() == emission.kind())
            .ok_or_else(|| format!("skip child emission {} is missing", emission.kind()))?;
        validate_compiled_emission(catalog, parent, child, producer, emission)
    })
}

const METADATA_EMISSION_RANK: u8 = 0;

fn stages_differ(parent: &CallablePlan<'_>, child: &CallablePlan<'_>) -> bool {
    let parent_stages = stages(parent).collect::<BTreeSet<_>>();
    let child_stages = stages(child).collect::<BTreeSet<_>>();
    parent_stages != child_stages
        || stages(parent).any(|(_, _, _, emission)| emission != METADATA_EMISSION_RANK)
        || stages(child).any(|(_, _, _, emission)| emission != METADATA_EMISSION_RANK)
}

fn stages<'a>(
    plan: &'a CallablePlan<'_>,
) -> impl Iterator<Item = (u8, Option<&'a str>, &'a str, u8)> {
    plan.branches()
        .iter()
        .map(Some)
        .chain(plan.branches().is_empty().then_some(None))
        .map(move |branch| match branch {
            Some(present_branch) => (
                scope_rank(present_branch.scope),
                present_branch.request_region.as_deref(),
                present_branch.discriminator.as_str(),
                emission_rank(plan.effective_emission(Some(present_branch))),
            ),
            None => (
                scope_rank(plan.scope()),
                None,
                "",
                emission_rank(plan.emission()),
            ),
        })
}

fn scope_rank(scope: PlanScope) -> u8 {
    match scope {
        PlanScope::Region => 0,
        PlanScope::Account => 1,
        PlanScope::HomeRegion => 2,
    }
}

fn emission_rank(emission: RuntimeEmission) -> u8 {
    match emission {
        RuntimeEmission::EmitMetadata => METADATA_EMISSION_RANK,
        RuntimeEmission::DiscoveryOnly => 1,
        RuntimeEmission::WorkOnly => 2,
    }
}

fn validate_compiled_emission(
    catalog: &RuntimeCatalog<'_>,
    parent: &CallablePlan<'_>,
    child: &CallablePlan<'_>,
    producer: &ResourceEmissionPlan,
    emission: &ResourceEmissionPlan,
) -> Result<(), String> {
    if emission.tags().is_some() && producer.tags() != emission.tags() {
        return Err(format!("skip {} child tag source differs", emission.kind()));
    }
    if producer.projection() != emission.projection() {
        return Err(format!("skip {} child projection differs", emission.kind()));
    }
    if producer.identity() != emission.identity() || !row_identity(emission.identity()) {
        return Err(format!(
            "skip {} child identity is not preserved from compared rows",
            emission.kind()
        ));
    }
    catalog.relationships().iter().try_for_each(|relation| {
        let rule = || {
            format!(
                "skip {} child relationship {} is not preserved",
                relation.source_kind.as_str(),
                relation.relation.as_str()
            )
        };
        if !emission.emits_kind(&relation.source_kind)
            || !child.supports_relationship(relation).map_err(|_| rule())?
        {
            return Ok(());
        }
        let selected = relation.source == RelationSource::SelectedOutput
            && relation
                .guard
                .as_ref()
                .is_none_or(|guard| guard.source == RelationSource::SelectedOutput)
            && relation
                .components
                .iter()
                .all(|component| component.source == RelationSource::SelectedOutput);
        if !selected || !parent.supports_relationship(relation).map_err(|_| rule())? {
            return Err(rule());
        }
        Ok(())
    })
}

fn row_identity(identity: &IdentityPlan) -> bool {
    use inventory_core::catalog::runtime::{IdentityChoicePlan, IdentityPredicatePlan};
    match identity {
        IdentityPlan::Arn(_) | IdentityPlan::Template(_) | IdentityPlan::Key(_) => true,
        IdentityPlan::CorrelatedKey(fields) => row_fields(fields),
        IdentityPlan::MapArn { request_url, .. } => request_url.is_none(),
        IdentityPlan::Choice(IdentityChoicePlan::PreferArn { fallback, .. }) => row_leaf(fallback),
        IdentityPlan::Choice(IdentityChoicePlan::Discriminated(branches)) => {
            branches.iter().all(|branch| {
                !matches!(
                    branch.predicate,
                    IdentityPredicatePlan::RequestTextEquals { .. }
                ) && row_leaf(&branch.identity)
            })
        }
    }
}

fn row_leaf(identity: &IdentityLeafPlan) -> bool {
    match identity {
        IdentityLeafPlan::Arn(_)
        | IdentityLeafPlan::OwnedArn { .. }
        | IdentityLeafPlan::Template(_)
        | IdentityLeafPlan::Key(_) => true,
        IdentityLeafPlan::Fields(fields) => row_fields(fields),
    }
}

fn row_fields(fields: &[IdentityFieldPlan]) -> bool {
    fields.iter().all(|field| {
        !matches!(
            field,
            IdentityFieldPlan::Request(_)
                | IdentityFieldPlan::RequestArn(_)
                | IdentityFieldPlan::RequestInteger { .. }
                | IdentityFieldPlan::Context { .. }
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kind_map::{ApiOnlyMapping, MappingSource, OperationMapping};
    use crate::overlay::{
        Binding, ExecutionBranch, OperationName, OverlayClass, Paginator, Scope, ServiceOverlay,
    };
    use inventory_core::catalog::runtime::RuntimeCatalog;
    use std::collections::BTreeMap;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    const SKIP_REGISTRY: &str = "Id\nItems\nCount\n";

    const SKIP_KINDS: MappingSource<'static> = MappingSource {
        version: 1,
        reviewed: "2026-12-24",
        reviewer: "Skip stage-set fixture",
        default_unmapped_reason: None,
        cfn: &[],
        relations: &[],
        parent_relations: &[],
        compound_relations: &[],
        additional_emissions: &[],
        relation_targets: &[],
        bootstraps: &[],
        api_only: &[ApiOnlyMapping {
            kind: "AWS::ApiOnly::Thing",
            reason: "Skip stage-set fixture",
        }],
        operations: &[
            OperationMapping {
                service: "example",
                operation: "ListThings",
                kind: "AWS::ApiOnly::Thing",
            },
            OperationMapping {
                service: "example",
                operation: "DescribeThing",
                kind: "AWS::ApiOnly::Thing",
            },
        ],
    };

    fn skip_model() -> serde_json::Value {
        serde_json::json!({"smithy":"2.0","shapes":{
            "n#Service":{"type":"service","version":"2020-01-01",
                "operations":[{"target":"n#ListThings"},{"target":"n#DescribeThing"}],
                "traits":{
                    "aws.api#service":{"sdkId":"Example","endpointPrefix":"example","arnNamespace":"example"},
                    "aws.auth#sigv4":{"name":"example"},
                    "aws.protocols#restXml":{}}},
            "n#ListThings":{"type":"operation","input":{"target":"n#ListInput"},
                "output":{"target":"n#ListOutput"},
                "traits":{"smithy.api#readonly":{},
                    "smithy.api#http":{"method":"GET","uri":"/things"}}},
            "n#DescribeThing":{"type":"operation","input":{"target":"n#DescribeInput"},
                "output":{"target":"n#DescribeOutput"},
                "traits":{"smithy.api#readonly":{},
                    "smithy.api#http":{"method":"GET","uri":"/things/{Id}"}}},
            "n#ListInput":{"type":"structure","members":{
                "Id":{"target":"smithy.api#String"}}},
            "n#DescribeInput":{"type":"structure","members":{
                "Id":{"target":"smithy.api#String"}}},
            "n#ListOutput":{"type":"structure","members":{
                "Items":{"target":"n#Items"}}},
            "n#DescribeOutput":{"type":"structure","members":{
                "Items":{"target":"n#Items"}}},
            "n#Items":{"type":"list","member":{"target":"n#Thing"}},
            "n#Thing":{"type":"structure","members":{
                "Id":{"target":"smithy.api#String"},
                "Count":{"target":"smithy.api#Long"}}}
        }})
    }

    fn skip_endpoint() -> Result<crate::endpoints::VerifiedEndpoint, Box<dyn std::error::Error>> {
        let properties = serde_json::json!({"authSchemes":[{"name":"sigv4","signingName":"example","signingRegion":"us-east-1"}]});
        let document = serde_json::json!({"version":"1.0","parameters":{"Region":{"type":"string"}},"rules":[{"type":"endpoint","conditions":[],"endpoint":{"url":"https://example.test","properties":properties}}]});
        let rules = crate::endpoints::RuleSet::parse(
            std::path::Path::new("skip-stage-endpoint.json"),
            &document,
        )?;
        let cases: Vec<crate::endpoints::Case> = serde_json::from_value(
            serde_json::json!([{"params":{"Region":"us-east-1"},"expect":{"endpoint":{"url":"https://example.test","properties":properties}}}]),
        )?;
        rules
            .run_cases(&cases)?
            .verified_endpoint(Some("example"))
            .map_err(|_| "fixture endpoint evidence failed".into())
    }

    fn skip_branch(discriminator: &str, scope: Scope) -> ExecutionBranch {
        ExecutionBranch {
            discriminator: discriminator.to_owned(),
            fixed: BTreeMap::new(),
            bind: BTreeMap::new(),
            emission: None,
            row_policy: None,
            scope,
            request_region: None,
        }
    }

    fn compile_skip_fixture(
        parent_branches: Vec<ExecutionBranch>,
        child_branches: Vec<ExecutionBranch>,
        digest: Option<&str>,
    ) -> Result<(Vec<u8>, CheckedOverlays), Box<dyn std::error::Error>> {
        let directory = tempfile::tempdir()?;
        let source = directory.path().join("source");
        let model_dir = source.join("models/example/service/2020-01-01");
        std::fs::create_dir_all(&model_dir)?;
        std::fs::write(
            model_dir.join("model.json"),
            serde_json::to_vec(&skip_model())?,
        )?;
        let id = MemberPath::new("Id")?;
        let skip = Vec::<OperationName>::new();
        let skip_evidence = BTreeMap::new();
        let (inner_skip, inner_skip_evidence) = match digest {
            Some(present_digest) => (
                vec![OperationName::new("DescribeThing")?],
                BTreeMap::from([(
                    OperationName::new("DescribeThing")?,
                    SkipEvidence::new(
                        "example",
                        "ListThings",
                        "DescribeThing",
                        present_digest,
                        "ListThings.Items[] == DescribeThing.Items[]",
                        1,
                        "2026-12-24",
                    )?,
                )]),
            ),
            None => (skip, skip_evidence),
        };
        let list_plan = OperationOverlay {
            class: Some(OverlayClass::Enumerate),
            scope: Some(Scope::Region),
            items: Some(ItemSelector::parse("Items")?),
            identity: Some(Identity::Key(vec![id.clone()])),
            paginator: Some(Paginator::None),
            branches: parent_branches,
            skip: inner_skip,
            skip_evidence: inner_skip_evidence,
            ..OperationOverlay::default()
        };
        let describe_plan = OperationOverlay {
            class: Some(OverlayClass::Expand),
            scope: Some(Scope::Region),
            items: Some(ItemSelector::parse("Items")?),
            identity: Some(Identity::Key(vec![id.clone()])),
            paginator: Some(Paginator::None),
            bind: BTreeMap::from([(
                MemberPath::new("Id")?,
                Binding::From {
                    operation: OperationName::new("ListThings")?,
                    path: MemberPath::new("Id")?,
                },
            )]),
            branches: child_branches,
            ..OperationOverlay::default()
        };
        let policies = [ServiceOverlay::new(
            "example",
            vec![("ListThings", list_plan), ("DescribeThing", describe_plan)],
        )?];
        let checked = crate::overlay::check_policies(
            &source,
            &policies,
            &crate::classes::DenyList::builtin(),
        )?;
        let fields = crate::smithy::Registry::parse(SKIP_REGISTRY)?;
        let base = crate::smithy::build_catalog(&source, &fields, "skip-stage-fixture")?;
        let kinds = SKIP_KINDS.compile(&crate::names::Exceptions::none())?;
        let endpoints = BTreeMap::from([("example".to_owned(), skip_endpoint()?)]);
        let bytes = crate::runtime_catalog::augment(&base, &checked, &kinds, &endpoints)?;
        Ok((bytes, checked))
    }

    fn validated_receipts(
        parent_branches: Vec<ExecutionBranch>,
        child_branches: Vec<ExecutionBranch>,
    ) -> Result<(), String> {
        let (base_bytes, _) =
            compile_skip_fixture(parent_branches.clone(), child_branches.clone(), None)
                .map_err(|error| error.to_string())?;
        let base_catalog =
            RuntimeCatalog::from_bytes(&base_bytes).map_err(|error| error.to_string())?;
        let digest =
            SkipEvidence::fingerprint(&base_catalog, "example", "ListThings", "DescribeThing")
                .map_err(|error| error.to_string())?;
        let (bytes, checked) = compile_skip_fixture(parent_branches, child_branches, Some(&digest))
            .map_err(|error| error.to_string())?;
        let catalog = RuntimeCatalog::from_bytes(&bytes).map_err(|error| error.to_string())?;
        validate_receipts(&catalog, &checked).map_err(|error| error.to_string())
    }

    #[test]
    fn given_missing_child_branch_when_stage_sets_compared_then_receipts_rejected() -> TestResult {
        let error = validated_receipts(
            vec![
                skip_branch("manual", Scope::Region),
                skip_branch("automated", Scope::Region),
            ],
            vec![skip_branch("manual", Scope::Region)],
        )
        .err()
        .ok_or("stage-set gap accepted")?;
        assert!(
            error.contains("branch resource scope or emission differs"),
            "{error}"
        );
        Ok(())
    }

    #[test]
    fn given_matching_stage_sets_when_receipts_validated_then_accepted() -> TestResult {
        validated_receipts(
            vec![
                skip_branch("manual", Scope::Region),
                skip_branch("automated", Scope::Region),
            ],
            vec![
                skip_branch("manual", Scope::Region),
                skip_branch("automated", Scope::Region),
            ],
        )?;
        Ok(())
    }

    #[test]
    fn given_branch_scope_mismatch_when_stage_sets_compared_then_receipts_rejected() -> TestResult {
        let error = validated_receipts(
            vec![
                skip_branch("manual", Scope::Region),
                skip_branch("automated", Scope::Region),
            ],
            vec![
                skip_branch("manual", Scope::Region),
                skip_branch("automated", Scope::Account),
            ],
        )
        .err()
        .ok_or("scope mismatch accepted")?;
        assert!(
            error.contains("branch resource scope or emission differs"),
            "{error}"
        );
        Ok(())
    }

    #[test]
    fn given_extra_parent_branch_when_stage_sets_compared_then_receipts_rejected() -> TestResult {
        let error = validated_receipts(
            vec![
                skip_branch("manual", Scope::Region),
                skip_branch("automated", Scope::Region),
                skip_branch("backup", Scope::Region),
            ],
            vec![skip_branch("manual", Scope::Region)],
        )
        .err()
        .ok_or("extra parent branch accepted")?;
        assert!(
            error.contains("branch resource scope or emission differs"),
            "{error}"
        );
        Ok(())
    }

    #[test]
    fn given_branchless_parent_when_child_has_branches_then_receipts_rejected() -> TestResult {
        let error = validated_receipts(vec![], vec![skip_branch("manual", Scope::Region)])
            .err()
            .ok_or("branchless/branched mismatch accepted")?;
        assert!(
            error.contains("branch resource scope or emission differs"),
            "{error}"
        );
        Ok(())
    }

    #[test]
    fn given_branchless_parent_and_child_when_stage_sets_compared_then_accepted() -> TestResult {
        validated_receipts(vec![], vec![])?;
        Ok(())
    }
}
pub(crate) fn check_root(
    root: &std::path::Path,
    checked: &CheckedOverlays,
) -> Result<(), CheckError> {
    if checked
        .services()
        .iter()
        .flat_map(|service| service.callable())
        .all(|plan| plan.plan().skip.is_empty())
    {
        return Ok(());
    }
    let cfn = crate::report::read_text(&root.join("catalog/cloudcontrol-universal.json"))?;
    let kinds =
        crate::kind_map::load(root, cfn.as_bytes()).map_err(|error| CheckError::Invalid {
            service: String::new(),
            operation: String::new(),
            key: "skip.kind_map".to_owned(),
            value: error.to_string(),
            rule: "skip requires a valid kind map",
        })?;
    validate(checked, &kinds)
}

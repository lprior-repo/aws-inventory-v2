use super::*;
use crate::consumer_fixture as fixture;
use fixture::TestResult;
use inventory_core::{
    catalog::runtime::{RuntimeCatalog, TagEndpointPlan},
    inventory::{Region, ResourceId, Tag},
    record::Record,
};
use inventory_engine::inventory::SweepId;

const SERVICE: &str = "resource-explorer-2";
const INDEX: &str = "arn:aws:resource-explorer-2:us-east-1:123456789012:index/abcdefgh";
const VIEW: &str = "arn:aws:resource-explorer-2:us-east-1:123456789012:view/test/abcdefgh";

async fn decode(
    catalog: &RuntimeCatalog<'_>,
    plan: &CallablePlan<'_>,
    body: &serde_json::Value,
) -> TestResult<Record> {
    let input = crate::input::root_bindings(plan, None, None)?;
    decode_input(catalog, plan, &input, body).await
}

async fn decode_parent(
    catalog: &RuntimeCatalog<'_>,
    plan: &CallablePlan<'_>,
    parent_arn: &str,
    body: &serde_json::Value,
) -> TestResult<Record> {
    let fields = crate::sdk_test_support::production_fields()?;
    let field = fields.id("resourceArn").ok_or("resourceArn field absent")?;
    let input = Record::encode(&inventory_core::record::Value::Map(
        std::collections::BTreeMap::from([(
            inventory_core::record::Key::Field(field),
            inventory_core::record::Value::Text(parent_arn.to_owned()),
        )]),
    ))?;
    decode_input(catalog, plan, &input, body).await
}

async fn decode_input(
    catalog: &RuntimeCatalog<'_>,
    plan: &CallablePlan<'_>,
    input: &Record,
    body: &serde_json::Value,
) -> TestResult<Record> {
    let (page, _) = crate::sdk_test_support::invoke_replay(
        catalog,
        plan,
        "us-east-1",
        input,
        serde_json::to_vec(body)?,
    )
    .await?;
    Ok(page.record)
}

fn owner(plan: &CallablePlan<'_>, arn: &str) -> TestResult<ResourceKey> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::Regional(RegionId::parse("us-east-1")?),
        kind: plan.kind().clone(),
        id: ResourceId::parse(arn)?,
    })
}

fn tag_child(
    plan: &CallablePlan<'_>,
    endpoint: &CallablePlan<'_>,
    row: &Record,
    owner: &ResourceKey,
) -> TestResult<WorkSpec> {
    let sweep = SweepId::new("resource-explorer-tag-fallback".to_owned())?;
    let context = tag_endpoint::ChildContext {
        parent_plan: plan,
        plan: endpoint,
        request: row,
        sweep: &sweep,
        discovery: &bytes::Bytes::new(),
        discovery_digest: inventory_core::record::ContentHash::from_bytes([0; 32]),
        branch: None,
    };
    let mut budget = child::PageContextBudget::new(&DiscoveryContext::empty(), 1)?;
    Ok(tag_endpoint::child_work(&context, row, owner, &mut budget)?
        .ok_or("reviewed fallback was not planned")?)
}

#[tokio::test]
async fn complete_resource_explorer_index_tags_remove_one_call_but_keep_fallbacks() -> TestResult {
    let compiled = fixture::compile(
        SERVICE,
        "2022-07-28",
        &["GetIndex", "ListViews", "ListTagsForResource"],
    )?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    let index = catalog.lookup(SERVICE, "GetIndex").ok_or("index plan")?;
    let views = catalog.lookup(SERVICE, "ListViews").ok_or("views plan")?;
    let endpoint = catalog
        .lookup(SERVICE, "ListTagsForResource")
        .ok_or("tag plan")?;
    let owner_view = owner(views, VIEW)?;
    let view_row =
        inventory_core::record::scalar_record(inventory_core::record::ValueRef::Text(VIEW))?;
    let view_child = tag_child(views, endpoint, &view_row, &owner_view)?;
    for (tags, coverage, expected, remaining) in [
        (
            Some(serde_json::json!({"team":"infra"})),
            TagCoverage::Complete,
            vec![Tag::new("team", "infra")?],
            0,
        ),
        (
            Some(serde_json::json!({})),
            TagCoverage::Complete,
            vec![],
            0,
        ),
        (None, TagCoverage::Unobserved, vec![], 1),
        (
            Some(serde_json::json!({"":"invalid"})),
            TagCoverage::Partial,
            vec![],
            1,
        ),
    ] {
        verify_case(
            &catalog,
            index,
            endpoint,
            &view_child,
            (tags, coverage, expected, remaining),
        )
        .await?;
    }
    Ok(())
}

async fn verify_case(
    catalog: &RuntimeCatalog<'_>,
    index: &CallablePlan<'_>,
    endpoint: &CallablePlan<'_>,
    view_child: &WorkSpec,
    (tags, coverage, expected, remaining): (
        Option<serde_json::Value>,
        TagCoverage,
        Vec<Tag>,
        usize,
    ),
) -> TestResult {
    let owner_index = owner(index, INDEX)?;
    let body = match &tags {
        Some(present_tags) => serde_json::json!({"Arn": INDEX, "Tags": present_tags}),
        None => serde_json::json!({"Arn": INDEX}),
    };
    let row = decode(catalog, index, &body).await?;
    let snapshots = rows::tags(
        index,
        std::slice::from_ref(&row),
        std::slice::from_ref(&owner_index),
    )?;
    let [inline] = snapshots.as_slice() else {
        return Err("expected one inline snapshot".into());
    };
    assert_eq!(inline.coverage(), coverage);
    assert_eq!(inline.tags(), expected.as_slice());
    if coverage == TagCoverage::Complete {
        let PlanPurpose::TagEndpoint(TagEndpointPlan {
            tags: endpoint_tags,
            ..
        }) = endpoint.purpose()
        else {
            return Err("tag endpoint plan purpose absent".into());
        };
        let endpoint_record =
            decode_parent(catalog, endpoint, INDEX, &serde_json::json!({"Tags": tags})).await?;
        let separate = record::tag_observation(&endpoint_record, &owner_index, endpoint_tags)?;
        assert_eq!(inline, &separate, "skipping the call must not change tags");
    }
    let mut planned = vec![
        tag_child(index, endpoint, &row, &owner_index)?,
        view_child.clone(),
    ];
    let mut expected_iter = planned.iter().map(|work| work.scope().clone()).collect();
    drop_redundant_index_tag_read(index, &snapshots, &mut planned, &mut expected_iter);
    assert_eq!(planned.len(), remaining + 1);
    assert_eq!(
        planned
            .iter()
            .filter(|work| work.scope().parent() == Some(&owner_index))
            .count(),
        remaining
    );
    assert!(
        planned
            .iter()
            .any(|work| work.scope() == view_child.scope())
    );
    Ok(())
}

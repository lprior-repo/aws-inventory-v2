use super::policy_dfgk_tests::{project_children, projected_references};
use super::*;
use crate::execution::page::cursor;
use inventory_core::catalog::runtime::{BindingSource, ItemPlan, RuntimeCatalog, TokenPlacement};
use inventory_engine::inventory::{
    PageCommit, PgStore, SchemaRegistry, SweepId, WorkLease, WorkSpec,
};
use inventory_harness::postgres::TestDatabase;
use serde_json::{Value as Json, json};
use std::{collections::BTreeSet, error::Error};

type TestResult<T = ()> = Result<T, Box<dyn Error>>;
const ACCOUNT: &str = "123456789012";
const ROOT: &str = "DescribeVpcs";
const CHILD: &str = "GetVpcResourcesBlockingEncryptionEnforcement";
const RESOURCE_KIND: &str = "AWS::ApiOnly::Ec2VpcEncryptionNonCompliantResource";
const VPC_KIND: &str = "AWS::EC2::VPC";
const ROOT_TOKEN: &str = "vpc-root-page-two";
const CHILD_TOKEN: &str = "vpc-child-page-two";

struct Scenario<'a, 'catalog> {
    catalog: &'a RuntimeCatalog<'catalog>,
    database: TestDatabase,
    store: PgStore,
    sweep: SweepId,
    account: AccountId,
    home: RegionId,
    consumers: ConsumerIndex<'a, 'catalog>,
}

#[derive(Default)]
struct Observed {
    roots: BTreeSet<String>,
    root_counts: std::collections::BTreeMap<String, usize>,
    children: BTreeSet<String>,
    child_scopes: std::collections::BTreeMap<String, BTreeSet<Vec<u8>>>,
    child_counts: std::collections::BTreeMap<String, usize>,
    root_pages: usize,
    child_pages: usize,
}

impl Observed {
    fn assert_expected(&self, plan: &CallablePlan<'_>, child: &CallablePlan<'_>) -> TestResult {
        assert_eq!(self.root_pages, 4);
        assert_eq!(self.child_pages, 13);
        assert_eq!(
            self.roots,
            BTreeSet::from([
                "us-east-1|vpc-a".to_owned(),
                "us-east-1|vpc-b".to_owned(),
                "us-east-1|vpc-c".to_owned(),
                "us-west-2|vpc-a".to_owned(),
                "us-west-2|vpc-b".to_owned(),
                "us-west-2|vpc-c".to_owned(),
            ])
        );
        let expected_counts = std::collections::BTreeMap::from([
            ("us-east-1|vpc-a".to_owned(), 1),
            ("us-east-1|vpc-b".to_owned(), 3),
            ("us-east-1|vpc-c".to_owned(), 1),
            ("us-west-2|vpc-a".to_owned(), 1),
            ("us-west-2|vpc-b".to_owned(), 2),
            ("us-west-2|vpc-c".to_owned(), 1),
        ]);
        assert_eq!(self.root_counts, expected_counts);
        let mut expected_contexts = expected_child_contexts(plan, child, "us-east-1")?;
        expected_contexts.extend(expected_child_contexts(plan, child, "us-west-2")?);
        let expected_context_counts = std::collections::BTreeMap::from([
            ("us-east-1|vpc-a".to_owned(), 1),
            ("us-east-1|vpc-b".to_owned(), 2),
            ("us-east-1|vpc-c".to_owned(), 1),
            ("us-west-2|vpc-a".to_owned(), 1),
            ("us-west-2|vpc-b".to_owned(), 1),
            ("us-west-2|vpc-c".to_owned(), 1),
        ]);
        let actual_context_counts = expected_contexts
            .iter()
            .map(|(scope, contexts)| (scope.clone(), contexts.len()))
            .collect::<std::collections::BTreeMap<_, _>>();
        assert_eq!(actual_context_counts, expected_context_counts);
        assert_eq!(self.child_scopes, expected_contexts);
        let expected_pages = expected_contexts
            .iter()
            .flat_map(|(scope, contexts)| {
                contexts.iter().map(move |context| {
                    let pages = if scope == "us-west-2|vpc-c" { 1 } else { 2 };
                    (format!("{scope}|{:?}", context), pages)
                })
            })
            .collect::<std::collections::BTreeMap<_, _>>();
        assert_eq!(self.child_counts, expected_pages);
        let expected_calls = expected_pages
            .iter()
            .flat_map(|(scope, pages)| (0..*pages).map(move |page| format!("{scope}|{page}")))
            .collect::<BTreeSet<_>>();
        assert_eq!(self.children, expected_calls);
        assert_eq!(self.children.len(), 13);
        Ok(())
    }
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn describe_vpcs_fans_out_every_vpc_pages_children_and_settles_denied_scope_as_inaccessible()
-> TestResult {
    let bytes = catalog()?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let scenario = Scenario::new(&catalog).await?;
    let parent = plan(&catalog, ROOT)?;
    let child = plan(&catalog, CHILD)?;
    assert_child_policy(&catalog, child)?;
    assert_root_context_projection(&catalog, parent)?;
    scenario.seed(parent, "us-east-1").await?;
    scenario.seed(parent, "us-west-2").await?;

    let observed = scenario.collect(parent, child).await?;
    observed.assert_expected(parent, child)?;
    scenario.assert_persisted().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn malformed_vpc_identity_fails_without_commit_and_recovers_after_release() -> TestResult {
    let bytes = catalog()?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let parent = plan(&catalog, ROOT)?;
    let child = plan(&catalog, CHILD)?;
    assert_root_context_projection(&catalog, parent)?;
    assert_malformed_vpc_recovery(&catalog, parent, child).await
}

async fn assert_malformed_vpc_recovery(
    catalog: &RuntimeCatalog<'_>,
    parent: &CallablePlan<'_>,
    child: &CallablePlan<'_>,
) -> TestResult {
    let scenario = Scenario::new(catalog).await?;
    scenario.seed(parent, "us-east-1").await?;
    let lease = scenario.claim().await?;
    let (request, _) = scenario.request(parent, &lease).await?;
    let failure = scenario
        .apply(parent, lease.clone(), &request, json!({"Vpcs":[{}]}))
        .await;
    let Err(error) = failure else {
        return Err("VPC row without modeled identity was accepted".into());
    };
    let Some(SweepError::Operation(actual)) = error.downcast_ref::<SweepError>() else {
        return Err(format!("wrong malformed VPC error: {error}").into());
    };
    assert_eq!(*actual, "modeled identity path is absent");
    assert!(scenario.resources(VPC_KIND).await?.is_empty());
    scenario.store.release_lease(lease).await?;

    let retry = scenario.claim().await?;
    let (resolved_request, _) = scenario.request(parent, &retry).await?;
    scenario
        .apply(
            parent,
            retry,
            &resolved_request,
            json!({"Vpcs":[{"VpcId":"vpc-a"}]}),
        )
        .await?;
    let child_lease = scenario.claim().await?;
    assert_eq!(child_lease.scope().operation().as_str(), CHILD);
    let (child_request, wire) = scenario.request(child, &child_lease).await?;
    assert_eq!(wire_text(&wire, "Action")?.as_deref(), Some(CHILD));
    assert_eq!(wire_text(&wire, "VpcId")?.as_deref(), Some("vpc-a"));
    scenario
        .apply(
            child,
            child_lease,
            &child_request,
            json!({"NonCompliantResources":[]}),
        )
        .await?;
    assert!(
        scenario
            .store
            .claim(&scenario.sweep, crate::execution::now_ms()?, 60_000)
            .await?
            .is_none(),
        "valid retry and its child work should complete"
    );
    assert_eq!(
        scenario
            .resources(VPC_KIND)
            .await?
            .into_iter()
            .collect::<BTreeSet<_>>(),
        BTreeSet::from([("us-east-1".to_owned(), "vpc-a".to_owned())])
    );
    Ok(())
}

fn assert_root_context_projection(
    catalog: &RuntimeCatalog<'_>,
    parent: &CallablePlan<'_>,
) -> TestResult {
    let projection = parent.context_projection();
    assert_eq!(
        projection_names(catalog, &projection.selected)?,
        BTreeSet::from([vec!["VpcId".to_owned()]])
    );
    assert!(projection.response.is_empty());
    assert!(projection.request.is_empty());
    Ok(())
}

fn projection_names(
    catalog: &RuntimeCatalog<'_>,
    paths: &[Box<[inventory_core::record::FieldId]>],
) -> TestResult<BTreeSet<Vec<String>>> {
    paths
        .iter()
        .map(|path| {
            path.iter()
                .map(|field| Ok(catalog.catalog().field_name(*field)?.to_owned()))
                .collect()
        })
        .collect()
}

fn assert_child_policy(catalog: &RuntimeCatalog<'_>, child: &CallablePlan<'_>) -> TestResult {
    use inventory_core::catalog::runtime::PlanScope;
    assert_eq!(child.kind().as_str(), RESOURCE_KIND);
    assert_eq!(child.scope(), PlanScope::Region);
    let binding = child
        .bindings()
        .first()
        .ok_or("child VpcId binding absent")?;
    assert_eq!(field_name(catalog, binding.path.first().copied())?, "VpcId");
    let BindingSource::Operation {
        service,
        operation,
        path,
    } = &binding.source
    else {
        return Err("child VpcId binding is not from DescribeVpcs".into());
    };
    assert_eq!((service.as_ref(), operation.as_ref()), ("ec2", ROOT));
    assert_eq!(field_name(catalog, path.first().copied())?, "VpcId");
    let ItemPlan::Path(items) = child.items() else {
        return Err("child item selector is not a modeled path".into());
    };
    assert_eq!(
        field_name(catalog, items.first().copied())?,
        "NonCompliantResources"
    );
    let token = child
        .pagination()
        .tokens
        .first()
        .ok_or("child paginator absent")?;
    assert_eq!(child.pagination().tokens.len(), 1);
    let TokenPlacement::Query(name) = &token.request_placement else {
        return Err("child continuation is not an EC2 Query parameter".into());
    };
    assert_eq!(name, "NextToken");
    assert_eq!(
        field_name(catalog, token.request_path.first().copied())?,
        "NextToken"
    );
    assert_eq!(
        field_name(catalog, token.response_path.first().copied())?,
        "NextToken"
    );
    Ok(())
}

fn field_name(
    catalog: &RuntimeCatalog<'_>,
    field: Option<inventory_core::record::FieldId>,
) -> TestResult<String> {
    let resolved_field = field.ok_or("modeled field path is empty")?;
    Ok(catalog.catalog().field_name(resolved_field)?.to_owned())
}

fn child_vpc_source_field(
    parent: &CallablePlan<'_>,
    child: &CallablePlan<'_>,
) -> TestResult<inventory_core::record::FieldId> {
    let binding = child
        .bindings()
        .first()
        .ok_or("child VpcId binding absent")?;
    let BindingSource::Operation {
        service,
        operation,
        path,
    } = &binding.source
    else {
        return Err("child VpcId binding is not operation-sourced".into());
    };
    if service.as_ref() != "ec2" || operation.as_ref() != ROOT {
        return Err("child VpcId source operation does not match DescribeVpcs".into());
    }
    let [target] = binding.path.as_ref() else {
        return Err("child VpcId binding target is not one field".into());
    };
    let [source] = path.as_ref() else {
        return Err("child VpcId source path is not one field".into());
    };
    if target != source {
        return Err("child VpcId binding target differs from its source field".into());
    }
    let [selected] = parent.context_projection().selected.as_ref() else {
        return Err("DescribeVpcs selected VpcId path absent or ambiguous".into());
    };
    let [field] = selected.as_ref() else {
        return Err("DescribeVpcs selected VpcId path is not one field".into());
    };
    if binding.path.as_ref() != [*field] || path.as_ref() != [*field] {
        return Err("child VpcId binding does not match the DescribeVpcs selected VpcId".into());
    }
    Ok(*field)
}

fn assert_page_size_wire(
    plan: &CallablePlan<'_>,
    wire: &http::Request<bytes::Bytes>,
) -> TestResult {
    let expected = plan
        .pagination()
        .page_size
        .as_ref()
        .map(|size| match size.value() {
            inventory_core::record::Value::Int(value) => Ok(value.to_string()),
            inventory_core::record::Value::Text(value) => Ok(value),
            _ => Err("modeled page size is not an EC2 Query scalar"),
        })
        .transpose()?;
    assert_eq!(wire_text(wire, "MaxResults")?, expected);
    Ok(())
}

fn assert_bound_vpc_request(
    plan: &CallablePlan<'_>,
    request: &Record,
    expected: &str,
) -> TestResult {
    let binding = plan
        .bindings()
        .first()
        .ok_or("child VpcId binding absent")?;
    let [field] = binding.path.as_ref() else {
        return Err("child VpcId binding path is not one field".into());
    };
    let value = request
        .root()
        .get_field(*field)?
        .ok_or("selected child VpcId binding absent")?;
    let inventory_core::record::ValueRef::Text(actual) = value else {
        return Err("selected child VpcId binding is not text".into());
    };
    assert_eq!(actual, expected);
    Ok(())
}

fn planned_request(
    base: &Record,
    plan: &CallablePlan<'_>,
    cursor: &cursor::Cursor,
) -> TestResult<Record> {
    let mut fields = cursor.request_fields(plan.pagination())?;
    if let Some(size) = plan.pagination().page_size.as_ref() {
        fields.push(input::InputField {
            path: size.path.clone(),
            value: size.value(),
        });
    }
    Ok(input::merge_input(base, &fields)?)
}

fn expected_child_contexts(
    plan: &CallablePlan<'_>,
    child: &CallablePlan<'_>,
    region_name: &str,
) -> TestResult<std::collections::BTreeMap<String, BTreeSet<Vec<u8>>>> {
    let region = Region::Regional(RegionId::parse(region_name)?);
    let account = AccountId::parse(ACCOUNT)?;
    let base = input::root_bindings(plan, Some(&account), Some(&region))?;
    let first_cursor = cursor::Cursor::decode(None)?;
    let first_request = planned_request(&base, plan, &first_cursor)?;
    let page_one = fixture_root_page(region_name, false);
    let page_two = fixture_root_page(region_name, true);
    let fields = crate::sdk_test_support::production_fields()?;
    let first_response = crate::sdk_test_support::record_from_json(&fields, &page_one)?;
    let advance = cursor::Cursor::decode(None)?
        .next(
            plan.pagination(),
            &first_response,
            &http::HeaderMap::new(),
            10,
        )?
        .ok_or("DescribeVpcs fixture continuation absent")?;
    let second_cursor = cursor::Cursor::decode(Some(advance.cursor.as_bytes()))?;
    let second_request = planned_request(&base, plan, &second_cursor)?;
    let first =
        expected_page_contexts(plan, child, region_name, &fields, &page_one, &first_request)?;
    let second = expected_page_contexts(
        plan,
        child,
        region_name,
        &fields,
        &page_two,
        &second_request,
    )?;
    let mut expected = first;
    for (key, contexts) in second {
        expected.entry(key).or_default().extend(contexts);
    }
    Ok(expected)
}

fn expected_page_contexts(
    plan: &CallablePlan<'_>,
    child: &CallablePlan<'_>,
    region_name: &str,
    fields: &catalog_tool::smithy::Registry,
    body: &Json,
    request: &Record,
) -> TestResult<std::collections::BTreeMap<String, BTreeSet<Vec<u8>>>> {
    use inventory_core::record::ValueRef;
    let response = crate::sdk_test_support::record_from_json(fields, body)?;
    let rows = crate::record::item_records(&response, plan.items())?;
    let raw_rows = body
        .get("Vpcs")
        .and_then(Json::as_array)
        .ok_or("VPC fixture omitted Vpcs")?;
    if rows.len() != raw_rows.len() {
        return Err("VPC fixture rows were not preserved by item selection".into());
    }
    let id_path = child_vpc_source_field(plan, child)?;
    if fields.name(id_path) != Some("VpcId") {
        return Err("DescribeVpcs selected child source is not VpcId".into());
    }
    let ItemPlan::Path(path) = plan.items() else {
        return Err("DescribeVpcs fixture requires an item path".into());
    };
    let [item_field] = path.as_ref() else {
        return Err("DescribeVpcs item selector is not one field".into());
    };
    if fields.name(*item_field) != Some("Vpcs") {
        return Err("DescribeVpcs item selector is not Vpcs".into());
    }
    let service = ServiceId::parse("ec2")?;
    let operation = OperationId::parse(ROOT)?;
    let mut expected = std::collections::BTreeMap::new();
    for (ordinal, (raw, row)) in raw_rows.iter().zip(&rows).enumerate() {
        let Some(vpc) = raw.get("VpcId").and_then(Json::as_str) else {
            return Err("valid VPC fixture omitted its required modeled identity".into());
        };
        assert!(
            raw.get("CidrBlock").is_none(),
            "sparse VPC fixture unexpectedly included optional context"
        );
        let binding_value = row
            .root()
            .get_field(id_path)?
            .ok_or("selected child VpcId source field absent")?;
        let ValueRef::Text(id) = binding_value else {
            return Err("selected child VpcId source field is not text".into());
        };
        if id != vpc {
            return Err("fixture VPC identity differs from its selected child binding".into());
        }
        let frame = DiscoveryFrame::project(
            &inventory_core::inventory::DiscoveryFrameIdentity {
                service: service.clone(),
                operation: operation.clone(),
                ordinal: u32::try_from(ordinal)?,
                branch: None,
            },
            plan.context_projection(),
            row,
            &response,
            request,
        )?;
        let digest = DiscoveryContext::empty().push(frame)?.discriminator()?;
        expected
            .entry(format!("{region_name}|{vpc}"))
            .or_insert_with(BTreeSet::new)
            .insert(digest.as_bytes().to_vec());
    }
    Ok(expected)
}

fn fixture_root_page(region: &str, second: bool) -> Json {
    if second && region == "us-east-1" {
        json!({"Vpcs":[{"VpcId":"vpc-b"},{"VpcId":"vpc-b"},{"VpcId":"vpc-c"}]})
    } else if second {
        json!({"Vpcs":[{"VpcId":"vpc-b"},{"VpcId":"vpc-c"}]})
    } else {
        json!({"Vpcs":[{"VpcId":"vpc-b"},{"VpcId":"vpc-a"}],"NextToken":ROOT_TOKEN})
    }
}
fn denied_child_page(region: &str, vpc: &str, second: bool) -> Option<bool> {
    if region == "us-west-2" && vpc == "vpc-c" {
        Some(false)
    } else if region == "us-east-1" && vpc == "vpc-a" && second {
        Some(true)
    } else {
        None
    }
}

fn expected_resources() -> Vec<(String, String)> {
    ["us-east-1", "us-west-2"]
        .into_iter()
        .flat_map(|region| {
            ["vpc-a", "vpc-b", "vpc-c"]
                .into_iter()
                .filter(move |vpc| region == "us-east-1" || *vpc != "vpc-c")
                .flat_map(move |vpc| {
                    ["first", "second"]
                        .into_iter()
                        .filter(move |suffix| {
                            region != "us-east-1" || vpc != "vpc-a" || *suffix == "first"
                        })
                        .map(move |suffix| (region.to_owned(), format!("{vpc}-{suffix}")))
                })
        })
        .collect()
}

impl<'a, 'catalog> Scenario<'a, 'catalog> {
    async fn collect(
        &self,
        parent: &CallablePlan<'_>,
        child: &CallablePlan<'_>,
    ) -> TestResult<Observed> {
        let mut observed = Observed::default();
        for _ in 0..17 {
            let lease = self.claim().await?;
            match lease.scope().operation().as_str() {
                ROOT => {
                    observed.root_pages += 1;
                    self.root_page(
                        parent,
                        lease,
                        &mut observed.roots,
                        &mut observed.root_counts,
                    )
                    .await?;
                }
                CHILD => {
                    observed.child_pages += 1;
                    self.child_page(child, lease, &mut observed).await?;
                }
                operation => return Err(format!("unexpected EC2 operation {operation}").into()),
            }
        }
        assert!(
            self.store
                .claim(&self.sweep, crate::execution::now_ms()?, 60_000)
                .await?
                .is_none(),
            "unexpected EC2 work remained"
        );
        Ok(observed)
    }

    async fn assert_persisted(&self) -> TestResult {
        assert_eq!(
            self.resources(VPC_KIND)
                .await?
                .into_iter()
                .collect::<BTreeSet<_>>(),
            BTreeSet::from([
                ("us-east-1".to_owned(), "vpc-a".to_owned()),
                ("us-east-1".to_owned(), "vpc-b".to_owned()),
                ("us-east-1".to_owned(), "vpc-c".to_owned()),
                ("us-west-2".to_owned(), "vpc-a".to_owned()),
                ("us-west-2".to_owned(), "vpc-b".to_owned()),
                ("us-west-2".to_owned(), "vpc-c".to_owned()),
            ]),
            "root VPC resources are region-qualified and exact"
        );
        let summary = self.store.sweep_summary(&self.sweep).await?;
        assert_eq!(
            (
                summary.work_pending,
                summary.complete_scopes,
                summary.inaccessible_scopes,
                summary.partial_scopes
            ),
            (0, 7, 1, 1)
        );
        assert_eq!(self.resources(RESOURCE_KIND).await?, expected_resources());
        Ok(())
    }

    async fn new(catalog: &'a RuntimeCatalog<'catalog>) -> TestResult<Self> {
        let registry = SchemaRegistry::new(catalog.raw_bytes(), catalog.schemas().to_vec())?;
        let (database, store) = crate::test_store::create(registry).await?;
        Ok(Self {
            catalog,
            database,
            store,
            sweep: SweepId::new("ec2-vpc-enforcement-fanout".to_owned())?,
            account: AccountId::parse(ACCOUNT)?,
            home: RegionId::parse("us-east-1")?,
            consumers: ConsumerIndex::build(catalog)?,
        })
    }

    async fn seed(&self, plan: &CallablePlan<'_>, region: &str) -> TestResult {
        let parsed_region = Region::Regional(RegionId::parse(region)?);
        let scope = ScopeKey::new(
            self.account.clone(),
            parsed_region.clone(),
            ServiceId::parse("ec2")?,
            OperationId::parse(ROOT)?,
            None,
        )?;
        let bindings = input::root_bindings(plan, Some(&self.account), Some(&parsed_region))?;
        self.store
            .seed_works(&[WorkSpec::new(
                self.sweep.clone(),
                scope,
                None,
                bindings.into_bytes(),
            )?])
            .await?;
        Ok(())
    }

    async fn claim(&self) -> TestResult<WorkLease> {
        self.store
            .claim(&self.sweep, crate::execution::now_ms()?, 60_000)
            .await?
            .ok_or_else(|| "expected EC2 work absent".into())
    }

    async fn root_page(
        &self,
        plan: &CallablePlan<'_>,
        lease: WorkLease,
        seen: &mut BTreeSet<String>,
        counts: &mut std::collections::BTreeMap<String, usize>,
    ) -> TestResult {
        if lease.scope().operation().as_str() != ROOT {
            return Err("root VPC page has a different operation key".into());
        }
        let region = lease.scope().region().as_str().to_owned();
        let second = cursor::Cursor::decode(lease.token())?.pages != 0;
        let (request, wire) = self.request(plan, &lease).await?;
        assert_eq!(wire_text(&wire, "Action")?.as_deref(), Some(ROOT));
        assert_eq!(
            wire_text(&wire, "NextToken")?.as_deref(),
            second.then_some(ROOT_TOKEN)
        );
        assert_page_size_wire(plan, &wire)?;
        let page = fixture_root_page(&region, second);
        for vpc in page
            .get("Vpcs")
            .and_then(Json::as_array)
            .ok_or("VPC response omitted Vpcs")?
        {
            let Some(id) = vpc.get("VpcId").and_then(Json::as_str) else {
                continue;
            };
            let key = format!("{region}|{id}");
            seen.insert(key.clone());
            *counts.entry(key).or_default() += 1;
        }
        self.apply(plan, lease, &request, page).await
    }

    async fn child_page(
        &self,
        plan: &CallablePlan<'_>,
        lease: WorkLease,
        observed: &mut Observed,
    ) -> TestResult {
        if lease.scope().operation().as_str() != CHILD {
            return Err("child VPC page has a different operation key".into());
        }
        let region = lease.scope().region().as_str().to_owned();
        let vpc = lease
            .scope()
            .parent()
            .ok_or("child lost its VPC parent")?
            .id
            .as_str()
            .to_owned();
        let context = lease
            .scope()
            .context()
            .ok_or("child scope lost discovery identity")?;
        observed
            .child_scopes
            .entry(format!("{region}|{vpc}"))
            .or_default()
            .insert(context.as_bytes().to_vec());
        let scope_key = format!("{region}|{vpc}|{:?}", context.as_bytes());
        *observed.child_counts.entry(scope_key.clone()).or_default() += 1;
        let second = cursor::Cursor::decode(lease.token())?.pages != 0;
        let (request, wire) = self.request(plan, &lease).await?;
        assert_bound_vpc_request(plan, &request, &vpc)?;
        assert_eq!(wire_text(&wire, "Action")?.as_deref(), Some(CHILD));
        assert_eq!(wire_text(&wire, "VpcId")?.as_deref(), Some(vpc.as_str()));
        assert_eq!(
            wire_text(&wire, "NextToken")?.as_deref(),
            second.then_some(CHILD_TOKEN)
        );
        let denied = denied_child_page(&region, &vpc, second);
        assert_page_size_wire(plan, &wire)?;
        assert!(
            observed
                .children
                .insert(format!("{scope_key}|{}", u8::from(second))),
            "duplicate VPC page"
        );
        if let Some(partial) = denied {
            return self.deny(lease, partial).await;
        }
        let page = if second {
            json!({"NonCompliantResources":[{"Id":format!("{vpc}-second"),"Type":"network-interface"}]})
        } else {
            json!({"NonCompliantResources":[
                {"Id":format!("{vpc}-first"),"Type":"security-group"},
                {"Id":format!("{vpc}-first"),"Type":"security-group"}
            ],"NextToken":CHILD_TOKEN})
        };
        self.apply(plan, lease, &request, page).await
    }

    async fn request(
        &self,
        plan: &CallablePlan<'_>,
        lease: &WorkLease,
    ) -> TestResult<(Record, http::Request<bytes::Bytes>)> {
        use crate::sdk_test_support::{ReplayResponse, SdkReplay, value_from_record};
        use inventory_core::catalog::runtime::RuntimeProtocol;
        if plan.operation_name() != lease.scope().operation().as_str()
            || plan.service_name() != lease.scope().service().as_str()
        {
            return Err("EC2 page plan does not match its scoped work key".into());
        }
        let base = Record::from_bytes(lease.bindings().to_vec())?;
        let cursor = cursor::Cursor::decode(lease.token())?;
        let request = planned_request(&base, plan, &cursor)?;
        let RuntimeProtocol::Ec2Query = plan.protocol() else {
            return Err("fixture protocol is not EC2 Query".into());
        };
        let mut headers = http::HeaderMap::new();
        headers.insert(
            http::header::CONTENT_TYPE,
            http::HeaderValue::from_static("text/xml"),
        );
        let replay = SdkReplay::new([ReplayResponse::new(
            http::StatusCode::OK,
            headers,
            format!("<{}Response/>", plan.operation_name()),
        )])
        .await?;
        let context = replay.context(lease.scope().region().as_str()).await?;
        crate::sdk_test_support::invoke(
            self.catalog,
            &context,
            "ec2",
            plan.operation_name(),
            value_from_record(&request)?,
        )
        .await?;
        let captured = replay.captured_requests()?;
        let wire_request = captured.first().ok_or("EC2 SDK did not send a request")?;
        if captured.len() != 1 {
            return Err("EC2 SDK repeated its request".into());
        }
        let mut wire = http::Request::new(wire_request.body.clone());
        *wire.method_mut() = wire_request.method.clone();
        *wire.uri_mut() = wire_request.uri.clone();
        *wire.headers_mut() = wire_request.headers.clone();
        Ok((request, wire))
    }

    async fn apply(
        &self,
        plan: &CallablePlan<'_>,
        lease: WorkLease,
        request: &Record,
        body: Json,
    ) -> TestResult {
        let fields = crate::sdk_test_support::production_fields()?;
        let response = crate::sdk_test_support::record_from_json(&fields, &body)?;
        let ancestry = if lease.context().is_empty() {
            DiscoveryContext::empty()
        } else {
            DiscoveryContext::decode(lease.context())?
        };
        let context = Context::new(
            plan,
            &self.sweep,
            &self.account,
            &self.home,
            &self.consumers,
        );
        let (observations, children) = project_children(
            self.catalog,
            &context,
            lease.scope(),
            request,
            &response,
            &ancestry,
        )?;
        let unresolved = projected_references(
            self.catalog,
            &context,
            lease.scope(),
            request,
            &response,
            &observations,
        )?;
        let next = cursor::Cursor::decode(lease.token())?.next(
            plan.pagination(),
            &response,
            &http::HeaderMap::new(),
            10,
        )?;
        let done = next.is_none();
        let (next_token, continuation_digest) = next.map_or((None, None), |advance| {
            (
                Some(advance.cursor.into_bytes()),
                advance.continuation_digest,
            )
        });
        self.store
            .commit_page(PageCommit {
                lease,
                observations,
                children,
                unresolved,
                tags: vec![],
                edges: vec![],
                next_token,
                continuation_digest,
                done,
                observed_at_ms: crate::execution::now_ms()?,
            })
            .await?;
        Ok(())
    }

    async fn deny(&self, lease: WorkLease, partial: bool) -> TestResult {
        let summary = super::super::settlement::finish_error(
            &self.store,
            lease,
            SweepError::Api(inventory_engine::limiter::ApiError::Denied(
                "AccessDeniedException".to_owned(),
            )),
            None,
        )
        .await?;
        assert_eq!(summary.outcomes.inaccessible, u64::from(!partial));
        assert_eq!(summary.outcomes.partial, u64::from(partial));
        Ok(())
    }

    async fn resources(&self, kind: &str) -> TestResult<Vec<(String, String)>> {
        let reader = crate::test_store::reader(&self.database).await?;
        let rows = sqlx::query_as::<_, (String, String)>(
            "SELECT region,id FROM inventory.resources WHERE kind=$1 ORDER BY region,id",
        )
        .bind(kind)
        .fetch_all(&reader)
        .await?;
        reader.close().await;
        Ok(rows)
    }
}

fn catalog() -> TestResult<Vec<u8>> {
    crate::execution::test_catalog::compile(
        "ec2",
        "2016-11-15",
        &[ROOT, CHILD],
        None,
        |_, _| Ok(()),
    )
}

fn plan<'a, 'catalog>(
    catalog: &'a RuntimeCatalog<'catalog>,
    operation: &str,
) -> TestResult<&'a CallablePlan<'catalog>> {
    catalog
        .lookup("ec2", operation)
        .ok_or_else(|| format!("EC2 {operation} absent").into())
}

fn wire_text(wire: &http::Request<bytes::Bytes>, field: &str) -> TestResult<Option<String>> {
    let body = std::str::from_utf8(wire.body())?;
    let request = format!("{}&{body}", wire.uri().query().unwrap_or_default());
    Ok(form_urlencoded::parse(request.as_bytes())
        .find_map(|(key, value)| (key == field).then(|| value.into_owned())))
}

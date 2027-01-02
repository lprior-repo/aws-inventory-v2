use super::*;
use crate::worker::PAGE_LIMIT;
use crate::worker::projection::graph_node_key;
use crate::worker::queries::page_of;
use crate::worker::tests::isolation::supervised_async;
use crate::worker::tests::real::fixtures::node as fixture_node;
use crate::worker::tests::real::fixtures::{
    ACCOUNT, Fixture, KIND, REGION, TestResult, edge, everything_deployed, root,
};
use inventory_assessment::evidence::estate::{EstateClassifier, EstateDisposition, EstateReason};
use inventory_core::catalog::Catalog;
use inventory_core::record::{FieldId, Key, Record, Value};
use inventory_deployment::Stored;
use inventory_read::model::{ResourceTag, TagFilter};
use std::collections::BTreeMap;

fn row(account: &str, region: &str, kind: &str, id: &str, name: &str) -> Row {
    Row {
        account: account.to_owned(),
        region: region.to_owned(),
        kind: kind.to_owned(),
        id: id.to_owned(),
        name: name.to_owned(),
        key: format!("{account}/{region}/{kind}/{id}"),
        ..Row::default()
    }
}

fn tagged(mut row: Row, key: &str, value: &str) -> Row {
    row.tags.push(ResourceTag {
        key: key.to_owned(),
        value: value.to_owned(),
    });
    row
}

fn deployed(rows: Vec<Row>) -> Deployed {
    let mut pass = Deployed::default();
    pass.replace_rows(rows);
    pass
}

fn ids(deployed: &Deployed, filter: &Filter) -> Vec<String> {
    deployed
        .matching(filter)
        .map(|row| row.id.clone())
        .collect()
}

fn estate() -> Deployed {
    deployed(vec![
        tagged(
            row(
                "111111111111",
                "us-east-1",
                "AWS::EC2::VPC",
                "vpc-1",
                "Checkout-VPC",
            ),
            "Environment",
            "",
        ),
        tagged(
            row(
                "111111111111",
                "us-east-1",
                "AWS::S3::Bucket",
                "logs",
                "logs",
            ),
            "Environment",
            "prod",
        ),
        row(
            "222222222222",
            "eu-west-1",
            "AWS::EC2::Subnet",
            "subnet-9",
            "subnet-9",
        ),
    ])
}

#[test]
fn given_mixed_case_query_when_filtering_then_name_id_and_kind_match_ascii_case_insensitively() {
    let estate = estate();
    let query = |query: &str| Filter {
        query: query.to_owned(),
        ..Filter::default()
    };
    assert_eq!(ids(&estate, &query("checkout-vpc")), ["vpc-1"]);
    assert_eq!(ids(&estate, &query("SUBNET-9")), ["subnet-9"]);
    assert_eq!(ids(&estate, &query("ec2::")), ["vpc-1", "subnet-9"]);
    assert!(ids(&estate, &query("rds")).is_empty());
    assert_eq!(ids(&estate, &query("vpc vpc-1 aws::ec2")), ["vpc-1"]);
    assert_eq!(ids(&estate, &query("logs AWS::S3")), ["logs"]);
}

#[test]
fn given_empty_query_when_filtering_then_all_rows_remain_visible() {
    let estate = estate();
    assert_eq!(
        ids(&estate, &Filter::default()),
        ["vpc-1", "logs", "subnet-9"]
    );
}

#[test]
fn query_lowercasing_keeps_non_ascii_bytes_case_sensitive() {
    let estate = deployed(vec![row(
        "111111111111",
        "us-east-1",
        "AWS::S3::Bucket",
        "id",
        "Ä",
    )]);
    let upper = Filter {
        query: "Ä".to_owned(),
        ..Filter::default()
    };
    let lower = Filter {
        query: "ä".to_owned(),
        ..Filter::default()
    };
    assert_eq!(ids(&estate, &upper), ["id"]);
    assert!(ids(&estate, &lower).is_empty());
}

#[test]
fn given_tag_filters_when_filtering_then_key_only_and_exact_empty_value_differ() {
    let estate = estate();
    let tag = |value: Option<&str>| Filter {
        tag: Some(TagFilter {
            key: "Environment".to_owned(),
            value: value.map(str::to_owned),
        }),
        ..Filter::default()
    };
    assert_eq!(ids(&estate, &tag(None)), ["vpc-1", "logs"]);
    assert_eq!(ids(&estate, &tag(Some(""))), ["vpc-1"]);
    assert_eq!(ids(&estate, &tag(Some("prod"))), ["logs"]);
}

#[test]
fn given_scope_filters_when_filtering_then_account_region_and_kind_are_exact() {
    let estate = estate();
    let scoped = Filter {
        account: Some("111111111111".to_owned()),
        kind: Some("AWS::S3::Bucket".to_owned()),
        ..Filter::default()
    };
    assert_eq!(ids(&estate, &scoped), ["logs"]);
    let partial = Filter {
        region: Some("us-east".to_owned()),
        ..Filter::default()
    };
    assert!(ids(&estate, &partial).is_empty());
}

#[test]
fn given_deployed_rows_when_counting_then_only_deployed_accounts_regions_and_services_count() {
    assert_eq!(
        estate().counts(),
        Counts {
            accounts: 2,
            regions: 2,
            services: 2,
            resources: 3,
        }
    );
    assert_eq!(deployed(Vec::new()).counts(), Counts::default());
}

#[test]
fn api_only_kinds_count_toward_their_actual_estate_service() {
    let mut rows = vec![
        row(ACCOUNT, REGION, "AWS::S3::Bucket", "a", "a"),
        row(ACCOUNT, REGION, "AWS::ApiOnly::S3::Thing", "b", "b"),
    ];
    assert_eq!(deployed(rows.clone()).counts().services, 1);
    rows.push(row(
        ACCOUNT,
        REGION,
        "AWS::ApiOnly::Bedrock::Model",
        "c",
        "c",
    ));
    assert_eq!(deployed(rows).counts().services, 2);
}

#[test]
fn given_more_than_a_page_when_paging_then_every_matching_row_arrives_once_in_order() {
    let rows = (0..1201)
        .map(|index| {
            let id = format!("i-{index:06}");
            row("111111111111", "us-east-1", "AWS::EC2::Instance", &id, &id)
        })
        .collect();
    let estate = deployed(rows);
    let filter = Filter::default();
    let (first, total, next) = page_of(&estate, &filter, 0);
    assert_eq!(
        (first.len(), total, next),
        (PAGE_LIMIT, 1201, Some(PAGE_LIMIT))
    );
    let (second, _, next_next) = page_of(&estate, &filter, PAGE_LIMIT);
    assert_eq!(next_next, Some(PAGE_LIMIT * 2));
    let (last, next_total, after_next) = page_of(&estate, &filter, PAGE_LIMIT * 2);
    assert_eq!((last.len(), next_total, after_next), (201, 1201, None));
    let seen: Vec<_> = first
        .iter()
        .chain(&second)
        .chain(&last)
        .map(|row| row.id.as_str())
        .collect();
    let expected: Vec<_> = estate.rows.iter().map(|row| row.id.as_str()).collect();
    assert_eq!(seen, expected);
}

fn test_catalog() -> Result<Catalog<'static>, inventory_core::catalog::CatalogError> {
    Catalog::borrow(include_bytes!("../../../../../catalog/aws-api.catalog"))
}

fn encode_fields(fields: impl IntoIterator<Item = (&'static str, Value)>) -> TestResult<Vec<u8>> {
    let inner_fields = fields
        .into_iter()
        .map(|(name, value)| (Key::Name(name.to_owned()), value))
        .collect();
    Record::encode(&Value::Map(inner_fields))
        .map(Record::into_bytes)
        .map_err(Into::into)
}

fn stored<'a>(kind: &'a str, id: &'a str, record: &'a [u8]) -> Stored<'a> {
    Stored {
        account: "111111111111",
        region: "us-east-1",
        kind,
        id,
        record,
    }
}

#[test]
fn given_conflicting_vpc_defaults_when_the_cache_classifies_the_scope_then_no_input_order_authorizes_it()
-> TestResult {
    let catalog = test_catalog()?;
    let default_vpc = encode_fields([
        ("VpcId", Value::Text("vpc-1".to_owned())),
        ("IsDefault", Value::Bool(true)),
    ])?;
    let owner_vpc = encode_fields([
        ("VpcId", Value::Text("vpc-1".to_owned())),
        ("IsDefault", Value::Bool(false)),
    ])?;
    let route_table = encode_fields([
        ("VpcId", Value::Text("vpc-1".to_owned())),
        (
            "Associations",
            Value::List(vec![Value::Map(BTreeMap::from([(
                Key::Name("Main".to_owned()),
                Value::Bool(false),
            )]))]),
        ),
    ])?;
    let default_record = stored("AWS::EC2::VPC", "vpc-default", &default_vpc);
    let owner_record = stored("AWS::EC2::VPC", "vpc-owner", &owner_vpc);
    let table = stored("AWS::EC2::RouteTable", "route-table", &route_table);
    for rows in [
        &[default_record, owner_record, table][..],
        &[owner_record, default_record, table][..],
    ] {
        let cache = classify_stored(rows, catalog)?;
        assert_eq!(
            (cache.excluded, cache.unclassified, cache.unreadable),
            (0, 3, 0)
        );
        assert!(cache.keys.is_empty());
        assert_eq!(cache.records.len(), 3);
        for row in cache.records.iter() {
            assert_eq!(row.disposition, EstateDisposition::Unknown);
            assert_eq!(row.reason, EstateReason::AmbiguousVpcEvidence);
            assert_eq!(
                (row.account.as_str(), row.region.as_str()),
                ("111111111111", "us-east-1")
            );
            assert_eq!(row.evidence.sources.len(), 2);
        }
    }
    let recovered = classify_stored(&[owner_record, table], catalog)?;
    assert_eq!(
        (
            recovered.excluded,
            recovered.unclassified,
            recovered.unreadable
        ),
        (0, 0, 0)
    );
    assert_eq!(recovered.keys.len(), 2);
    let route = recovered
        .records
        .iter()
        .find(|row| row.kind == "AWS::EC2::RouteTable")
        .ok_or("missing route table")?;
    assert_eq!(route.disposition, EstateDisposition::Deployed);
    assert_eq!(route.reason, EstateReason::OwnerCreated);
    assert_eq!(route.evidence.sources.len(), 1);
    Ok(())
}

#[test]
fn given_incomplete_and_unresolved_route_associations_when_classified_then_reasons_survive()
-> TestResult {
    let catalog = test_catalog()?;
    let owned_vpc = encode_fields([
        ("VpcId", Value::Text("vpc-1".to_owned())),
        ("IsDefault", Value::Bool(false)),
    ])?;
    let incomplete = encode_fields([
        ("VpcId", Value::Text("vpc-1".to_owned())),
        (
            "Associations",
            Value::List(vec![Value::Map(BTreeMap::new())]),
        ),
    ])?;
    let unresolved_fields = Value::Map(BTreeMap::from([(
        Key::Field(FieldId::new(65_534)?),
        Value::Bool(false),
    )]));
    let unresolved = encode_fields([
        ("VpcId", Value::Text("vpc-1".to_owned())),
        ("Associations", Value::List(vec![unresolved_fields])),
    ])?;
    let rows = [
        stored("AWS::EC2::VPC", "vpc-1", &owned_vpc),
        stored("AWS::EC2::RouteTable", "incomplete", &incomplete),
        stored("AWS::EC2::RouteTable", "unresolved", &unresolved),
    ];
    let cache = classify_stored(&rows, catalog)?;
    assert_eq!(
        (
            cache.keys.len(),
            cache.excluded,
            cache.unclassified,
            cache.unreadable
        ),
        (1, 0, 1, 1)
    );
    let next_incomplete = cache
        .records
        .iter()
        .find(|row| row.id == "incomplete")
        .ok_or("missing incomplete outcome")?;
    assert_eq!(next_incomplete.disposition, EstateDisposition::Unknown);
    assert_eq!(next_incomplete.reason, EstateReason::IncompleteResource);
    assert_eq!(next_incomplete.evidence.sources.len(), 1);
    let next_unresolved = cache
        .records
        .iter()
        .find(|row| row.id == "unresolved")
        .ok_or("missing unresolved outcome")?;
    assert_eq!(next_unresolved.disposition, EstateDisposition::Unreadable);
    assert_eq!(next_unresolved.reason, EstateReason::UnresolvedField);
    assert_eq!(next_unresolved.evidence.sources.len(), 1);
    Ok(())
}

fn classify_stored(rows: &[Stored<'_>], catalog: Catalog<'_>) -> TestResult<Deployed> {
    let mut classifier = EstateClassifier::default();
    for row in rows.iter().copied() {
        classifier.observe(row, catalog)?;
    }
    let inputs = rows
        .iter()
        .copied()
        .map(ClassificationInput::capture)
        .collect();
    let mut cache = Deployed::default();
    tokio::runtime::Builder::new_current_thread()
        .build()?
        .block_on(cache.classify_observed(
            classifier,
            catalog,
            inputs,
            &HashSet::new(),
            &HashSet::new(),
        ))?;
    Ok(cache)
}

#[tokio::test]
async fn changed_buffered_input_is_rejected_before_any_rows_are_classified() -> TestResult {
    let catalog = test_catalog()?;
    let original = encode_fields([("IsDefault", Value::Bool(false))])?;
    let changed = encode_fields([("IsDefault", Value::Bool(true))])?;
    let first = stored("AWS::EC2::VPC", "vpc-1", &original);
    let second = stored("AWS::EC2::VPC", "vpc-2", &original);
    let mut classifier = EstateClassifier::default();
    classifier.observe(first, catalog)?;
    classifier.observe(second, catalog)?;
    let inputs = vec![
        ClassificationInput::capture(first),
        ClassificationInput::capture(Stored {
            record: &changed,
            ..second
        }),
    ];
    let mut pass = Deployed::default();
    let result = pass
        .classify_observed(
            classifier,
            catalog,
            inputs,
            &HashSet::new(),
            &HashSet::new(),
        )
        .await;
    assert!(result.is_err());
    assert!(pass.records.is_empty());
    assert!(pass.keys.is_empty());
    Ok(())
}

#[test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
fn given_another_revision_when_checked_then_the_pass_is_stale() -> TestResult {
    supervised_async(|| async {
        let fixture = Fixture::new().await?;
        let mut snapshot = snapshot_of(&fixture).await?;
        let revision = snapshot.cache_generation().await?;
        let current = Deployed {
            generation: revision.clone(),
            ..Deployed::default()
        };
        assert!(!current.is_stale(&revision));
        assert!(current.is_stale(&None));
        assert!(Deployed::default().is_stale(&revision));
        let mut resolved_snapshot = snapshot_of(&fixture).await?;
        let mut again = resolved_snapshot.cache_generation().await?;
        if again == revision {
            fixture
                .commit("seed", ACCOUNT, REGION, &[("shared", "root")], &[], 1)
                .await?;
            let mut cached_snapshot = snapshot_of(&fixture).await?;
            again = cached_snapshot.cache_generation().await?;
        }
        assert!(current.is_stale(&again));
        drop(fixture.finish().await);
        Ok(())
    })
}

fn drawn_row(id: &str) -> Row {
    let mut row = row("111111111111", "us-east-1", "AWS::EC2::VPC", id, id);
    row.key = graph_node_key(&vpc(id)).map_or_else(|_| String::new(), |key| key);
    row
}

fn vpc(id: &str) -> GraphNode {
    GraphNode {
        account: "111111111111".to_owned(),
        region: "us-east-1".to_owned(),
        kind: "AWS::EC2::VPC".to_owned(),
        id: id.to_owned(),
    }
}

#[test]
fn preserve_each_directed_relationship_once_and_keep_the_first_provenance() {
    let a = vpc("vpc-a");
    let b = vpc("vpc-b");
    let mut edges = Vec::new();
    let drawn = [drawn_row("vpc-a"), drawn_row("vpc-b")];
    let mut connections = Connections::new(&drawn, &mut edges);
    assert!(connections.record(&a, &b, "peered", "reviewed-rule"));
    assert!(connections.record(&b, &a, "IN", CONTAINMENT_PROVENANCE));
    assert!(connections.record(&a, &b, "peered", "model"));
    assert!(connections.record(&b, &a, "peered", "model"));
    assert!(connections.record(&a, &b, "attached", "model"));
    assert!(!connections.truncated);
    assert!(connections.error.is_none());
    drop(connections);
    assert_eq!(
        edges
            .iter()
            .map(|edge| edge.label.as_str())
            .collect::<Vec<_>>(),
        ["peered", "IN", "peered", "attached"]
    );
    let directions: Vec<_> = edges
        .iter()
        .map(|edge| (edge.from.as_str(), edge.to.as_str()))
        .collect();
    if let [forward, reverse, peer_reverse, attached] = directions.as_slice() {
        assert_eq!(*forward, (reverse.1, reverse.0));
        assert_eq!(reverse, peer_reverse);
        assert_eq!(forward, attached);
    }
    if let Some(edge) = edges.first() {
        assert_eq!(
            (edge.from.as_str(), edge.to.as_str()),
            (
                graph_node_key(&a)
                    .map_or_else(|_| String::new(), |key| key)
                    .as_str(),
                graph_node_key(&b)
                    .map_or_else(|_| String::new(), |key| key)
                    .as_str()
            )
        );
        assert_eq!(
            (edge.label.as_str(), edge.provenance.as_str()),
            ("peered", "reviewed-rule")
        );
    }
}

#[test]
fn given_a_self_link_or_an_undrawn_endpoint_when_recording_then_nothing_is_drawn() {
    let a = vpc("vpc-a");
    let b = vpc("vpc-b");
    let mut edges = Vec::new();
    let drawn = [drawn_row("vpc-a")];
    let mut connections = Connections::new(&drawn, &mut edges);
    assert!(connections.record(&a, &a, "IN", CONTAINMENT_PROVENANCE));
    assert!(connections.record(&a, &b, "uses", "reviewed-rule"));
    assert!(connections.error.is_none());
    drop(connections);
    assert!(edges.is_empty());
}

#[test]
fn given_more_than_a_page_of_deployed_rows_when_building_the_estate_then_only_the_first_page_is_drawn()
 {
    let rows = (0..MAX_ESTATE_NODES.saturating_add(1))
        .map(|index| drawn_row(&format!("vpc-{index}")))
        .collect::<Vec<_>>();
    let mut edges = Vec::new();
    let mut connections = Connections::new(&rows, &mut edges);
    let first = rows.first().cloned().map_or_else(Row::default, |row| row);
    let capped = rows
        .get(MAX_ESTATE_NODES.saturating_sub(1))
        .cloned()
        .map_or_else(Row::default, |row| row);
    let beyond = rows.last().cloned().map_or_else(Row::default, |row| row);
    assert!(connections.record(&vpc("vpc-0"), &vpc("vpc-1"), "uses", "model"));
    assert!(connections.drawn.contains_key(&identity(&capped)));
    assert!(connections.drawn.contains_key(&identity(&first)));
    assert!(!connections.drawn.contains_key(&identity(&beyond)));
    assert_eq!(connections.drawn.len(), MAX_ESTATE_NODES);
    drop(connections);
    assert_eq!(edges.len(), 1);
}

fn identity(row: &Row) -> (&str, &str, &str, &str) {
    (&row.account, &row.region, &row.kind, &row.id)
}

#[test]
fn given_an_endpoint_without_a_valid_identity_when_recording_then_the_error_is_kept_and_nothing_is_drawn()
 {
    let mut broken = vpc("vpc-a");
    broken.account = "not-an-account".to_owned();
    let mut edges = Vec::new();
    let drawn = [drawn_row("vpc-a")];
    let mut connections = Connections::new(&drawn, &mut edges);
    assert!(!connections.record(&broken, &vpc("vpc-b"), "uses", "model"));
    assert!(connections.error.is_some());
    drop(connections);
    assert!(edges.is_empty());
}

fn mixed_rule(
    stored: inventory_deployment::Stored<'_>,
    _catalog: Catalog<'_>,
    _evidence: &Evidence,
) -> Result<Deployment, ClassifyError> {
    match stored.id {
        "default" => Ok(Deployment::Excluded),
        "thing" => Ok(Deployment::Unclassified),
        "broken" => Err(ClassifyError::Record(
            inventory_core::record::RecordError::NotMap,
        )),
        _ => Ok(Deployment::Deployed),
    }
}

async fn snapshot_of(fixture: &Fixture) -> TestResult<cmdb_view::DatabaseSnapshot> {
    Ok(cmdb_view::Database::open(fixture.url())
        .await?
        .snapshot()
        .await?)
}

#[test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
fn given_every_classification_when_classifying_then_deployed_excluded_unclassified_and_unreadable_are_counted()
-> TestResult {
    supervised_async(|| async {
        let fixture = Fixture::new().await?;
        fixture
            .commit(
                "seed",
                ACCOUNT,
                REGION,
                &[
                    ("shared", "root"),
                    ("default", "d"),
                    ("thing", "t"),
                    ("broken", "b"),
                ],
                &[],
                1,
            )
            .await?;
        let result = async {
            let mut snapshot = snapshot_of(&fixture).await?;
            let revision = snapshot.cache_generation().await?;
            let pass = Deployed::classify(&mut snapshot, mixed_rule, revision, &Default::default())
                .await?;
            assert_eq!(pass.keys.len(), 1);
            assert_eq!(
                (pass.excluded, pass.unclassified, pass.unreadable),
                (1, 1, 1)
            );
            assert!(pass.unavailable.is_none());
            Ok::<_, Box<dyn std::error::Error>>(())
        }
        .await;
        drop(fixture.finish().await);
        result
    })
}

#[test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
fn given_an_edge_to_an_excluded_record_when_building_the_estate_then_only_deployed_pairs_are_drawn()
-> TestResult {
    supervised_async(|| async {
        let fixture = Fixture::new().await?;
        fixture
            .commit(
                "seed",
                ACCOUNT,
                REGION,
                &[("shared", "root"), ("default", "d"), ("b", "neighbor")],
                &[
                    edge(
                        &fixture_node(ACCOUNT, REGION, KIND, "default"),
                        &root(),
                        "references",
                        "model",
                    ),
                    edge(
                        &fixture_node(ACCOUNT, REGION, KIND, "b"),
                        &root(),
                        "references",
                        "model",
                    ),
                ],
                1,
            )
            .await?;
        let result = async {
            let mut snapshot = snapshot_of(&fixture).await?;
            let revision = snapshot.cache_generation().await?;
            let mut pass =
                Deployed::classify(&mut snapshot, mixed_rule, revision, &Default::default())
                    .await?;
            let rows = pass.read_rows(&mut snapshot).await?;
            assert_eq!(
                rows.iter().map(|row| row.id.as_str()).collect::<Vec<_>>(),
                ["b", "shared"]
            );
            pass.replace_rows(rows);
            let (estate, error) = pass.estate(&mut snapshot, Default::default()).await;
            assert_eq!(error, None);
            assert_eq!(estate.excluded, 1);
            assert_eq!(estate.nodes.len(), 2);
            assert!(std::sync::Arc::ptr_eq(&estate.nodes, &pass.rows));
            assert_eq!(estate.edges.len(), 1);
            assert_eq!(
                estate.edges.first().map(|edge| edge.provenance.as_str()),
                Some("model")
            );
            assert!(!estate.edges_truncated);
            Ok::<_, Box<dyn std::error::Error>>(())
        }
        .await;
        drop(fixture.finish().await);
        result
    })
}

#[test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
fn given_an_unavailable_classification_when_building_the_estate_then_nothing_is_drawn_and_the_reason_is_returned()
-> TestResult {
    supervised_async(|| async {
        let fixture = Fixture::new().await?;
        fixture
            .commit("seed", ACCOUNT, REGION, &[("shared", "root")], &[], 1)
            .await?;
        let mut snapshot = snapshot_of(&fixture).await?;
        let revision = snapshot.cache_generation().await?;
        let mut pass = Deployed::classify(
            &mut snapshot,
            everything_deployed,
            revision,
            &Default::default(),
        )
        .await?;
        pass.unavailable = Some(NO_CATALOG);
        pass.replace_rows(vec![row(ACCOUNT, REGION, KIND, "shared", "root")]);
        let (estate, error) = pass.estate(&mut snapshot, Default::default()).await;
        assert_eq!(estate, Estate::default());
        assert_eq!(error.as_deref(), Some(NO_CATALOG));
        drop(fixture.finish().await);
        Ok(())
    })
}

#[test]
fn successive_tag_drills_intersect_and_can_be_undone_without_losing_the_scope() {
    let policy = |id| row(ACCOUNT, REGION, KIND, id, "policy");
    let resources = deployed(vec![
        tagged(tagged(policy("a"), "owner", "team"), "v=1", ""),
        tagged(policy("b"), "owner", "team"),
        tagged(policy("c"), "v=1", ""),
        tagged(tagged(policy("d"), "owner", "TEAM"), "v=1", ""),
        policy("unobserved"),
    ]);
    let mut filter = Filter {
        kind: Some(KIND.into()),
        ..Default::default()
    };
    filter.refine_tag(TagFilter {
        key: "owner".into(),
        value: None,
    });
    assert_eq!(ids(&resources, &filter), ["a", "b", "d"]);
    for (key, value) in [("owner", "team"), ("v=1", ""), ("owner", "team")] {
        filter.refine_tag(TagFilter {
            key: key.into(),
            value: Some(value.into()),
        });
    }
    assert_eq!(filter.tags().count(), 2);
    assert_eq!(ids(&resources, &filter), ["a"]);
    filter.remove_last_tag();
    assert_eq!(ids(&resources, &filter), ["a", "b"]);
    filter.remove_last_tag();
    assert_eq!(filter.tags().count(), 0);
    assert_eq!(filter.kind.as_deref(), Some(KIND));
}

#[test]
fn listed_iam_associations_agree_with_observed_roles_without_changing_other_parents() {
    assert_eq!(
        parent_relation("AWS::IAM::InstanceProfile", "AWS::IAM::Role"),
        "HAS_ROLE"
    );
    assert_eq!(
        parent_relation("AWS::IAM::RolePolicy", "AWS::IAM::Role"),
        "POLICY_OF"
    );
    assert_eq!(
        parent_relation("AWS::IAM::Role", "AWS::IAM::InstanceProfile"),
        "IN"
    );
    assert_eq!(
        parent_relation("AWS::IAM::RolePolicy", "AWS::IAM::User"),
        "IN"
    );
}

#[tokio::test]
async fn an_inactive_revision_leaves_both_deployment_views_and_remains_in_history() -> TestResult {
    use crate::data::RecordClass;
    let catalog = test_catalog()?;
    let task = "arn:aws:ecs:us-east-1:111111111111:task-definition/application:7";
    let next = "arn:aws:ecs:us-east-1:111111111111:task-definition/application:8";
    let record = encode_fields([("$", Value::Text(task.to_owned()))])?;
    let retained = encode_fields([("$", Value::Text(next.to_owned()))])?;
    let request = encode_fields([
        ("status", Value::Text("INACTIVE".to_owned())),
        ("sort", Value::Text("ASC".to_owned())),
    ])?;
    let old = stored(ecs::TASK_DEFINITION, task, &record);
    let current = stored(ecs::TASK_DEFINITION, next, &retained);
    let mut classifier = EstateClassifier::default();
    classifier.observe(old, catalog)?;
    classifier.observe(current, catalog)?;
    let mut candidate = ClassificationInput::capture(old);
    candidate.inactive = ecs::inactive_definition(old, catalog, &request, &record);
    let mut pass = Deployed::default();
    pass.classify_observed(
        classifier,
        catalog,
        vec![candidate, ClassificationInput::capture(current)],
        &HashSet::new(),
        &HashSet::new(),
    )
    .await?;
    assert_eq!(pass.excluded, 1);
    assert_eq!(pass.keys.len(), 1);
    assert_eq!(pass.keys.first().map(|k| k.id.as_str()), Some(next));
    for (class, expected) in [
        (RecordClass::Deployed, vec![next]),
        (RecordClass::WithoutBenchmarks, vec![next]),
        (RecordClass::Excluded, vec![task]),
        (RecordClass::All, vec![task, next]),
        (RecordClass::Deployed, vec![next]),
    ] {
        let actual = pass
            .records
            .iter()
            .filter(|r| class.includes(r.disposition, &r.id))
            .map(|r| r.id.as_str())
            .collect::<Vec<_>>();
        assert_eq!(actual, expected);
    }
    let historical = pass.records.first().ok_or("missing historical revision")?;
    assert_eq!(historical.reason, EstateReason::RuleExcluded);
    Ok(())
}

use super::*;
use crate::worker::PAGE_LIMIT;
use crate::worker::projection::graph_node_key;
use crate::worker::queries::page_of;
use crate::worker::tests::isolation::supervised_async;
use crate::worker::tests::real::fixtures::node as fixture_node;
use crate::worker::tests::real::fixtures::{
    ACCOUNT, Fixture, KIND, REGION, TestResult, edge, everything_deployed, root,
};
use inventory_core::record::RecordError;
use inventory_read::model::{ResourceTag, TagFilter};
use crate::worker::tests::isolation::supervised_async;
use crate::worker::tests::real::fixtures::node as fixture_node;
use crate::worker::tests::real::fixtures::{
    ACCOUNT, Fixture, KIND, REGION, TestResult, edge, everything_deployed, root,
};
use inventory_core::record::RecordError;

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
    let (second, _, next) = page_of(&estate, &filter, PAGE_LIMIT);
    assert_eq!(next, Some(PAGE_LIMIT * 2));
    let (last, total, next) = page_of(&estate, &filter, PAGE_LIMIT * 2);
    assert_eq!((last.len(), total, next), (201, 1201, None));
    let seen: Vec<_> = first
        .iter()
        .chain(&second)
        .chain(&last)
        .map(|row| row.id.as_str())
        .collect();
    let expected: Vec<_> = estate.rows.iter().map(|row| row.id.as_str()).collect();
    assert_eq!(seen, expected);
}

fn tallyed(result: Option<Deployment>, id: &str) -> Deployed {
    let mut pass = Deployed::default();
    let mut invalid = None;
    pass.tally(
        result,
        ["111111111111", "us-east-1", "AWS::EC2::VPC", id],
        &mut invalid,
    );
    assert_eq!(invalid, None);
    pass
}

#[test]
fn given_each_classification_when_tallied_then_deployed_excluded_and_unclassified_are_counted_apart()
 {
    let deployed = tallyed(Some(Deployment::Deployed), "vpc-1");
    assert_eq!(deployed.keys.len(), 1);
    assert_eq!(
        (
            deployed.excluded,
            deployed.unclassified,
            deployed.unreadable
        ),
        (0, 0, 0)
    );
    assert_eq!(tallyed(Some(Deployment::Excluded), "default").excluded, 1);
    assert_eq!(
        tallyed(Some(Deployment::Unclassified), "thing").unclassified,
        1
    );
}

#[test]
fn given_a_record_the_rule_cannot_read_when_tallied_then_it_is_unreadable_and_never_deployed() {
    let pass = tallyed(None, "vpc-1");
    assert!(pass.keys.is_empty());
    assert_eq!(pass.unreadable, 1);
    assert_eq!((pass.excluded, pass.unclassified), (0, 0));
}

#[test]
fn given_a_deployed_record_with_an_invalid_id_when_tallied_then_the_pass_is_rejected() {
    let mut pass = Deployed::default();
    let mut invalid = None;
    pass.tally(
        Some(Deployment::Deployed),
        ["111111111111", "us-east-1", "AWS::EC2::VPC", ""],
        &mut invalid,
    );
    assert!(invalid.is_some());
    assert!(pass.keys.is_empty());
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
        let mut snapshot = snapshot_of(&fixture).await?;
        let mut again = snapshot.cache_generation().await?;
        if again == revision {
            fixture
                .commit("seed", ACCOUNT, REGION, &[("shared", "root")], &[], 1)
                .await?;
            let mut snapshot = snapshot_of(&fixture).await?;
            again = snapshot.cache_generation().await?;
        }
        assert!(current.is_stale(&again));
        drop(fixture.finish().await);
        Ok(())
    })
}

fn drawn_row(id: &str) -> Row {
    let mut row = row("111111111111", "us-east-1", "AWS::EC2::VPC", id, id);
    row.key = graph_node_key(&vpc(id)).unwrap_or_default();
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
fn given_repeated_and_reversed_relationships_when_recording_then_each_pair_is_drawn_once_with_the_first_label()
 {
    let a = vpc("vpc-a");
    let b = vpc("vpc-b");
    let mut edges = Vec::new();
    let drawn = [drawn_row("vpc-a"), drawn_row("vpc-b")];
    let mut connections = Connections::new(&drawn, &mut edges);
    assert!(connections.record(&a, &b, "peered", "reviewed-rule"));
    assert!(connections.record(&b, &a, "IN", CONTAINMENT_PROVENANCE));
    assert!(connections.record(&a, &b, "peered", "model"));
    assert!(!connections.truncated);
    assert!(connections.error.is_none());
    drop(connections);
    assert_eq!(edges.len(), 1);
    if let Some(edge) = edges.first() {
        assert_eq!(
            (edge.from.as_str(), edge.to.as_str()),
            (
                graph_node_key(&a).unwrap_or_default().as_str(),
                graph_node_key(&b).unwrap_or_default().as_str()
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
    let first = rows.first().cloned().unwrap_or_default();
    let capped = rows
        .get(MAX_ESTATE_NODES.saturating_sub(1))
        .cloned()
        .unwrap_or_default();
    let beyond = rows.last().cloned().unwrap_or_default();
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
        "broken" => Err(ClassifyError::Record(RecordError::NotMap)),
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
            let pass = Deployed::classify(&mut snapshot, mixed_rule, revision).await?;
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
            let mut pass = Deployed::classify(&mut snapshot, mixed_rule, revision).await?;
            let rows = pass.read_rows(&mut snapshot).await?;
            assert_eq!(
                rows.iter().map(|row| row.id.as_str()).collect::<Vec<_>>(),
                ["b", "shared"]
            );
            pass.replace_rows(rows);
            let (estate, error) = pass.estate(&mut snapshot).await;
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
        let mut pass = Deployed::classify(&mut snapshot, everything_deployed, revision).await?;
        // Stand in for a pass whose catalog was missing: the rule's verdict is
        // unavailable, so rows read from the database must still not be shown.
        pass.unavailable = Some(NO_CATALOG);
        pass.replace_rows(vec![row(ACCOUNT, REGION, KIND, "shared", "root")]);
        let (estate, error) = pass.estate(&mut snapshot).await;
        assert_eq!(estate, Estate::default());
        assert_eq!(error.as_deref(), Some(NO_CATALOG));
        drop(fixture.finish().await);
        Ok(())
    })
}

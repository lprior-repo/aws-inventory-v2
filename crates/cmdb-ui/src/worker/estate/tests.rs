use super::*;
use crate::worker::PAGE_LIMIT;
use crate::worker::queries::page_of;
use inventory_read::model::{ResourceTag, TagFilter};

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
    Deployed {
        rows,
        ..Deployed::default()
    }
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
    // The text spans fields as `name id kind`, like the stored-row search.
    assert_eq!(ids(&estate, &query("vpc vpc-1 aws::ec2")), ["vpc-1"]);
    assert_eq!(ids(&estate, &query("logs AWS::S3")), ["logs"]);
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

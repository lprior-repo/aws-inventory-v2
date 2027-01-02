#![allow(
    clippy::panic_in_result_fn,
    reason = "tests assert, then propagate decode errors with `?`"
)]

use super::*;
use inventory_core::record::{Key, Record, Value};
use std::collections::BTreeMap;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

const ACCOUNT: &str = "000000000000";
const REGION: &str = "us-east-1";

#[derive(Default, Debug, PartialEq, Eq)]
struct Counts {
    deployed: u64,
    excluded: u64,
    unclassified: u64,
    unclassified_kinds: BTreeMap<String, u64>,
}

fn map(entries: Vec<(&str, Value)>) -> Value {
    Value::Map(
        entries
            .into_iter()
            .map(|(name, value)| (Key::Name(name.to_owned()), value))
            .collect(),
    )
}

fn text_value(value: &str) -> Value {
    Value::Text(value.to_owned())
}

fn run<'a>(rows: &[(&'a str, &'a str, Value)]) -> Result<(Counts, Vec<Option<&'a str>>)> {
    let scoped = rows
        .iter()
        .map(|(kind, id, value)| (ACCOUNT, REGION, *kind, *id, value.clone()))
        .collect::<Vec<_>>();
    run_in(&scoped)
}

fn run_in<'a>(
    rows: &[(&'a str, &'a str, &'a str, &'a str, Value)],
) -> Result<(Counts, Vec<Option<&'a str>>)> {
    let catalog = Catalog::open(include_bytes!("../../../catalog/aws-api.catalog"))?;
    let records = rows
        .iter()
        .map(|(.., value)| Record::encode(value))
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let stored = rows
        .iter()
        .zip(&records)
        .map(|((account, region, kind, id, _), record)| Stored {
            account,
            region,
            kind,
            id,
            record: record.as_bytes(),
        })
        .collect::<Vec<_>>();
    let mut evidence = Evidence::default();
    for row in &stored {
        evidence.observe(*row, catalog)?;
    }
    let mut counts = Counts::default();
    let mut deployed = Vec::new();
    for (row, (_, _, kind, id, _)) in stored.iter().zip(rows) {
        match classify(*row, catalog, &evidence)? {
            Deployment::Deployed => {
                counts.deployed = counts.deployed.saturating_add(1);
                deployed.push(Some(*id));
            }
            Deployment::Excluded => counts.excluded = counts.excluded.saturating_add(1),
            Deployment::Unclassified => {
                counts.unclassified = counts.unclassified.saturating_add(1);
                let tally = counts
                    .unclassified_kinds
                    .entry((*kind).to_owned())
                    .or_default();
                *tally = tally.saturating_add(1);
            }
        }
    }
    Ok((counts, deployed))
}

fn stored<'a>(kind: &'a str, record: &'a [u8]) -> Stored<'a> {
    Stored {
        account: ACCOUNT,
        region: REGION,
        kind,
        id: "x",
        record,
    }
}

mod identity;
#[path = "tests/lambda_parent.rs"]
mod lambda_parent;
#[path = "tests/lambda_parent_deployed.rs"]
mod lambda_parent_deployed;
mod owned;
#[path = "tests/part1.rs"]
mod part1;
#[path = "tests/part2.rs"]
mod part2;
mod services;

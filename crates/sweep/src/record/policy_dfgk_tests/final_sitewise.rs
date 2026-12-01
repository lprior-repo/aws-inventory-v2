mod access_assertions;
mod arn_scope;
mod definitions;
mod fixture;
mod monitor;
mod twinmaker;
use crate::execution::page::cursor;

use fixture::{Scenario, TestResult, catalog, plan};
use serde_json::{Value as Json, json};

fn arn(service: &str, resource: &str) -> String {
    format!("arn:aws:{service}:us-east-1:123456789012:{resource}")
}

fn query<'a>(
    wire: &'a crate::sdk_test_support::CapturedRequest,
    name: &str,
) -> TestResult<&'a str> {
    wire.uri
        .query()
        .and_then(|query| {
            query.split('&').find_map(|entry| {
                let (key, value) = entry.split_once('=')?;
                (key == name).then_some(value)
            })
        })
        .ok_or_else(|| format!("SDK request omitted query parameter {name}").into())
}

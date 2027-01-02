use inventory_assessment::evidence::estate::{
    EstateDisposition, EstateReason, classify_estate_report,
};
use inventory_core::record::{Key, Record, Value};
use inventory_deployment::Stored;
use std::collections::BTreeMap;
use std::error::Error;

const CATALOG: &[u8] = include_bytes!("../../../catalog/aws-api.catalog");
const ACCOUNT: &str = "000000000000";
const REGION: &str = "us-east-1";

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

fn encode_map(entries: impl IntoIterator<Item = (&'static str, Value)>) -> TestResult<Vec<u8>> {
    let value = Value::Map(
        entries
            .into_iter()
            .map(|(name, value)| (Key::Name(name.to_owned()), value))
            .collect::<BTreeMap<_, _>>(),
    );
    Ok(Record::encode(&value)?.into_bytes())
}

fn stored<'a>(kind: &'a str, id: &'a str, record: &'a [u8]) -> Stored<'a> {
    Stored {
        account: ACCOUNT,
        region: REGION,
        kind,
        id,
        record,
    }
}

fn version_bytes() -> TestResult<Vec<u8>> {
    encode_map([
        ("FunctionName", Value::Text("fn-one".to_owned())),
        ("Version", Value::Text("1".to_owned())),
    ])
}

fn function_bytes() -> TestResult<Vec<u8>> {
    encode_map([("FunctionName", Value::Text("fn-one".to_owned()))])
}

#[test]
fn version_with_parent_function_is_deployed_in_estate_report() -> TestResult {
    let version = version_bytes()?;
    let function = function_bytes()?;
    let report = classify_estate_report(
        &[
            stored("AWS::Lambda::Version", "fn-one:1", &version),
            stored("AWS::Lambda::Function", "fn-one", &function),
        ],
        CATALOG,
    )?;
    assert_eq!(report.counts.deployed(), 2);
    assert!(report
        .records
        .iter()
        .all(|record| record.disposition == EstateDisposition::Deployed));
    Ok(())
}

#[test]
fn version_without_parent_function_is_missing_function_evidence() -> TestResult {
    let version = version_bytes()?;
    let report = classify_estate_report(
        &[stored("AWS::Lambda::Version", "fn-one:1", &version)],
        CATALOG,
    )?;
    assert_eq!(report.counts.deployed(), 0);
    assert_eq!(report.counts.unknown(), 1);
    let record = report.records.first().ok_or("missing version record")?;
    assert_eq!(record.disposition, EstateDisposition::Unknown);
    assert_eq!(record.reason, EstateReason::MissingFunctionEvidence);
    Ok(())
}

#[test]
fn alias_without_parent_function_is_missing_function_evidence() -> TestResult {
    let alias_arn = "arn:aws:lambda:us-east-1:000000000000:function:fn-one:live";
    let alias = encode_map([
        ("AliasArn", Value::Text(alias_arn.to_owned())),
        ("Name", Value::Text("live".to_owned())),
    ])?;
    let report = classify_estate_report(
        &[stored("AWS::Lambda::Alias", alias_arn, &alias)],
        CATALOG,
    )?;
    assert_eq!(report.counts.deployed(), 0);
    let record = report.records.first().ok_or("missing alias record")?;
    assert_eq!(record.disposition, EstateDisposition::Unknown);
    assert_eq!(record.reason, EstateReason::MissingFunctionEvidence);
    Ok(())
}

#[test]
fn alias_with_parent_function_is_deployed_in_estate_report() -> TestResult {
    let alias_arn = "arn:aws:lambda:us-east-1:000000000000:function:fn-one:live";
    let alias = encode_map([
        ("AliasArn", Value::Text(alias_arn.to_owned())),
        ("Name", Value::Text("live".to_owned())),
    ])?;
    let function = function_bytes()?;
    let report = classify_estate_report(
        &[
            stored("AWS::Lambda::Alias", alias_arn, &alias),
            stored("AWS::Lambda::Function", "fn-one", &function),
        ],
        CATALOG,
    )?;
    assert_eq!(report.counts.deployed(), 2);
    Ok(())
}

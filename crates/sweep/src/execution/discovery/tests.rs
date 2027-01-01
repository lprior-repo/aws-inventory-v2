use super::lease::trusted_url;
use super::*;
use std::collections::BTreeMap;
#[test]
fn service_discovery_never_accepts_url_authority_injection() {
    let suffix = ".timestream.us-east-1.amazonaws.com";
    assert!(trusted_url("ingest-cell1.timestream.us-east-1.amazonaws.com", suffix).is_ok());
    for address in [
        "http://ingest-cell1.timestream.us-east-1.amazonaws.com",
        "ingest-cell1.timestream.us-east-1.amazonaws.com.evil.test",
        "127.0.0.1",
        "Ingest-cell1.timestream.us-east-1.amazonaws.com",
        "ingest-celL.timestream.us-east-1.amazonaws.com",
        "-ingest.timestream.us-east-1.amazonaws.com",
        "ingest-.timestream.us-east-1.amazonaws.com",
        "user@ingest-cell1.timestream.us-east-1.amazonaws.com",
        "ingest-cell1.timestream.us-east-1.amazonaws.com:443",
        "ingest-cell1.timestream.us-west-2.amazonaws.com",
    ] {
        assert!(trusted_url(address, suffix).is_err(), "{address}");
    }
}
#[test]
fn endpoint_leases_require_bounded_count_ttl_and_every_trusted_address()
-> Result<(), Box<dyn std::error::Error>> {
    use inventory_core::record::{FieldId, Key, Value};
    let endpoints = FieldId::new(1)?;
    let address = FieldId::new(2)?;
    let minutes = FieldId::new(3)?;
    let suffix = ".timestream.us-east-1.amazonaws.com";
    let item = |host: &str, ttl| {
        Value::Map(BTreeMap::from([
            (Key::Field(address), Value::Text(host.to_owned())),
            (Key::Field(minutes), Value::Int(ttl)),
        ]))
    };
    let response = |items| {
        Record::encode(&Value::Map(BTreeMap::from([(
            Key::Field(endpoints),
            Value::List(items),
        )])))
    };
    let valid = "ingest-cell1.timestream.us-east-1.amazonaws.com";
    let record = response(vec![item(valid, 60)])?;
    assert_eq!(
        lease(&record, &[endpoints], &[address], &[minutes], suffix)?,
        (format!("https://{valid}"), Duration::from_secs(3600))
    );
    for ttl in [-1, 0, 1441, i64::MAX] {
        let resolved_record = response(vec![item(valid, ttl)])?;
        assert!(
            lease(
                &resolved_record,
                &[endpoints],
                &[address],
                &[minutes],
                suffix
            )
            .is_err()
        );
    }
    for count in [0, 17] {
        let collected_record = response((0..count).map(|_| item(valid, 60)).collect())?;
        assert!(
            lease(
                &collected_record,
                &[endpoints],
                &[address],
                &[minutes],
                suffix
            )
            .is_err()
        );
    }
    let resolved_record = response(vec![item(valid, 60), item("evil.example", 60)])?;
    assert!(
        lease(
            &resolved_record,
            &[endpoints],
            &[address],
            &[minutes],
            suffix
        )
        .is_err()
    );
    Ok(())
}

use super::super::{OfferListError, Partition, Region, ingest_offer_file};
use serde_json::json;

fn same_instant_offer(late_unit: &str) -> Result<Vec<u8>, serde_json::Error> {
    let term = |code: &str, unit: &str, amount: &str| {
        let dimension = format!("S.{code}.hourly");
        json!({
            "sku": "S", "offerTermCode": code, "effectiveDate": "2026-02-01T12:00:00Z",
            "termAttributes": {},
            "priceDimensions": {
                (dimension.clone()): {
                    "rateCode": dimension, "description": "Hourly", "unit": unit,
                    "beginRange": "0", "endRange": "Inf", "appliesTo": [],
                    "pricePerUnit": {"USD": amount}
                }
            }
        })
    };
    serde_json::to_vec(&json!({
        "formatVersion": "v1.0", "publicationDate": "2026-03-01T00:00:00Z",
        "products": {"S": {"sku": "S", "attributes": {"regionCode": "us-east-1"}}},
        "terms": {"OnDemand": {"S": {
            "S.A": term("A", "Hrs", "0.11"),
            "S.B": term("B", late_unit, "0.22")
        }}}
    }))
}

#[test]
fn hourly_aliases_at_the_same_instant_are_duplicates_in_both_regions()
-> Result<(), Box<dyn std::error::Error>> {
    let source = same_instant_offer("Hours")?;
    for region in ["us-east-1", "us-east-2"] {
        assert_eq!(
            ingest_offer_file(Partition::Aws, Region::parse(region)?, &source),
            Err(OfferListError::DuplicateRate),
        );
    }
    Ok(())
}

#[test]
fn unknown_unit_is_not_treated_as_an_hourly_alias() -> Result<(), Box<dyn std::error::Error>> {
    let source = same_instant_offer("fortnights")?;
    let index = ingest_offer_file(Partition::Aws, Region::parse("us-east-1")?, &source)?;
    let sku = index
        .sku("S", &[("regionCode", "us-east-1")])
        .ok_or("missing SKU")?;
    let mut rows = sku.rates().iter();
    let hourly = rows.next().ok_or("missing hourly rate")?;
    let unknown = rows.next().ok_or("missing unknown unit")?;
    assert_eq!(hourly.unit(), "Hrs");
    assert!(hourly.as_rate().is_some());
    assert_eq!(hourly.effective_interval().ends_at(), None);
    assert_eq!(unknown.unit(), "fortnights");
    assert!(unknown.as_rate().is_none());
    assert_eq!(unknown.effective_interval().ends_at(), None);
    assert!(rows.next().is_none());
    Ok(())
}

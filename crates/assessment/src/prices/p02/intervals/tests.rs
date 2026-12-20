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
    for late_unit in ["Hours", "hours"] {
        let source = same_instant_offer(late_unit)?;
        for region in ["us-east-1", "us-east-2"] {
            assert_eq!(
                ingest_offer_file(Partition::Aws, Region::parse(region)?, &source),
                Err(OfferListError::DuplicateRate),
            );
        }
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
#[test]
fn mixed_hour_spellings_cut_over_one_family_and_unknown_units_stay_separate()
-> Result<(), Box<dyn std::error::Error>> {
    let term = |code: &str, date: &str, unit: &str| {
        let dimension = format!("S.{code}.hourly");
        json!({
            "sku": "S", "offerTermCode": code, "effectiveDate": date,
            "termAttributes": {},
            "priceDimensions": {
                (dimension.clone()): {
                    "rateCode": dimension, "description": "Hourly", "unit": unit,
                    "beginRange": "0", "endRange": "Inf", "appliesTo": [],
                    "pricePerUnit": {"USD": "0.11"}
                }
            }
        })
    };
    let source = serde_json::to_vec(&json!({
        "formatVersion": "v1.0", "publicationDate": "2026-05-01T00:00:00Z",
        "products": {"S": {"sku": "S", "attributes": {"regionCode": "us-east-1"}}},
        "terms": {"OnDemand": {"S": {
            "S.A": term("A", "2026-01-01T00:00:00Z", "Hrs"),
            "S.B": term("B", "2026-02-01T00:00:00Z", "hours"),
            "S.C": term("C", "2026-03-01T00:00:00Z", "Hours"),
            "S.D": term("D", "2026-04-01T00:00:00Z", "fortnights")
        }}}
    }))?;
    let index = ingest_offer_file(Partition::Aws, Region::parse("us-east-1")?, &source)?;
    assert_eq!(index.rate_count(), 4);
    let sku = index
        .sku("S", &[("regionCode", "us-east-1")])
        .ok_or("missing SKU")?;
    let rates = sku.rates();
    let a = rates
        .iter()
        .find(|rate| rate.offer_term_code() == "A")
        .ok_or("missing A")?;
    let b = rates
        .iter()
        .find(|rate| rate.offer_term_code() == "B")
        .ok_or("missing B")?;
    let c = rates
        .iter()
        .find(|rate| rate.offer_term_code() == "C")
        .ok_or("missing C")?;
    let d = rates
        .iter()
        .find(|rate| rate.offer_term_code() == "D")
        .ok_or("missing D")?;
    assert_eq!(a.unit(), "Hrs");
    assert_eq!(b.unit(), "hours");
    assert_eq!(c.unit(), "Hours");
    assert!(a.as_rate().is_some());
    assert!(b.as_rate().is_some());
    assert!(c.as_rate().is_some());
    assert_eq!(
        a.effective_interval().ends_at(),
        Some(b.effective_interval().starts_at()),
    );
    assert_eq!(
        b.effective_interval().ends_at(),
        Some(c.effective_interval().starts_at()),
    );
    assert_eq!(c.effective_interval().ends_at(), None);
    assert_eq!(d.unit(), "fortnights");
    assert!(d.as_rate().is_none());
    assert_eq!(d.effective_interval().ends_at(), None);
    Ok(())
}

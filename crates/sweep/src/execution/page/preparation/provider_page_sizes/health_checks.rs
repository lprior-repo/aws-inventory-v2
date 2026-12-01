use super::*;
use inventory_core::record::{Record, ValueRef};
use std::fmt::Write;

const CHECKS: usize = 101;
const MAX_PAGE: usize = 50;

#[test]
fn larger_route53_health_check_pages_keep_rich_rows_and_resume_markers() -> TestResult {
    let compiled = consumer_fixture::compile("route-53", "2013-04-01", &["ListHealthChecks"])?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    let plan = catalog
        .lookup("route-53", "ListHealthChecks")
        .ok_or("missing health check plan")?;
    let (baseline, baseline_calls) = harvest_route53(plan, Some(5), CHECKS, response)?;
    let (optimized, optimized_calls) = harvest_route53(plan, None, CHECKS, response)?;
    assert_eq!(optimized.len(), CHECKS);
    assert_eq!(optimized, baseline);
    assert_preserved_children(&optimized, &compiled.fields)?;
    assert_eq!((baseline_calls, optimized_calls), (21, 3));
    Ok(())
}

fn assert_preserved_children(
    rows: &[Record],
    fields: &catalog_tool::smithy::Registry,
) -> TestResult {
    let config = fields
        .id("HealthCheckConfig")
        .ok_or("config field absent")?;
    let children = fields
        .id("ChildHealthChecks")
        .ok_or("children field absent")?;
    for row in rows {
        let Some(ValueRef::Map(value)) = row.root().get_field(config)? else {
            return Err("health check config missing".into());
        };
        let Some(ValueRef::List(values)) = value.get_field(children)? else {
            return Err("child health checks missing".into());
        };
        assert_eq!(values.count()?, 256);
    }
    Ok(())
}

fn response(query: &str, start: usize) -> TestResult<String> {
    let fields: std::collections::BTreeMap<_, _> = query
        .split('&')
        .map(|field| field.split_once('=').ok_or("invalid fixture query"))
        .collect::<Result<_, _>>()?;
    let size: usize = fields.get("maxitems").ok_or("missing maxitems")?.parse()?;
    let marker = (start != 0).then(|| start.to_string());
    assert_eq!(fields.get("marker").copied(), marker.as_deref());
    assert!((1..=MAX_PAGE).contains(&size));
    let end = start
        .checked_add(size)
        .ok_or("fixture page overflow")?
        .min(CHECKS);
    let mut xml = String::from(
        "<ListHealthChecksResponse xmlns='https://route53.amazonaws.com/doc/2013-04-01/'><HealthChecks>",
    );
    for id in start..end {
        write!(
            xml,
            "<HealthCheck><Id>fixture-{id}</Id><CallerReference>check-{id}</CallerReference><HealthCheckConfig><Type>CALCULATED</Type><HealthThreshold>128</HealthThreshold><ChildHealthChecks>"
        )?;
        for child in 0..256_u16 {
            write!(
                xml,
                "<ChildHealthCheck>{id:08}-0000-4000-8000-{child:012}</ChildHealthCheck>"
            )?;
        }
        write!(
            xml,
            "</ChildHealthChecks></HealthCheckConfig><HealthCheckVersion>{id}</HealthCheckVersion></HealthCheck>"
        )?;
    }
    let more = end < CHECKS;
    write!(
        xml,
        "</HealthChecks><IsTruncated>{more}</IsTruncated><MaxItems>{size}</MaxItems>"
    )?;
    if more {
        write!(xml, "<NextMarker>{end}</NextMarker>")?;
    }
    xml.push_str("</ListHealthChecksResponse>");
    assert!(xml.len() < 2 * 1024 * 1024);
    Ok(xml)
}

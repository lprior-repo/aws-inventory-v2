use super::*;
use std::fmt::Write;

const ZONES: usize = 101;
const NS: &str = "https://route53.amazonaws.com/doc/2013-04-01/";

#[test]
fn route_53_maximizes_hosted_zone_pages_without_changing_rows_or_cursors() -> TestResult {
    let compiled = consumer_fixture::compile("route-53", "2013-04-01", &["ListHostedZones"])?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    let plan = catalog
        .lookup("route-53", "ListHostedZones")
        .ok_or("missing hosted-zone plan")?;
    let (large, large_calls) = harvest_route53(plan, None, ZONES, simulate)?;
    let (small, small_calls) = harvest_route53(plan, Some(5), ZONES, simulate)?;
    assert_eq!(large.len(), ZONES);
    assert_eq!(large, small);
    assert_eq!((small_calls, large_calls), (21, 2));
    Ok(())
}

fn simulate(query: &str, start: usize) -> TestResult<String> {
    let query: std::collections::BTreeMap<_, _> = query
        .split('&')
        .map(|part| part.split_once('=').ok_or("invalid fixture query"))
        .collect::<Result<_, _>>()?;
    let size = query
        .get("maxitems")
        .ok_or("missing maxitems")?
        .parse::<usize>()?;
    let marker = (start != 0).then(|| start.to_string());
    assert_eq!(query.get("marker").copied(), marker.as_deref());
    assert!((1..=100).contains(&size));
    let end = start
        .checked_add(size)
        .ok_or("page size overflow")?
        .min(ZONES);
    let mut xml = format!("<ListHostedZonesResponse xmlns='{NS}'><HostedZones>");
    for id in start..end {
        write!(
            xml,
            "<HostedZone><Id>/hostedzone/Z{id}</Id><Name>zone{id}.example.test.</Name><CallerReference>fixture{id}</CallerReference><Config><PrivateZone>false</PrivateZone></Config></HostedZone>"
        )?;
    }
    let more = end < ZONES;
    write!(
        xml,
        "</HostedZones><IsTruncated>{more}</IsTruncated><MaxItems>{size}</MaxItems>"
    )?;
    if more {
        write!(xml, "<NextMarker>{end}</NextMarker>")?;
    }
    xml.push_str("</ListHostedZonesResponse>");
    Ok(xml)
}

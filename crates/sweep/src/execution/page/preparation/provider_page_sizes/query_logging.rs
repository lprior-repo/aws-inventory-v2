use super::*;
use std::fmt::Write;

const TOTAL: usize = 51;

#[test]
fn larger_query_logging_pages_keep_account_scope_and_exact_rows() -> TestResult {
    let op = "ListQueryLoggingConfigs";
    let compiled = consumer_fixture::compile("route-53", "2013-04-01", &[op])?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    let plan = catalog
        .lookup("route-53", op)
        .ok_or("logging plan missing")?;
    assert_eq!(first_request(plan)?.uri().query(), Some("maxresults=50"));
    let (old, old_calls) = harvest_route53(plan, Some(5), TOTAL, response)?;
    let (new, new_calls) = harvest_route53(plan, None, TOTAL, response)?;
    assert_eq!(new.len(), TOTAL);
    assert_eq!(new, old);
    assert_eq!((old_calls, new_calls), (11, 2));
    Ok(())
}

fn response(query: &str, start: usize) -> TestResult<String> {
    let fields: std::collections::BTreeMap<_, _> = query
        .split('&')
        .map(|part| part.split_once('=').ok_or("invalid fixture query"))
        .collect::<Result<_, _>>()?;
    let marker = (start != 0).then(|| start.to_string());
    assert_eq!(
        query.split('&').count(),
        if marker.is_some() { 2 } else { 1 }
    );
    assert_eq!(fields.get("nexttoken").copied(), marker.as_deref());
    let size = fields
        .get("maxresults")
        .ok_or("missing maxresults")?
        .parse::<usize>()?;
    assert!((1..=50).contains(&size));
    let end = start
        .checked_add(size)
        .ok_or("fixture page overflow")?
        .min(TOTAL);
    let mut xml = String::from(
        "<ListQueryLoggingConfigsResponse xmlns='https://route53.amazonaws.com/doc/2013-04-01/'><QueryLoggingConfigs>",
    );
    for id in start..end {
        write!(
            xml,
            "<QueryLoggingConfig><Id>fixture-{id}</Id><HostedZoneId>Z{id}</HostedZoneId><CloudWatchLogsLogGroupArn>arn:aws:logs:us-east-1:123456789012:log-group:fixture-{id}</CloudWatchLogsLogGroupArn></QueryLoggingConfig>"
        )?;
    }
    xml.push_str("</QueryLoggingConfigs>");
    if end < TOTAL {
        write!(xml, "<NextToken>{end}</NextToken>")?;
    }
    xml.push_str("</ListQueryLoggingConfigsResponse>");
    Ok(xml)
}

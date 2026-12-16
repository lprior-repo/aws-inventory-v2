use super::*;
use inventory_core::{catalog::runtime::PlanScope, record::Record};
use std::fmt::Write;

const TOTAL: usize = 51;

#[tokio::test]
async fn larger_query_logging_pages_keep_account_scope_and_exact_rows() -> TestResult {
    let op = "ListQueryLoggingConfigs";
    let compiled = consumer_fixture::compile("route-53", "2013-04-01", &[op])?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    let plan = catalog
        .lookup("route-53", op)
        .ok_or("logging plan missing")?;
    assert_eq!(plan.scope(), PlanScope::Account);
    assert_eq!(
        first_request(&catalog, plan).await?.uri.query(),
        Some("maxresults=50")
    );
    let (old, old_calls) = harvest(&catalog, plan, Some(5)).await?;
    let (new, new_calls) = harvest(&catalog, plan, None).await?;
    assert_eq!(new.len(), TOTAL);
    assert_eq!(new, old);
    assert_eq!((old_calls, new_calls), (11, 2));
    Ok(())
}

async fn harvest(
    catalog: &RuntimeCatalog<'_>,
    plan: &CallablePlan<'_>,
    cap: Option<u32>,
) -> TestResult<(Vec<Record>, usize)> {
    let base = input::root_bindings(plan, None, None)?;
    let mut cursor = cursor::Cursor::default();
    let mut rows = Vec::new();
    for calls in 1..=TOTAL {
        let wire = request_with_page_limit(catalog, plan, &cursor, cap).await?;
        let query = wire.uri.query().ok_or("missing query logging query")?;
        let body = response(query, rows.len())?;
        let fields = request_fields(&cursor, plan, cap)?;
        let request = input::merge_input(&base, &fields)?;
        let (page, captured) = crate::sdk_test_support::invoke_replay(
            catalog,
            plan,
            "us-east-1",
            &request,
            body.into_bytes(),
        )
        .await?;
        assert_eq!(captured.uri.query(), Some(query));
        rows.extend(crate::record::item_records(&page.record, plan.items())?);
        let Some(next) = cursor.next(plan.pagination(), &page.record, &page.headers, 200)? else {
            return Ok((rows, calls));
        };
        cursor = cursor::Cursor::decode(Some(next.cursor.as_bytes()))?;
    }
    Err("query logging fixture exceeded request bound".into())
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

use super::super::{chain, compare_sample, sharded};
use super::peer;
use std::error::Error;

type TestResult = Result<(), Box<dyn Error>>;

fn page(rows: &str, next: Option<&str>) -> String {
    let token = next
        .map(|value| format!("<nextToken>{value}</nextToken>"))
        .unwrap_or_default();
    format!(
        "<DescribeReplaceRootVolumeTasksResponse xmlns=\"http://ec2.amazonaws.com/doc/2016-11-15/\"><requestId>fixture</requestId><replaceRootVolumeTaskSet>{rows}</replaceRootVolumeTaskSet>{token}</DescribeReplaceRootVolumeTasksResponse>"
    )
}

const HISTORICAL: &str = "<item><replaceRootVolumeTaskId>replace-historical</replaceRootVolumeTaskId><instanceId>i-12345678</instanceId><taskState>succeeded</taskState><startTime>2025-01-02T03:04:05Z</startTime><completeTime>2025-01-02T03:05:06Z</completeTime><imageId>ami-historical</imageId><snapshotId>snap-historical</snapshotId><deleteReplacedRootVolume>false</deleteReplacedRootVolume></item>";
const MODERN: &str = "<item><replaceRootVolumeTaskId>replace-modern</replaceRootVolumeTaskId><instanceId>i-0abcdef0123456789</instanceId><taskState>pending</taskState><startTime>2026-02-03T04:05:06Z</startTime><imageId>ami-modern</imageId><snapshotId>snap-modern</snapshotId><deleteReplacedRootVolume>true</deleteReplacedRootVolume></item>";

#[tokio::test]
async fn two_shards_dispatch_concurrently_and_match_unfiltered_payloads() -> TestResult {
    let (api, mut peer) = peer::start().await?;

    let baseline = tokio::spawn({
        let api = api.clone();
        async move { chain(api, None, Some(50)).await }
    });
    let request = peer.next().await?;
    if !request
        .body
        .contains("Action=DescribeReplaceRootVolumeTasks")
    {
        return Err("unexpected baseline EC2 action".into());
    }
    request
        .respond(&page(&format!("{HISTORICAL}{MODERN}"), None))
        .await?;
    let baseline = peer::finish(baseline).await?;

    let candidate = tokio::spawn(async move { sharded(&api, 2).await });
    let first = peer.next().await?;
    let second = peer.next().await?;
    if !first.body.contains("Action=DescribeReplaceRootVolumeTasks")
        || !second
            .body
            .contains("Action=DescribeReplaceRootVolumeTasks")
        || first.body == second.body
        || !first.body.contains("Filter.1.Name=instance-id")
        || !second.body.contains("Filter.1.Name=instance-id")
    {
        return Err("two distinct filtered shard requests were not dispatched".into());
    }
    let first_is_zero = first.body.contains("i-00");
    let second_is_zero = second.body.contains("i-00");
    if first_is_zero == second_is_zero {
        return Err("shard requests did not cover distinct partitions".into());
    }
    let (zero, nonzero) = if first_is_zero {
        (first, second)
    } else {
        (second, first)
    };

    // Leave the historical shard blocked until its sibling has reached
    // the terminal page. A barrier between page numbers must fail this test.
    let filters = |body: &str| {
        body.split('&')
            .filter(|pair| pair.starts_with("Filter."))
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    let requested = filters(&zero.body);
    zero.respond(&page("", Some("empty-middle"))).await?;
    let middle = peer.next().await?;
    if !middle.body.contains("NextToken=empty-middle") || filters(&middle.body) != requested {
        return Err("empty shard page did not continue with its token".into());
    }
    middle.respond(&page(MODERN, Some("late-row-next"))).await?;
    let final_page = peer.next().await?;
    if !final_page.body.contains("NextToken=late-row-next")
        || filters(&final_page.body) != requested
    {
        return Err("late nonempty shard page did not continue".into());
    }
    final_page.respond(&page("", None)).await?;

    nonzero.respond(&page(HISTORICAL, None)).await?;
    let candidate = peer::finish(candidate).await?;
    if candidate.requests != 4 || candidate.chains != 2 {
        return Err("expected three modern pages and one historical page".into());
    }
    if candidate.empty_continuations != 1 {
        return Err(format!(
            "expected one empty continuation, got {}",
            candidate.empty_continuations
        )
        .into());
    }
    if candidate.rows.len() != 2
        || !candidate.rows.contains_key("replace-historical")
        || !candidate.rows.contains_key("replace-modern")
    {
        return Err("expected both historical and modern task rows".into());
    }
    if candidate
        .rows
        .get("replace-historical")
        .and_then(|row| row.instance_id())
        != Some("i-12345678")
        || candidate
            .rows
            .get("replace-modern")
            .and_then(|row| row.instance_id())
            != Some("i-0abcdef0123456789")
    {
        return Err("task instance IDs did not match the fixture".into());
    }
    if let Err(reason) = compare_sample(&baseline, &candidate, &baseline) {
        return Err(format!("sharded payload comparison failed: {reason}").into());
    }
    Ok(())
}

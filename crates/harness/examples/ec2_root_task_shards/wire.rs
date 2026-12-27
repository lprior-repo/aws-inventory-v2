use super::super::{
    Probe, chain, compare_sample, probe_chain, replay, replay_region, replay_verdict, sharded,
    token_walk, trace_chain,
};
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

#[tokio::test]
async fn trace_walk_is_unfiltered_sequential_and_reports_only_page_aggregates() -> TestResult {
    let (api, mut peer) = peer::start().await?;
    let job = tokio::spawn(async move {
        let mut pages = Vec::new();
        let mut record = |page, elapsed_us, rows, has_next| {
            pages.push((page, elapsed_us, rows, has_next));
        };
        let walk = trace_chain(api, Some(50), &mut record).await;
        (walk, pages)
    });

    let first = peer.next().await?;
    if !first.body.contains("Action=DescribeReplaceRootVolumeTasks")
        || !first.body.contains("MaxResults=50")
        || first.body.contains("Filter.")
        || first.body.contains("NextToken=")
    {
        return Err("trace first page was not an unfiltered size-50 request".into());
    }
    first.respond(&page("", Some("trace-token-a"))).await?;

    let second = peer.next().await?;
    if !second.body.contains("MaxResults=50")
        || second.body.contains("Filter.")
        || !second.body.contains("NextToken=trace-token-a")
    {
        return Err("trace did not request the next page sequentially".into());
    }
    second.respond(&page(MODERN, Some("trace-token-b"))).await?;

    let third = peer.next().await?;
    if !third.body.contains("MaxResults=50")
        || third.body.contains("Filter.")
        || !third.body.contains("NextToken=trace-token-b")
    {
        return Err("trace did not preserve the second continuation".into());
    }
    third.respond(&page("", None)).await?;

    let (walk, pages) = peer::finish(job).await?;
    if walk.rejection.is_some()
        || walk.requests != 3
        || walk.rows.len() != 1
        || pages.len() != 3
        || pages
            .iter()
            .map(|row| (row.0, row.2, row.3))
            .collect::<Vec<_>>()
            != [(1, 0, true), (2, 1, true), (3, 0, false)]
    {
        return Err("trace did not report the three page aggregates".into());
    }
    Ok(())
}

#[tokio::test]
async fn trace_walk_rejects_a_repeated_continuation() -> TestResult {
    let (api, mut peer) = peer::start().await?;
    let job = tokio::spawn(async move {
        let mut pages = Vec::new();
        let walk = trace_chain(api, Some(50), &mut |page, elapsed_us, rows, has_next| {
            pages.push((page, elapsed_us, rows, has_next));
        })
        .await;
        (walk, pages)
    });
    let first = peer.next().await?;
    if first.body.contains("Filter.") || !first.body.contains("MaxResults=50") {
        return Err("trace repeated-token first request was not unfiltered".into());
    }
    first.respond(&page("", Some("same-token"))).await?;
    let second = peer.next().await?;
    if !second.body.contains("NextToken=same-token") {
        return Err("trace did not send the first continuation".into());
    }
    second.respond(&page("", Some("same-token"))).await?;
    let (walk, pages) = peer::finish(job).await?;
    if walk.rejection.as_deref() != Some("repeated continuation token")
        || walk.requests != 2
        || pages.len() != 2
    {
        return Err("trace accepted a repeated continuation".into());
    }
    Ok(())
}

#[tokio::test]
async fn replay_sends_every_recorded_token_at_once_and_compares_each_page() -> TestResult {
    let (api, mut peer) = peer::start().await?;
    let walk = tokio::spawn({
        let api = api.clone();
        async move { token_walk(&api).await }
    });
    let first = peer.next().await?;
    if first.body.contains("NextToken=") || !first.body.contains("MaxResults=50") {
        return Err("walk did not start with an unfiltered size-50 request".into());
    }
    first.respond(&page("", Some("walk-a"))).await?;
    let second = peer.next().await?;
    if !second.body.contains("NextToken=walk-a") {
        return Err("walk did not follow the first continuation".into());
    }
    second.respond(&page(MODERN, Some("walk-b"))).await?;
    let third = peer.next().await?;
    if !third.body.contains("NextToken=walk-b") {
        return Err("walk did not follow the second continuation".into());
    }
    third.respond(&page("", None)).await?;
    let pages = std::sync::Arc::new(peer::finish(walk).await??);
    if pages.len() != 3 {
        return Err("walk did not record three pages".into());
    }

    for moved in [None, Some("walk-z")] {
        let job = tokio::spawn({
            let (api, pages) = (api.clone(), std::sync::Arc::clone(&pages));
            async move { replay(&api, &pages).await }
        });
        let mut waiting = Vec::new();
        for _ in 0..3 {
            waiting.push(peer.next().await?);
        }
        let mut tokens = Vec::new();
        for request in waiting {
            let (token, body) = if request.body.contains("NextToken=walk-a") {
                ("walk-a", page(MODERN, Some("walk-b")))
            } else if request.body.contains("NextToken=walk-b") {
                ("walk-b", page("", None))
            } else {
                ("", page("", Some(moved.unwrap_or("walk-a"))))
            };
            tokens.push(token);
            request.respond(&body).await?;
        }
        tokens.sort_unstable();
        if tokens != ["", "walk-a", "walk-b"] {
            return Err("replay did not request each recorded page once".into());
        }
        let sample = peer::finish(job).await?;
        if sample.rejection.is_some() || sample.same != moved.is_none() {
            return Err("replay comparison did not follow the returned continuation".into());
        }
    }
    Ok(())
}

#[tokio::test]
async fn replay_rejects_a_page_whose_modeled_payload_changed_under_the_same_task_id() -> TestResult
{
    let (api, mut peer) = peer::start().await?;
    let pending = "<item><replaceRootVolumeTaskId>replace-replay</replaceRootVolumeTaskId><instanceId>i-12345678</instanceId><taskState>pending</taskState><startTime>2025-01-02T03:04:05Z</startTime><imageId>ami-reviewed</imageId><snapshotId>snap-reviewed</snapshotId><deleteReplacedRootVolume>false</deleteReplacedRootVolume></item>";
    let succeeded = pending.replace(
        "<taskState>pending</taskState>",
        "<taskState>succeeded</taskState>",
    );
    let failed = pending.replace(
        "<taskState>pending</taskState>",
        "<taskState>failed</taskState>",
    );
    let walk = tokio::spawn({
        let api = api.clone();
        async move { token_walk(&api).await }
    });
    let first = peer.next().await?;
    if first.body.contains("NextToken=") {
        return Err("walk did not start without a continuation".into());
    }
    first.respond(&page(pending, Some("walk-a"))).await?;
    let second = peer.next().await?;
    if !second.body.contains("NextToken=walk-a") {
        return Err("walk did not follow the first continuation".into());
    }
    second.respond(&page(&succeeded, None)).await?;
    let pages = std::sync::Arc::new(peer::finish(walk).await??);
    if pages.len() != 2 {
        return Err("walk did not record two pages".into());
    }
    let job = tokio::spawn({
        let (api, pages) = (api.clone(), std::sync::Arc::clone(&pages));
        async move { replay(&api, &pages).await }
    });
    let mut waiting = Vec::new();
    for _ in 0..2 {
        waiting.push(peer.next().await?);
    }
    for request in waiting {
        let body = if request.body.contains("NextToken=walk-a") {
            page(&failed, None)
        } else {
            page(pending, Some("walk-a"))
        };
        request.respond(&body).await?;
    }
    let sample = peer::finish(job).await?;
    if sample.rejection.is_some() || sample.same {
        return Err("replay accepted a changed payload under identical task ids".into());
    }
    if replay_verdict(&pages, &pages, &sample, &sample).is_ok() {
        return Err("verdict accepted a drifted replay page".into());
    }
    Ok(())
}

#[tokio::test]
async fn token_walk_rejects_an_explicitly_empty_continuation() -> TestResult {
    let (api, mut peer) = peer::start().await?;
    let job = tokio::spawn({
        let api = api.clone();
        async move { token_walk(&api).await }
    });
    let first = peer.next().await?;
    first.respond(&page("", Some(""))).await?;
    let error = match peer::finish(job).await? {
        Ok(_) => return Err("walk accepted the empty continuation".into()),
        Err(reason) => reason,
    };
    if error != "empty continuation token" {
        return Err(format!("walk did not reject the empty continuation: {error}").into());
    }
    Ok(())
}

#[tokio::test]
async fn token_walk_rejects_a_page_row_without_a_task_id() -> TestResult {
    let (api, mut peer) = peer::start().await?;
    let job = tokio::spawn({
        let api = api.clone();
        async move { token_walk(&api).await }
    });
    let first = peer.next().await?;
    let no_id = "<item><instanceId>i-12345678</instanceId><taskState>pending</taskState><startTime>2025-01-02T03:04:05Z</startTime></item>";
    first.respond(&page(no_id, None)).await?;
    let error = match peer::finish(job).await? {
        Ok(_) => return Err("walk accepted the row without a task id".into()),
        Err(reason) => reason,
    };
    if error != "missing task id" {
        return Err(format!("walk did not reject the missing task id: {error}").into());
    }
    Ok(())
}

#[tokio::test]
async fn probe_chain_rejects_an_explicitly_empty_continuation_and_accepts_a_clean_end() -> TestResult
{
    for (next, expected) in [(Some(""), false), (None, true)] {
        let (api, mut peer) = peer::start().await?;
        let probe = Probe {
            label: "size:50".to_owned(),
            max_results: Some(50),
            filter: None,
            print_tokens: false,
        };
        let job = tokio::spawn({
            let api = api.clone();
            async move { probe_chain(&api, &probe, "fixture").await }
        });
        let first = peer.next().await?;
        if !first.body.contains("MaxResults=50") {
            return Err("probe did not request the configured size".into());
        }
        first.respond(&page(MODERN, next)).await?;
        if peer::finish(job).await? != expected {
            return Err(format!("probe result did not follow the continuation: {next:?}").into());
        }
    }
    Ok(())
}

#[tokio::test]
async fn region_is_parallel_only_when_both_walks_return_the_same_tokens() -> TestResult {
    for (stable, expected) in [(true, true), (false, false)] {
        let (api, mut peer) = peer::start().await?;
        let job =
            tokio::spawn(
                async move { replay_region("fixture", &api, std::time::Duration::ZERO).await },
            );
        let mut starts = 0_u8;
        for _ in 0..8 {
            let request = peer.next().await?;
            let body = if request.body.contains("NextToken=") {
                page("", None)
            } else {
                starts = starts.saturating_add(1);
                let token = if stable || starts != 2 {
                    "first"
                } else {
                    "second"
                };
                page("", Some(token))
            };
            request.respond(&body).await?;
        }
        if peer::finish(job).await? != expected {
            return Err("region verdict did not follow the token comparison".into());
        }
    }
    Ok(())
}

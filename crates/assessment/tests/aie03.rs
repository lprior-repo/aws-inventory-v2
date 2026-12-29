#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use std::time::Duration;

use inventory_assessment::evidence::e03::{
    BatchCompletion, EnrichmentRequest, PageQuery, PageQueryStatus, PageReader, QueryCompletion,
    ReadBatch, ReadBudget, ReadConsent, ReadNeed, RuleNeed, SourceFailure, SourcePage,
    SourceProvenance, StopReason, UnavailableReason, execute,
};
use tokio::time::Instant;
use tokio_util::sync::CancellationToken;

#[derive(Clone, Debug, PartialEq, Eq)]
struct Detail {
    value: &'static str,
}

struct FixtureReader {
    mode: FixtureMode,
    calls: usize,
}

#[derive(Clone, Copy)]
enum FixtureMode {
    Complete,
    EmptyComplete,
    Partial,
    Deny,
    TwoPages,
    DenyAfterFirst,
    RepeatedToken,
    MixedStatuses,
    MixedStatusesReversed,
}

impl PageReader<&'static str> for FixtureReader {
    type Value = Detail;

    async fn read_page(
        &mut self,
        needs: &[ReadNeed<&'static str>],
        next_token: Option<&str>,
        max_bytes: usize,
        _deadline: Instant,
        cancel: &CancellationToken,
    ) -> Result<SourcePage<Self::Value>, SourceFailure> {
        assert!(!cancel.is_cancelled());
        assert!(max_bytes >= 1);
        self.calls += 1;
        if matches!(self.mode, FixtureMode::Deny)
            || (matches!(self.mode, FixtureMode::DenyAfterFirst) && next_token.is_some())
        {
            return Err(SourceFailure::Denied);
        }
        let page = if next_token.is_some() { 1 } else { 0 };
        let mut queries: Vec<_> = needs
            .iter()
            .enumerate()
            .map(|(query_index, _)| {
                let status = match (self.mode, query_index) {
                    (FixtureMode::Partial, _)
                    | (FixtureMode::MixedStatuses | FixtureMode::MixedStatusesReversed, 0) => {
                        PageQueryStatus::Partial
                    }
                    (FixtureMode::MixedStatuses | FixtureMode::MixedStatusesReversed, 1) => {
                        PageQueryStatus::Throttled
                    }
                    (FixtureMode::MixedStatuses | FixtureMode::MixedStatusesReversed, 2) => {
                        PageQueryStatus::Denied
                    }
                    _ => PageQueryStatus::Complete,
                };
                PageQuery {
                    query_index,
                    status,
                    values: if matches!(self.mode, FixtureMode::EmptyComplete) {
                        Vec::new()
                    } else {
                        vec![Detail {
                            value: if query_index == 0 {
                                "metric-a"
                            } else {
                                "metric-b"
                            },
                        }]
                    },
                }
            })
            .collect();
        if matches!(self.mode, FixtureMode::MixedStatusesReversed) {
            queries.reverse();
        }
        Ok(SourcePage {
            queries,
            next_token: match self.mode {
                FixtureMode::TwoPages | FixtureMode::DenyAfterFirst if page == 0 => {
                    Some(String::from("cursor-1"))
                }
                FixtureMode::RepeatedToken => Some(String::from("cursor-loop")),
                _ => None,
            },
            response_bytes: 8,
            provenance: SourceProvenance {
                source_id: String::from("offline-fixture"),
                evidence_id: format!("fixture-page-{page}"),
                observed_at_ms: Some(1),
                scope_id: String::from("account-1:region-1"),
            },
        })
    }
}

fn budget(max_calls: usize, max_response_bytes: usize, cost_limit_micros: u64) -> ReadBudget {
    ReadBudget::new(
        Duration::from_secs(5),
        cost_limit_micros,
        max_calls,
        max_response_bytes,
    )
}

fn request(
    consent: ReadConsent,
    mode: FixtureMode,
    budget: ReadBudget,
) -> (FixtureReader, EnrichmentRequest<&'static str>) {
    let needs = vec![
        ReadNeed::new(
            "metric-a",
            vec![
                RuleNeed::new(String::from("rule-a")),
                RuleNeed::new(String::from("rule-b")),
            ],
        ),
        ReadNeed::new("metric-b", vec![RuleNeed::new(String::from("rule-a"))]),
    ];
    (
        FixtureReader { mode, calls: 0 },
        EnrichmentRequest::new(vec![ReadBatch::new(needs, 2)], consent, budget),
    )
}

#[tokio::test]
async fn one_detail_serves_two_rule_needs_and_paginates_with_source_provenance() {
    let (mut reader, request) = request(
        ReadConsent::Granted,
        FixtureMode::TwoPages,
        budget(2, 16, 4),
    );
    let report = execute(&mut reader, request, &CancellationToken::new()).await;
    assert_eq!(reader.calls, 2);
    assert_eq!(report.calls_made, 2);
    assert_eq!(report.cost_spent_micros, 4);
    assert_eq!(report.response_bytes, 16);
    assert_eq!(report.stop, None);
    let [batch] = report.batches.as_slice() else {
        panic!("expected one enrichment batch");
    };
    assert_eq!(batch.completion, BatchCompletion::Complete);
    assert_eq!(batch.queries[0].rule_needs.len(), 2);
    assert_eq!(batch.pages.len(), 2);
    assert_eq!(batch.pages[0].queries[0].values[0].value, "metric-a");
    assert_eq!(batch.pages[1].queries[0].values[0].value, "metric-a");
    assert_eq!(batch.pages[0].provenance.evidence_id, "fixture-page-0");
    assert_eq!(batch.pages[1].provenance.evidence_id, "fixture-page-1");
}

#[tokio::test]
async fn denial_after_success_does_not_publish_stale_or_fabricated_absence() {
    let (mut accepted_reader, accepted_request) =
        request(ReadConsent::Granted, FixtureMode::Complete, budget(1, 8, 2));
    let accepted = execute(
        &mut accepted_reader,
        accepted_request,
        &CancellationToken::new(),
    )
    .await;
    assert_eq!(accepted.batches[0].completion, BatchCompletion::Complete);

    let (mut denied_reader, denied_request) =
        request(ReadConsent::Granted, FixtureMode::Deny, budget(1, 8, 2));
    let denied = execute(
        &mut denied_reader,
        denied_request,
        &CancellationToken::new(),
    )
    .await;
    assert_eq!(denied.stop, Some(StopReason::SourceDenied));
    assert_eq!(denied.calls_made, 1);
    assert_eq!(denied_reader.calls, 1);
    assert_eq!(
        denied.batches[0].completion,
        BatchCompletion::Unavailable(UnavailableReason::Denied)
    );
    assert!(denied.batches[0].queries.iter().all(|query| {
        query.status
            == inventory_assessment::evidence::e03::QueryCompletion::Unavailable(
                UnavailableReason::Denied,
            )
    }));
    assert!(denied.batches[0].pages.is_empty());
}

#[tokio::test]
async fn withheld_consent_never_dispatches_even_with_an_empty_budget() {
    let (mut reader, request) =
        request(ReadConsent::Denied, FixtureMode::Complete, budget(0, 0, 0));
    let report = execute(&mut reader, request, &CancellationToken::new()).await;
    assert_eq!(reader.calls, 0);
    assert_eq!(report.calls_made, 0);
    assert_eq!(report.cost_spent_micros, 0);
    assert_eq!(
        report.batches[0].completion,
        BatchCompletion::Unavailable(UnavailableReason::NotConsented)
    );
}

#[tokio::test]
async fn budget_exhaustion_preserves_only_the_successful_prefix_and_stops_work() {
    let (mut reader, request) =
        request(ReadConsent::Granted, FixtureMode::TwoPages, budget(1, 8, 2));
    let report = execute(&mut reader, request, &CancellationToken::new()).await;
    assert_eq!(reader.calls, 1);
    assert_eq!(report.calls_made, 1);
    assert_eq!(report.stop, Some(StopReason::BudgetExceeded));
    assert_eq!(report.cost_spent_micros, 2);
    assert_eq!(report.response_bytes, 8);
    assert_eq!(report.batches[0].pages.len(), 1);
    assert_eq!(
        report.batches[0].completion,
        BatchCompletion::Unavailable(UnavailableReason::BudgetExceeded)
    );
}

#[tokio::test]
async fn later_page_denial_invalidates_partial_batch_and_prevents_later_dispatch() {
    let needs = vec![ReadNeed::new(
        "metric-a",
        vec![RuleNeed::new(String::from("rule-a"))],
    )];
    let request = EnrichmentRequest::new(
        vec![ReadBatch::new(needs.clone(), 1), ReadBatch::new(needs, 1)],
        ReadConsent::Granted,
        budget(5, 24, 5),
    );
    let mut reader = FixtureReader {
        mode: FixtureMode::DenyAfterFirst,
        calls: 0,
    };
    let report = execute(&mut reader, request, &CancellationToken::new()).await;
    assert_eq!(reader.calls, 2);
    assert_eq!(report.calls_made, 2);
    assert_eq!(report.stop, Some(StopReason::SourceDenied));
    assert!(report.batches[0].pages.len() == 1);
    assert_eq!(
        report.batches[0].completion,
        BatchCompletion::Unavailable(UnavailableReason::Denied),
    );
    assert!(report.batches[0].queries.iter().all(|query| {
        query.status
            == inventory_assessment::evidence::e03::QueryCompletion::Unavailable(
                UnavailableReason::Denied,
            )
    }));
    assert_eq!(report.batches[1].pages.len(), 0);
    assert_eq!(
        report.batches[1].completion,
        BatchCompletion::Unavailable(UnavailableReason::Denied),
    );
}

#[tokio::test]
async fn repeated_pagination_token_stops_without_a_duplicate_dispatch() {
    let (mut reader, request) = request(
        ReadConsent::Granted,
        FixtureMode::RepeatedToken,
        budget(5, 40, 10),
    );
    let report = execute(&mut reader, request, &CancellationToken::new()).await;
    assert_eq!(reader.calls, 2);
    assert_eq!(report.calls_made, 2);
    assert_eq!(report.stop, Some(StopReason::InvalidResponse));
    assert_eq!(
        report.batches[0].completion,
        BatchCompletion::Unavailable(UnavailableReason::InvalidResponse),
    );
}

#[tokio::test]
async fn an_empty_complete_response_is_observed_not_fabricated_absence() {
    let (mut reader, request) = request(
        ReadConsent::Granted,
        FixtureMode::EmptyComplete,
        budget(1, 8, 2),
    );
    let report = execute(&mut reader, request, &CancellationToken::new()).await;
    assert_eq!(report.stop, None);
    assert_eq!(report.batches[0].completion, BatchCompletion::Complete);
    assert!(report.batches[0].queries.iter().all(|query| {
        query.status == inventory_assessment::evidence::e03::QueryCompletion::Complete
    }));
    assert!(
        report.batches[0].pages[0]
            .queries
            .iter()
            .all(|query| query.values.is_empty())
    );
}

#[tokio::test]
async fn zero_response_byte_budget_never_dispatches_and_reports_budget_exceeded() {
    let (mut reader, request) =
        request(ReadConsent::Granted, FixtureMode::Complete, budget(1, 0, 2));
    let report = execute(&mut reader, request, &CancellationToken::new()).await;
    assert_eq!(reader.calls, 0);
    assert_eq!(report.calls_made, 0);
    assert_eq!(report.cost_spent_micros, 0);
    assert_eq!(report.stop, Some(StopReason::BudgetExceeded));
}

#[tokio::test]
async fn a_partial_query_before_a_throttled_query_still_stops_the_run() {
    let needs = vec![
        ReadNeed::new("metric-a", vec![RuleNeed::new(String::from("rule-a"))]),
        ReadNeed::new("metric-b", vec![RuleNeed::new(String::from("rule-b"))]),
    ];
    let request = EnrichmentRequest::new(
        vec![ReadBatch::new(needs.clone(), 2), ReadBatch::new(needs, 2)],
        ReadConsent::Granted,
        budget(4, 64, 8),
    );
    let mut reader = FixtureReader {
        mode: FixtureMode::MixedStatuses,
        calls: 0,
    };
    let report = execute(&mut reader, request, &CancellationToken::new()).await;
    assert_eq!(report.stop, Some(StopReason::SourceThrottled));
    assert_eq!(
        reader.calls, 1,
        "a later batch must not dispatch after a throttled page"
    );
}

#[tokio::test]
async fn partial_source_status_is_unavailable_without_publishing_values() {
    let (mut reader, request) =
        request(ReadConsent::Granted, FixtureMode::Partial, budget(1, 8, 2));
    let report = execute(&mut reader, request, &CancellationToken::new()).await;
    assert_eq!(report.stop, None);
    assert_eq!(
        report.batches[0].completion,
        BatchCompletion::Unavailable(UnavailableReason::Partial)
    );
    assert!(report.batches[0].queries.iter().all(|query| {
        query.status
            == inventory_assessment::evidence::e03::QueryCompletion::Unavailable(
                UnavailableReason::Partial,
            )
    }));
    assert_eq!(report.batches[0].pages[0].queries[0].values.len(), 1);
}

#[tokio::test]
async fn mixed_page_failures_preserve_each_query_status_and_recover_cleanly() {
    let needs = vec![
        ReadNeed::new("metric-a", vec![RuleNeed::new(String::from("rule-a"))]),
        ReadNeed::new("metric-b", vec![RuleNeed::new(String::from("rule-b"))]),
        ReadNeed::new("metric-c", vec![RuleNeed::new(String::from("rule-c"))]),
    ];
    for mode in [
        FixtureMode::MixedStatuses,
        FixtureMode::MixedStatusesReversed,
    ] {
        let mixed_request = EnrichmentRequest::new(
            vec![
                ReadBatch::new(needs.clone(), 2),
                ReadBatch::new(needs.clone(), 2),
            ],
            ReadConsent::Granted,
            budget(2, 16, 4),
        );
        let mut reader = FixtureReader { mode, calls: 0 };
        let mixed = execute(&mut reader, mixed_request, &CancellationToken::new()).await;
        assert_eq!(mixed.stop, Some(StopReason::SourceThrottled));
        assert_eq!(reader.calls, 1);
        let [batch, skipped] = mixed.batches.as_slice() else {
            assert!(false, "expected failed batch and skipped batch");
            return;
        };
        assert_eq!(
            skipped.completion,
            BatchCompletion::Unavailable(UnavailableReason::Throttled)
        );
        assert!(skipped.pages.is_empty());
        assert_eq!(
            batch.completion,
            BatchCompletion::Unavailable(UnavailableReason::Throttled)
        );
        assert!(batch.queries.iter().map(|query| query.status).eq([
            QueryCompletion::Unavailable(UnavailableReason::Partial),
            QueryCompletion::Unavailable(UnavailableReason::Throttled),
            QueryCompletion::Unavailable(UnavailableReason::Denied),
        ]));
        let [page] = batch.pages.as_slice() else {
            assert!(false, "expected one failed source page");
            return;
        };
        assert!(
            page.queries
                .iter()
                .map(|query| (query.query_index, query.status))
                .eq([
                    (0, PageQueryStatus::Partial),
                    (1, PageQueryStatus::Throttled),
                    (2, PageQueryStatus::Denied),
                ])
        );
    }

    let (mut recovered_reader, recovered_request) =
        request(ReadConsent::Granted, FixtureMode::Complete, budget(1, 8, 2));
    let recovered = execute(
        &mut recovered_reader,
        recovered_request,
        &CancellationToken::new(),
    )
    .await;
    let [batch] = recovered.batches.as_slice() else {
        assert!(false, "expected one recovered batch");
        return;
    };
    assert_eq!(batch.completion, BatchCompletion::Complete);
    assert!(
        batch
            .queries
            .iter()
            .all(|query| query.status == QueryCompletion::Complete)
    );
}

#[tokio::test]
async fn a_fresh_invocation_recovers_after_adverse_completion() {
    let (mut denied_reader, denied_request) =
        request(ReadConsent::Granted, FixtureMode::Deny, budget(1, 8, 2));
    let denied = execute(
        &mut denied_reader,
        denied_request,
        &CancellationToken::new(),
    )
    .await;
    assert_eq!(denied.stop, Some(StopReason::SourceDenied));

    let (mut recovered_reader, recovered_request) =
        request(ReadConsent::Granted, FixtureMode::Complete, budget(1, 8, 2));
    let recovered = execute(
        &mut recovered_reader,
        recovered_request,
        &CancellationToken::new(),
    )
    .await;
    assert_eq!(recovered_reader.calls, 1);
    assert_eq!(recovered.stop, None);
    assert_eq!(recovered.batches[0].completion, BatchCompletion::Complete);
}

struct NeverReader {
    calls: usize,
}

impl PageReader<&'static str> for NeverReader {
    type Value = Detail;

    async fn read_page(
        &mut self,
        _needs: &[ReadNeed<&'static str>],
        _next_token: Option<&str>,
        _max_bytes: usize,
        _deadline: Instant,
        _cancel: &CancellationToken,
    ) -> Result<SourcePage<Self::Value>, SourceFailure> {
        self.calls += 1;
        Err(SourceFailure::Failed)
    }
}

#[tokio::test]
async fn pre_cancelled_request_does_not_dispatch_chargeable_work() {
    let (mut reader, request) =
        request(ReadConsent::Granted, FixtureMode::Complete, budget(1, 8, 2));
    let cancellation = CancellationToken::new();
    cancellation.cancel();
    let report = execute(&mut reader, request, &cancellation).await;
    assert_eq!(reader.calls, 0);
    assert_eq!(report.calls_made, 0);
    assert_eq!(report.stop, Some(StopReason::Cancelled));
    assert_eq!(
        report.batches[0].completion,
        BatchCompletion::Unavailable(UnavailableReason::Cancelled),
    );
}

#[tokio::test]
async fn cancellation_or_deadline_does_not_start_a_later_batch() {
    let needs = vec![ReadNeed::new(
        "metric-a",
        vec![RuleNeed::new(String::from("rule-a"))],
    )];
    let request = EnrichmentRequest::new(
        vec![ReadBatch::new(needs.clone(), 1), ReadBatch::new(needs, 1)],
        ReadConsent::Granted,
        budget(4, 16, 4),
    );
    let mut reader = NeverReader { calls: 0 };
    let cancel = CancellationToken::new();
    cancel.cancel();
    let report = execute(&mut reader, request, &cancel).await;
    assert_eq!(reader.calls, 0);
    assert_eq!(report.calls_made, 0);
    assert_eq!(report.stop, Some(StopReason::Cancelled));
    assert!(report.batches.iter().all(|batch| {
        batch.completion == BatchCompletion::Unavailable(UnavailableReason::Cancelled)
    }));
}

#[test]
fn opt_in_budget_rejects_excesses_and_accepts_exact_bounds() {
    use inventory_assessment::evidence::e03::{MAX_CALLS, MAX_RESPONSE_BYTES, MAX_TIME};
    assert!(ReadBudget::new(MAX_TIME, u64::MAX, MAX_CALLS, MAX_RESPONSE_BYTES).is_valid());
    assert!(!ReadBudget::new(MAX_TIME + Duration::from_nanos(1), 0, 0, 0).is_valid());
    assert!(!ReadBudget::new(Duration::ZERO, 0, MAX_CALLS + 1, 0).is_valid());
    assert!(!ReadBudget::new(Duration::ZERO, 0, 0, MAX_RESPONSE_BYTES + 1).is_valid());
}

#[test]
fn targeted_rule_needs_preserve_source_order() -> Result<(), Box<dyn std::error::Error>> {
    use inventory_core::inventory::{
        AccountId, Kind, OperationId, Region, ResourceId, ResourceKey, ScopeKey, ServiceId,
    };
    let resource = ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::Test::Thing")?,
        id: ResourceId::parse("thing-1")?,
    };
    let scope = ScopeKey::new(
        AccountId::parse("123456789012")?,
        Region::parse("us-east-1")?,
        ServiceId::parse("test")?,
        OperationId::parse("DescribeThing")?,
        Some(resource.clone()),
    )?;
    let targeted = inventory_assessment::evidence::e02::TargetedRequest {
        resource: &resource,
        field: inventory_core::record::FieldId::new(1)?,
        operation: &scope,
        source_rules: vec!["first", "second"],
    };
    let need = ReadNeed::<&str>::try_from_targeted("q", &targeted)
        .map_err(|_| std::io::Error::other("targeted request was rejected"))?;
    assert_eq!(need.rule_needs[0].rule_id, "first");
    assert_eq!(need.rule_needs[1].rule_id, "second");
    Ok(())
}

#[test]
fn page_publication_requires_each_query_complete_on_each_page() {
    use inventory_assessment::evidence::e03::decision::published_after_page;
    assert!(published_after_page(true, true, true, false));
    assert!(!published_after_page(false, true, true, false));
    assert!(!published_after_page(true, true, true, true));
    assert!(!published_after_page(true, false, true, false));
    assert!(!published_after_page(true, true, false, false));
}

#[test]
fn admitted_cost_and_page_metadata_are_bounded_at_exact_limits() {
    use inventory_assessment::evidence::e03::decision::{cost_admitted, page_response_valid};
    assert!(cost_admitted(2, 3, 5));
    assert!(!cost_admitted(3, 3, 5));
    assert!(page_response_valid(10, 10, true, 4096, true));
    assert!(!page_response_valid(11, 10, false, 0, true));
    assert!(!page_response_valid(10, 10, true, 4097, true));
}

proptest::proptest! {
    #[test]
    fn admitted_cost_never_overflows_or_exceeds_limit(
        spent in 0u64..=u64::MAX,
        next in 0u64..=u64::MAX,
        limit in 0u64..=u64::MAX,
    ) {
        let admitted = inventory_assessment::evidence::e03::decision::cost_admitted(spent, next, limit);
        proptest::prop_assert_eq!(admitted, spent.checked_add(next).is_some_and(|total| total <= limit));
    }

    #[test]
    fn valid_page_metadata_honors_exact_and_exceeded_bounds(
        bytes in 0usize..=4097,
        token_bytes in 0usize..=4097,
        token_present in proptest::bool::ANY,
        provenance in proptest::bool::ANY,
    ) {
        let valid = inventory_assessment::evidence::e03::decision::page_response_valid(
            bytes, 4096, token_present, token_bytes, provenance,
        );
        proptest::prop_assert_eq!(valid,
            bytes <= 4096 && token_bytes <= 4096 && token_present == (token_bytes > 0) && provenance);
    }
}

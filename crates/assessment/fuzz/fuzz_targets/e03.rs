#![no_main]
#![forbid(unsafe_code)]

use inventory_assessment::evidence::e03::{
    BatchCompletion, EnrichmentRequest, PageQuery, PageQueryStatus, QueryCompletion, ReadBatch,
    ReadBudget, ReadConsent, ReadNeed, PageReader, RuleNeed, SourceFailure, SourcePage,
    SourceProvenance, execute,
};
use libfuzzer_sys::fuzz_target;
use std::{future::Future, sync::LazyLock, time::Duration};
use tokio::{runtime::Builder, time::Instant};
use tokio_util::sync::CancellationToken;

const MAX_INPUT: usize = 4096;
static RUNTIME: LazyLock<Result<tokio::runtime::Runtime, std::io::Error>> =
    LazyLock::new(|| Builder::new_current_thread().enable_time().build());

struct FuzzReader {
    response: Vec<u8>,
    calls: usize,
}

impl PageReader<Vec<u8>> for FuzzReader {
    type Value = Vec<u8>;

    fn read_page<'a>(
        &'a mut self,
        needs: &'a [ReadNeed<Vec<u8>>],
        next_token: Option<&'a str>,
        max_bytes: usize,
        _deadline: Instant,
        _cancel: &'a CancellationToken,
    ) -> impl Future<Output = Result<SourcePage<Self::Value>, SourceFailure>> + 'a {
        async move {
            self.calls = self.calls.saturating_add(1);
            let response_bytes = self.response.len().min(max_bytes);
            let mut remaining = response_bytes;
            let fields: Vec<_> = self
                .response
                .chunks(4)
                .take(8)
                .scan(&mut remaining, |remaining, chunk| {
                    let take = chunk.len().min(**remaining);
                    **remaining = (**remaining).saturating_sub(take);
                    chunk.get(..take).filter(|field| !field.is_empty()).map(<[u8]>::to_vec)
                })
                .collect();
            let token = fields
                .first()
                .map(|field| field.iter().map(|byte| format!("{byte:02x}")).collect::<String>());
            let status = if response_bytes < self.response.len() {
                PageQueryStatus::Partial
            } else {
                match fields
                    .first()
                    .and_then(|field| field.first())
                    .copied()
                    .map_or(0, |byte| byte)
                    % 6
                {
                    0 => PageQueryStatus::Complete,
                    1 => PageQueryStatus::Partial,
                    2 => PageQueryStatus::Denied,
                    3 => PageQueryStatus::Throttled,
                    4 => PageQueryStatus::Unsupported,
                    _ => PageQueryStatus::Failed,
                }
            };
            let mut queries = Vec::new();
            if queries.try_reserve_exact(needs.len()).is_err() {
                return Err(SourceFailure::Failed);
            }
            for query_index in 0..needs.len() {
                let mut values = Vec::new();
                if values.try_reserve_exact(fields.len()).is_err() {
                    return Err(SourceFailure::Failed);
                }
                for field in &fields {
                    let mut value = Vec::new();
                    if value.try_reserve_exact(field.len()).is_err() {
                        return Err(SourceFailure::Failed);
                    }
                    value.extend_from_slice(field);
                    values.push(value);
                }
                queries.push(PageQuery { query_index, status, values });
            }
            let next_token = if self.response.len() > max_bytes {
                None
            } else if next_token.is_some() {
                None
            } else {
                token
            };
            Ok(SourcePage {
                queries,
                next_token,
                response_bytes,
                provenance: SourceProvenance {
                    source_id: String::from("fuzz-source"),
                    evidence_id: format!("page-{}", self.calls),
                    observed_at_ms: None,
                    scope_id: String::from("fuzz-scope"),
                },
            })
        }
    }
}

async fn exercise_codec(bytes: &[u8]) {
    if bytes.len() > MAX_INPUT {
        return;
    }
    let rules = bytes
        .chunks(4)
        .take(8)
        .enumerate()
        .map(|(index, rule)| RuleNeed::new(format!("{}-{index}", String::from_utf8_lossy(rule))))
        .collect::<Vec<_>>();
    if rules.is_empty() {
        return;
    }
    let request = EnrichmentRequest::new(
        vec![ReadBatch::new(
            vec![ReadNeed::new(bytes.to_vec(), rules)],
            bytes.first().copied().map_or(0_u64, u64::from),
        )],
        if bytes.last().is_some_and(|byte| byte & 1 == 1) {
            ReadConsent::Granted
        } else {
            ReadConsent::Denied
        },
        ReadBudget::new(
            Duration::from_millis(30),
            u64::try_from(bytes.len()).unwrap_or(u64::MAX),
            4,
            MAX_INPUT,
        ),
    );
    let mut reader = FuzzReader {
        response: bytes.to_vec(),
        calls: 0,
    };
    let report = execute(&mut reader, request, &CancellationToken::new()).await;
    assert!(report.response_bytes <= MAX_INPUT);
    assert!(reader.calls <= 4);
    assert!(report.batches.iter().all(|batch| {
        batch.pages.iter().all(|page| {
            page.response_bytes <= MAX_INPUT
                && page.provenance.source_id.len() <= 4096
                && page.queries.iter().all(|query| query.query_index < batch.queries.len())
        })
    }));
    assert!(report.batches.iter().all(|batch| {
        batch.completion != inventory_assessment::evidence::e03::BatchCompletion::Complete
            || batch.queries.iter().all(|query| {
                query.status == inventory_assessment::evidence::e03::QueryCompletion::Complete
            })
    }));
    let denied_has_no_published_values = report.batches.iter().all(|batch| {
        batch.completion != BatchCompletion::Unavailable(
            inventory_assessment::evidence::e03::UnavailableReason::Denied,
        ) || batch.queries.iter().all(|query| {
            query.status != QueryCompletion::Complete
        })
    });
    assert!(denied_has_no_published_values);
}

fuzz_target!(|data: &[u8]| {
    if let Ok(runtime) = &*RUNTIME {
        runtime.block_on(exercise_codec(data));
    }
});

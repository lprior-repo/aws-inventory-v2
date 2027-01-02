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

use inventory_assessment::{
    evidence::e03::{
        self, PageQuery, PageQueryStatus, PageReader, PageRequest, ReadBudget, ReadConsent,
        SourceFailure, SourcePage, SourceProvenance,
    },
    ops::{
        health_change::{
            HealthEventCategory, HealthEventRecord, HealthEventRecordInput, HealthEventStatus,
        },
        o22::{
            ENTITIES_OPERATION, EVENTS_OPERATION, MAX_ORGANIZATION_HEALTH_PAGES,
            OrganizationHealthError, OrganizationHealthOperation, OrganizationHealthQuery,
            OrganizationHealthStatus, OrganizationHealthUnknownReason, OrganizationHealthValue,
            fetch_organization_health,
        },
    },
    snapshot::s02::{
        ScopeCoverage, SweepCompletion, SweepIdentity, SweepIdentityInput, SweepMode, SweepSnapshot,
    },
};
use inventory_core::inventory::{
    AccountId, EpochMillis, OperationId, Region, ResourceId, ResourceKey, ScopeOutcome, ServiceId,
};
use inventory_fleet_core::Partition;
use proptest::prelude::*;
use std::{collections::VecDeque, future::Future, time::Duration};
use tokio_util::sync::CancellationToken;

const ACCOUNT: &str = "111111111111";
const REGION: &str = "us-east-1";

fn snapshot() -> SweepSnapshot {
    snapshot_with_outcome(ScopeOutcome::Complete)
}

fn snapshot_with_outcome(outcome: ScopeOutcome) -> SweepSnapshot {
    let account = AccountId::parse(ACCOUNT).unwrap();
    let region = Region::parse(REGION).unwrap();
    let service = ServiceId::parse("health").unwrap();
    let operations = [EVENTS_OPERATION, ENTITIES_OPERATION]
        .into_iter()
        .map(|name| OperationId::parse(name).unwrap())
        .collect();
    let identity = SweepIdentity::new(SweepIdentityInput {
        partition: Partition::Aws,
        accounts: vec![account.clone()],
        regions: vec![region.clone()],
        services: vec![service.clone()],
        operations,
        mode: SweepMode::Full,
        started_at: EpochMillis::new(1_000).unwrap(),
        finished_at: EpochMillis::new(2_000).unwrap(),
        completion: SweepCompletion::Incomplete,
        sweep_id: ResourceId::parse("aio22-test").unwrap(),
    })
    .unwrap();
    let coverage = [EVENTS_OPERATION, ENTITIES_OPERATION]
        .into_iter()
        .map(|operation| {
            ScopeCoverage::new(
                account.clone(),
                region.clone(),
                service.clone(),
                OperationId::parse(operation).unwrap(),
                outcome,
            )
        })
        .collect();
    SweepSnapshot::new(identity, coverage).unwrap()
}

fn entity(id: &str, account: &str, region: &str) -> ResourceKey {
    ResourceKey {
        account: AccountId::parse(account).unwrap(),
        region: Region::parse(region).unwrap(),
        kind: inventory_core::inventory::Kind::parse("AWS::Test::Node").unwrap(),
        id: ResourceId::parse(id).unwrap(),
    }
}

fn snapshot_without_operation(operation_name: &str) -> SweepSnapshot {
    let account = AccountId::parse(ACCOUNT).unwrap();
    let region = Region::parse(REGION).unwrap();
    let service = ServiceId::parse("health").unwrap();
    let operations = [EVENTS_OPERATION, ENTITIES_OPERATION]
        .into_iter()
        .filter(|name| *name != operation_name)
        .map(|name| OperationId::parse(name).unwrap())
        .collect();
    let identity = SweepIdentity::new(SweepIdentityInput {
        partition: Partition::Aws,
        accounts: vec![account],
        regions: vec![region],
        services: vec![service],
        operations,
        mode: SweepMode::Full,
        started_at: EpochMillis::new(1_000).unwrap(),
        finished_at: EpochMillis::new(2_000).unwrap(),
        completion: SweepCompletion::Incomplete,
        sweep_id: ResourceId::parse("aio22-missing-op").unwrap(),
    })
    .unwrap();
    SweepSnapshot::new(identity, Vec::new()).unwrap()
}

fn event(status: HealthEventStatus) -> HealthEventRecord {
    event_with_arn(
        "arn:aws:health:us-east-1::event/EC2/MAINTENANCE/abc",
        REGION,
        status,
    )
}

fn event_with_arn(arn: &str, region: &str, status: HealthEventStatus) -> HealthEventRecord {
    HealthEventRecord::new(HealthEventRecordInput {
        event_arn: String::from(arn),
        source_id: String::from("health:scheduled-events"),
        category: HealthEventCategory::ScheduledChange,
        status,
        region: Region::parse(region).unwrap(),
        start: String::from("2030-01-01T00:00:00Z"),
        end: Some(String::from("2030-01-01T01:00:00Z")),
    })
    .unwrap()
}

fn status_from_byte(value: u8) -> HealthEventStatus {
    match value % 5 {
        0 => HealthEventStatus::Scheduled,
        1 => HealthEventStatus::Upcoming,
        2 => HealthEventStatus::Ongoing,
        3 => HealthEventStatus::Completed,
        _ => HealthEventStatus::Unknown,
    }
}

fn provenance_for_scope(
    step: usize,
    source_id: &str,
    account: &str,
    region: &str,
) -> SourceProvenance {
    SourceProvenance {
        source_id: String::from(source_id),
        evidence_id: format!("page-{step}"),
        observed_at_ms: i64::try_from(step)
            .ok()
            .and_then(|value| value.checked_add(10_000)),
        scope_id: format!("{account}/{region}"),
    }
}

type Page = Result<(Vec<OrganizationHealthValue>, Option<String>), SourceFailure>;

#[derive(Default)]
struct ScriptedReader {
    pages: VecDeque<Page>,
    operations: Vec<OrganizationHealthOperation>,
    source_id: String,
    expected_token: Option<String>,
}

impl ScriptedReader {
    fn new(pages: impl IntoIterator<Item = Page>) -> Self {
        Self {
            pages: pages.into_iter().collect(),
            operations: Vec::new(),
            source_id: String::from("aws-health"),
            expected_token: None,
        }
    }
}

impl ScriptedReader {
    fn with_source(mut self, source_id: &str) -> Self {
        self.source_id = String::from(source_id);
        self
    }
}

impl PageReader<OrganizationHealthQuery> for ScriptedReader {
    type Value = OrganizationHealthValue;

    fn read_page<'a>(
        &'a mut self,
        request: PageRequest<'a, OrganizationHealthQuery>,
    ) -> impl Future<Output = Result<SourcePage<Self::Value>, SourceFailure>> + 'a {
        async move {
            let PageRequest {
                needs,
                next_token,
                max_bytes,
                deadline: _,
                cancel: _,
            } = request;
            if max_bytes < 64 {
                return Err(SourceFailure::Failed);
            }
            let query = needs
                .first()
                .map(|need| need.query.clone())
                .ok_or(SourceFailure::Failed)?;
            self.operations.push(query.operation());
            if next_token.is_none() {
                self.expected_token = None;
            }
            if next_token != self.expected_token.as_deref() {
                return Err(SourceFailure::Failed);
            }
            let (values, next) = self.pages.pop_front().ok_or(SourceFailure::Failed)??;
            self.expected_token = next.clone();
            Ok(SourcePage {
                queries: vec![PageQuery {
                    query_index: 0,
                    status: PageQueryStatus::Complete,
                    values,
                }],
                next_token: next,
                response_bytes: 64,
                provenance: provenance_for_scope(
                    self.operations.len(),
                    &self.source_id,
                    query.account().as_str(),
                    query.region().as_str(),
                ),
            })
        }
    }
}

fn budget() -> ReadBudget {
    ReadBudget::new(
        Duration::from_secs(30),
        20_000_000,
        256,
        e03::MAX_RESPONSE_BYTES,
    )
}

fn page(values: Vec<OrganizationHealthValue>, next: Option<&str>) -> Page {
    Ok((values, next.map(String::from)))
}

fn entity_page(values: Vec<OrganizationHealthValue>, next: Option<&str>) -> Page {
    page(values, next)
}

fn paged_empty_entity_chain(limit: usize, continue_after_limit: bool) -> Vec<Page> {
    let mut pages = Vec::new();
    for index in 0..limit {
        let token =
            (index + 1 < limit || continue_after_limit).then(|| format!("cursor-{}", index + 1));
        pages.push(entity_page(Vec::new(), token.as_deref()));
    }
    pages
}

fn paged_event_chain(limit: usize, continue_after_limit: bool) -> Vec<Page> {
    let mut pages = Vec::new();
    for index in 0..limit {
        let token =
            (index + 1 < limit || continue_after_limit).then(|| format!("cursor-{}", index + 1));
        let values = if index == 0 {
            vec![OrganizationHealthValue::Event(event(
                HealthEventStatus::Scheduled,
            ))]
        } else {
            Vec::new()
        };
        pages.push(page(values, token.as_deref()));
    }
    pages
}

proptest! {
    #[test]
    fn latest_duplicate_event_status_is_retained(status_codes in prop::collection::vec(0u8..5, 1..=8)) {
        let values = status_codes.iter()
            .map(|code| OrganizationHealthValue::Event(event(status_from_byte(*code))))
            .collect::<Vec<_>>();
        let mut reader = ScriptedReader::new([page(values, None), entity_page(Vec::new(), None)]);
        let runtime = tokio::runtime::Builder::new_current_thread().enable_time().build()
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let result = runtime.block_on(fetch_organization_health(
            &mut reader,
            &snapshot(),
            ReadConsent::Granted,
            budget(),
            &CancellationToken::new(),
        ));
        prop_assert!(result.is_ok());
        let resolved_result = result.map_err(|error| TestCaseError::fail(format!("{error:?}")))?;
        prop_assert_eq!(resolved_result.events().len(), 1);
        prop_assert_eq!(
            resolved_result.events().first().map(|event| event.change().status()),
            status_codes.last().copied().map(status_from_byte),
        );
        prop_assert_eq!(resolved_result.pages().len(), 2);
    }
}

fn event_for_region(region: &str, event_id: &str, status: HealthEventStatus) -> HealthEventRecord {
    let arn = format!("arn:aws:health:{region}::event/EC2/MAINTENANCE/{event_id}");
    event_with_arn(&arn, region, status)
}

fn snapshot_with_region_outcomes() -> SweepSnapshot {
    let account = AccountId::parse(ACCOUNT).unwrap();
    let east = Region::parse("us-east-1").unwrap();
    let west = Region::parse("us-west-2").unwrap();
    let service = ServiceId::parse("health").unwrap();
    let operations = [EVENTS_OPERATION, ENTITIES_OPERATION]
        .into_iter()
        .map(|name| OperationId::parse(name).unwrap())
        .collect();
    let identity = SweepIdentity::new(SweepIdentityInput {
        partition: Partition::Aws,
        accounts: vec![account.clone()],
        regions: vec![east.clone(), west.clone()],
        services: vec![service.clone()],
        operations,
        mode: SweepMode::Full,
        started_at: EpochMillis::new(1_000).unwrap(),
        finished_at: EpochMillis::new(2_000).unwrap(),
        completion: SweepCompletion::Incomplete,
        sweep_id: ResourceId::parse("aio22-region-outcomes").unwrap(),
    })
    .unwrap();
    let coverage = vec![
        ScopeCoverage::new(
            account.clone(),
            east.clone(),
            service.clone(),
            OperationId::parse(EVENTS_OPERATION).unwrap(),
            ScopeOutcome::Complete,
        ),
        ScopeCoverage::new(
            account.clone(),
            east.clone(),
            service.clone(),
            OperationId::parse(ENTITIES_OPERATION).unwrap(),
            ScopeOutcome::Complete,
        ),
        ScopeCoverage::new(
            account.clone(),
            west.clone(),
            service.clone(),
            OperationId::parse(EVENTS_OPERATION).unwrap(),
            ScopeOutcome::Complete,
        ),
        ScopeCoverage::new(
            account,
            west,
            service,
            OperationId::parse(ENTITIES_OPERATION).unwrap(),
            ScopeOutcome::Complete,
        ),
    ];
    SweepSnapshot::new(identity, coverage).unwrap()
}

#[test]
fn scope_count_bounds_reject_overflow_and_coverage_excess() {
    assert!(inventory_assessment::ops::o22::organization_scope_count_admitted(1, 1));
    assert!(!inventory_assessment::ops::o22::organization_scope_count_admitted(1, 0));
    assert!(!inventory_assessment::ops::o22::organization_scope_count_admitted(usize::MAX, 2));
    assert!(inventory_assessment::ops::o22::organization_scope_count_admitted(16, 16));
    assert!(!inventory_assessment::ops::o22::organization_scope_count_admitted(17, 16));
    assert!(inventory_assessment::ops::o22::organization_scope_count_admitted(32, 8));
    assert!(!inventory_assessment::ops::o22::organization_scope_count_admitted(33, 8));
}

#[tokio::test]
async fn public_fetch_retains_two_pages_and_supersedes_status_before_entity_lookup() {
    let mut reader = ScriptedReader::new([
        page(
            vec![OrganizationHealthValue::Event(event(
                HealthEventStatus::Scheduled,
            ))],
            Some("cursor"),
        ),
        page(
            vec![
                OrganizationHealthValue::Event(event(HealthEventStatus::Ongoing)),
                OrganizationHealthValue::Event(event(HealthEventStatus::Upcoming)),
            ],
            None,
        ),
        entity_page(
            vec![OrganizationHealthValue::Entity(entity(
                "node-1", ACCOUNT, REGION,
            ))],
            Some("cursor"),
        ),
        entity_page(
            vec![OrganizationHealthValue::Entity(entity(
                "node-1", ACCOUNT, REGION,
            ))],
            None,
        ),
    ]);
    let result = fetch_organization_health(
        &mut reader,
        &snapshot(),
        ReadConsent::Granted,
        budget(),
        &CancellationToken::new(),
    )
    .await
    .unwrap();
    assert_eq!(result.events().len(), 1);
    assert_eq!(
        result.events().first().map(|event| event.change().status()),
        Some(HealthEventStatus::Upcoming)
    );
    assert_eq!(reader.operations.len(), 4);
    let retained_arn = result
        .events()
        .first()
        .map(|event| event.change().event_arn());
    assert_eq!(
        retained_arn,
        Some("arn:aws:health:us-east-1::event/EC2/MAINTENANCE/abc")
    );
    assert_eq!(result.pages().len(), 4);
    assert_eq!(
        result
            .pages()
            .iter()
            .filter(
                |page| page.operation() == OrganizationHealthOperation::Events
                    && page.page_index() < 2
            )
            .count(),
        2
    );
    assert_eq!(
        result
            .pages()
            .iter()
            .filter(
                |page| page.operation() == OrganizationHealthOperation::AffectedEntities
                    && page.page_index() < 2
            )
            .count(),
        2
    );
    assert_eq!(
        result.events().first().map(|event| event.entities().len()),
        Some(1)
    );
    assert_eq!(
        result
            .events()
            .first()
            .and_then(|event| event.entities().first())
            .map(|key| key.id.as_str()),
        Some("node-1")
    );
    assert_eq!(
        result
            .pages()
            .get(1)
            .and_then(|page| page.provenance().observed_at_ms),
        Some(10_002)
    );
    assert_eq!(
        result.scopes().first().map(|scope| scope.status()),
        Some(OrganizationHealthStatus::EventsObserved)
    );
}

#[tokio::test]
async fn event_page_count_accepts_exact_limit_and_rejects_overrun_without_publication() {
    let mut pages = paged_event_chain(MAX_ORGANIZATION_HEALTH_PAGES, false);
    pages.push(entity_page(Vec::new(), None));
    let mut reader = ScriptedReader::new(pages);
    let result = fetch_organization_health(
        &mut reader,
        &snapshot(),
        ReadConsent::Granted,
        budget(),
        &CancellationToken::new(),
    )
    .await
    .unwrap();
    assert_eq!(
        result
            .pages()
            .iter()
            .filter(|page| page.operation() == OrganizationHealthOperation::Events)
            .count(),
        MAX_ORGANIZATION_HEALTH_PAGES
    );
    assert_eq!(result.events().len(), 1);

    let mut next_pages = paged_event_chain(MAX_ORGANIZATION_HEALTH_PAGES, true);
    next_pages.push(entity_page(Vec::new(), None));
    let mut next_reader = ScriptedReader::new(next_pages);
    let next_result = fetch_organization_health(
        &mut next_reader,
        &snapshot(),
        ReadConsent::Granted,
        budget(),
        &CancellationToken::new(),
    )
    .await
    .unwrap();
    assert!(next_result.events().is_empty());
    assert_eq!(
        next_result.scopes().first().map(|scope| scope.status()),
        Some(OrganizationHealthStatus::Unknown(
            OrganizationHealthUnknownReason::InvalidResponse
        ))
    );
}

#[tokio::test]
async fn entity_page_count_accepts_exact_limit_and_rejects_overrun_without_publication() {
    let mut pages = vec![page(
        vec![OrganizationHealthValue::Event(event(
            HealthEventStatus::Scheduled,
        ))],
        None,
    )];
    pages.extend(paged_empty_entity_chain(
        MAX_ORGANIZATION_HEALTH_PAGES,
        false,
    ));
    let mut reader = ScriptedReader::new(pages);
    let result = fetch_organization_health(
        &mut reader,
        &snapshot(),
        ReadConsent::Granted,
        budget(),
        &CancellationToken::new(),
    )
    .await
    .unwrap();
    assert_eq!(result.events().len(), 1);
    assert_eq!(
        result
            .pages()
            .iter()
            .filter(|page| page.operation() == OrganizationHealthOperation::AffectedEntities)
            .count(),
        MAX_ORGANIZATION_HEALTH_PAGES
    );

    let mut next_pages = vec![page(
        vec![OrganizationHealthValue::Event(event(
            HealthEventStatus::Scheduled,
        ))],
        None,
    )];
    next_pages.extend(paged_empty_entity_chain(
        MAX_ORGANIZATION_HEALTH_PAGES,
        true,
    ));
    let mut next_reader = ScriptedReader::new(next_pages);
    let next_result = fetch_organization_health(
        &mut next_reader,
        &snapshot(),
        ReadConsent::Granted,
        budget(),
        &CancellationToken::new(),
    )
    .await
    .unwrap();
    assert!(next_result.events().is_empty());
    assert_eq!(
        next_result.scopes().first().map(|scope| scope.status()),
        Some(OrganizationHealthStatus::Unknown(
            OrganizationHealthUnknownReason::InvalidResponse
        ))
    );
}

#[tokio::test]
async fn multi_scope_events_keep_scope_and_event_provenance_ordered() {
    let mut reader = ScriptedReader::new([
        page(
            vec![
                OrganizationHealthValue::Event(event_for_region(
                    "us-east-1",
                    "two",
                    HealthEventStatus::Scheduled,
                )),
                OrganizationHealthValue::Event(event_for_region(
                    "us-east-1",
                    "two",
                    HealthEventStatus::Ongoing,
                )),
            ],
            None,
        ),
        page(
            vec![OrganizationHealthValue::Event(event_for_region(
                "us-west-2",
                "three",
                HealthEventStatus::Upcoming,
            ))],
            None,
        ),
        entity_page(
            vec![OrganizationHealthValue::Entity(entity(
                "east",
                ACCOUNT,
                "us-east-1",
            ))],
            None,
        ),
        entity_page(
            vec![OrganizationHealthValue::Entity(entity(
                "west",
                ACCOUNT,
                "us-west-2",
            ))],
            None,
        ),
    ]);
    let result = fetch_organization_health(
        &mut reader,
        &snapshot_with_region_outcomes(),
        ReadConsent::Granted,
        budget(),
        &CancellationToken::new(),
    )
    .await
    .unwrap();
    assert_eq!(result.scopes().len(), 2);
    assert_eq!(
        result.scopes().first().map(|scope| scope.status()),
        Some(OrganizationHealthStatus::EventsObserved)
    );
    assert_eq!(
        result.scopes().get(1).map(|scope| scope.status()),
        Some(OrganizationHealthStatus::EventsObserved)
    );
    assert_eq!(reader.operations.len(), 4);
    assert_eq!(
        reader.operations.first(),
        Some(&OrganizationHealthOperation::Events)
    );
    assert_eq!(
        reader.operations.get(1),
        Some(&OrganizationHealthOperation::Events)
    );
    assert_eq!(
        reader.operations.get(2),
        Some(&OrganizationHealthOperation::AffectedEntities)
    );
    assert_eq!(
        reader.operations.get(3),
        Some(&OrganizationHealthOperation::AffectedEntities)
    );
    assert_eq!(result.pages().len(), 4);
    assert_eq!(result.events().len(), 2);
    assert_eq!(
        result
            .events()
            .first()
            .map(|event| event.change().event_arn()),
        Some("arn:aws:health:us-east-1::event/EC2/MAINTENANCE/two")
    );
    assert_eq!(
        result
            .events()
            .first()
            .and_then(|event| event.entities().first())
            .map(|key| key.id.as_str()),
        Some("east")
    );
    assert_eq!(
        result.events().first().map(|event| event.entities().len()),
        Some(1)
    );
    assert_eq!(
        result
            .events()
            .get(1)
            .map(|event| event.change().event_arn()),
        Some("arn:aws:health:us-west-2::event/EC2/MAINTENANCE/three")
    );
    assert_eq!(
        result
            .events()
            .get(1)
            .and_then(|event| event.entities().first())
            .map(|key| key.id.as_str()),
        Some("west")
    );
}

#[tokio::test]
async fn inaccessible_health_plan_after_success_is_unavailable_and_recovers_cleanly() {
    let mut reader = ScriptedReader::new([
        page(
            vec![OrganizationHealthValue::Event(event(
                HealthEventStatus::Scheduled,
            ))],
            None,
        ),
        page(Vec::new(), None),
        page(
            vec![OrganizationHealthValue::Event(event(
                HealthEventStatus::Upcoming,
            ))],
            None,
        ),
        page(Vec::new(), None),
    ]);
    let cancel = CancellationToken::new();
    let first = fetch_organization_health(
        &mut reader,
        &snapshot(),
        ReadConsent::Granted,
        budget(),
        &cancel,
    )
    .await
    .unwrap();
    assert_eq!(first.events().len(), 1);
    let inaccessible = fetch_organization_health(
        &mut reader,
        &snapshot_with_outcome(ScopeOutcome::Inaccessible),
        ReadConsent::Granted,
        budget(),
        &cancel,
    )
    .await
    .unwrap();
    assert!(inaccessible.events().is_empty());
    assert_eq!(
        inaccessible.scopes().first().map(|scope| scope.status()),
        Some(OrganizationHealthStatus::Unknown(
            OrganizationHealthUnknownReason::Inaccessible
        ))
    );
    assert_eq!(reader.operations.len(), 2);
    let recovered = fetch_organization_health(
        &mut reader,
        &snapshot(),
        ReadConsent::Granted,
        budget(),
        &cancel,
    )
    .await
    .unwrap();
    assert_eq!(
        recovered
            .events()
            .first()
            .map(|event| event.change().status()),
        Some(HealthEventStatus::Upcoming)
    );
    assert_eq!(reader.operations.len(), 4);
}

#[tokio::test]
async fn entity_cursor_failure_discards_event_prefix_and_recovers_on_next_call() {
    let mut reader = ScriptedReader::new([
        page(
            vec![OrganizationHealthValue::Event(event(
                HealthEventStatus::Scheduled,
            ))],
            None,
        ),
        entity_page(
            vec![OrganizationHealthValue::Entity(entity(
                "node-1", ACCOUNT, REGION,
            ))],
            Some("cursor"),
        ),
        Err(SourceFailure::Denied),
        page(
            vec![OrganizationHealthValue::Event(event(
                HealthEventStatus::Upcoming,
            ))],
            None,
        ),
        entity_page(Vec::new(), None),
    ]);
    let cancel = CancellationToken::new();
    let failed = fetch_organization_health(
        &mut reader,
        &snapshot(),
        ReadConsent::Granted,
        budget(),
        &cancel,
    )
    .await
    .unwrap();
    assert!(failed.events().is_empty());
    assert_eq!(
        failed.scopes().first().map(|scope| scope.status()),
        Some(OrganizationHealthStatus::Unknown(
            OrganizationHealthUnknownReason::Denied
        ))
    );
    let recovered = fetch_organization_health(
        &mut reader,
        &snapshot(),
        ReadConsent::Granted,
        budget(),
        &cancel,
    )
    .await
    .unwrap();
    assert_eq!(
        recovered
            .events()
            .first()
            .map(|event| event.change().status()),
        Some(HealthEventStatus::Upcoming)
    );
}

#[tokio::test]
async fn source_denial_after_success_is_unavailable_and_does_not_republish_stale_events() {
    let mut reader = ScriptedReader::new([
        page(
            vec![OrganizationHealthValue::Event(event(
                HealthEventStatus::Scheduled,
            ))],
            Some("cursor"),
        ),
        page(
            vec![
                OrganizationHealthValue::Event(event(HealthEventStatus::Ongoing)),
                OrganizationHealthValue::Event(event(HealthEventStatus::Upcoming)),
            ],
            None,
        ),
        entity_page(
            vec![OrganizationHealthValue::Entity(entity(
                "node-1", ACCOUNT, REGION,
            ))],
            Some("cursor"),
        ),
        entity_page(
            vec![OrganizationHealthValue::Entity(entity(
                "node-1", ACCOUNT, REGION,
            ))],
            None,
        ),
        Err(SourceFailure::Denied),
        page(
            vec![OrganizationHealthValue::Event(event(
                HealthEventStatus::Upcoming,
            ))],
            None,
        ),
        entity_page(Vec::new(), None),
    ]);
    let cancel = CancellationToken::new();
    let first = fetch_organization_health(
        &mut reader,
        &snapshot(),
        ReadConsent::Granted,
        budget(),
        &cancel,
    )
    .await
    .unwrap();
    assert_eq!(first.events().len(), 1);
    assert_eq!(first.pages().len(), 4);
    let denied = fetch_organization_health(
        &mut reader,
        &snapshot(),
        ReadConsent::Granted,
        budget(),
        &cancel,
    )
    .await
    .unwrap();
    assert!(denied.events().is_empty());
    assert_eq!(
        denied.scopes().first().map(|scope| scope.status()),
        Some(OrganizationHealthStatus::Unknown(
            OrganizationHealthUnknownReason::Denied
        ))
    );
    assert_eq!(reader.operations.len(), 5);
    let recovered = fetch_organization_health(
        &mut reader,
        &snapshot(),
        ReadConsent::Granted,
        budget(),
        &cancel,
    )
    .await
    .unwrap();
    assert_eq!(
        recovered
            .events()
            .first()
            .map(|event| event.change().status()),
        Some(HealthEventStatus::Upcoming)
    );
    assert_eq!(reader.operations.len(), 7);
}

#[tokio::test]
async fn cursor_failure_discards_event_prefix_and_recovers_on_next_call() {
    let mut reader = ScriptedReader::new([
        page(
            vec![OrganizationHealthValue::Event(event(
                HealthEventStatus::Scheduled,
            ))],
            Some("cursor"),
        ),
        Err(SourceFailure::Denied),
        page(
            vec![OrganizationHealthValue::Event(event(
                HealthEventStatus::Upcoming,
            ))],
            None,
        ),
        entity_page(Vec::new(), None),
    ]);
    let cancel = CancellationToken::new();
    let failed = fetch_organization_health(
        &mut reader,
        &snapshot(),
        ReadConsent::Granted,
        budget(),
        &cancel,
    )
    .await
    .unwrap();
    assert!(failed.events().is_empty());
    assert_eq!(
        failed.scopes().first().map(|scope| scope.status()),
        Some(OrganizationHealthStatus::Unknown(
            OrganizationHealthUnknownReason::Denied
        ))
    );
    let recovered = fetch_organization_health(
        &mut reader,
        &snapshot(),
        ReadConsent::Granted,
        budget(),
        &cancel,
    )
    .await
    .unwrap();
    assert_eq!(recovered.events().len(), 1);
    assert_eq!(
        recovered
            .events()
            .first()
            .map(|event| event.change().status()),
        Some(HealthEventStatus::Upcoming)
    );
}

#[tokio::test]
async fn foreign_health_source_provenance_is_rejected_without_publication() {
    let mut reader = ScriptedReader::new([page(
        vec![OrganizationHealthValue::Event(event(
            HealthEventStatus::Upcoming,
        ))],
        None,
    )])
    .with_source("foreign-health-source");
    let result = fetch_organization_health(
        &mut reader,
        &snapshot(),
        ReadConsent::Granted,
        budget(),
        &CancellationToken::new(),
    )
    .await;
    assert!(matches!(
        result,
        Err(OrganizationHealthError::InvalidResponse)
    ));
}

#[tokio::test]
async fn incomplete_event_operation_coverage_prevents_all_reads() {
    let mut reader = ScriptedReader::new([
        page(
            vec![OrganizationHealthValue::Event(event(
                HealthEventStatus::Upcoming,
            ))],
            None,
        ),
        page(Vec::new(), None),
    ]);
    let result = fetch_organization_health(
        &mut reader,
        &snapshot_without_operation(EVENTS_OPERATION),
        ReadConsent::Granted,
        budget(),
        &CancellationToken::new(),
    )
    .await
    .unwrap();
    assert!(reader.operations.is_empty());
    assert!(result.events().is_empty());
    assert_eq!(
        result.scopes().first().map(|scope| scope.outcome()),
        Some(ScopeOutcome::Unobserved)
    );
    assert_eq!(
        result.scopes().first().map(|scope| scope.status()),
        Some(OrganizationHealthStatus::Unknown(
            OrganizationHealthUnknownReason::Unobserved
        ))
    );
}

#[tokio::test]
async fn explicit_plan_denial_never_calls_reader_and_marks_scope_unavailable() {
    let mut reader = ScriptedReader::default();
    let result = fetch_organization_health(
        &mut reader,
        &snapshot(),
        ReadConsent::Denied,
        budget(),
        &CancellationToken::new(),
    )
    .await
    .unwrap();
    assert!(reader.operations.is_empty());
    assert!(result.events().is_empty());
    assert_eq!(
        result.scopes().first().map(|scope| scope.status()),
        Some(OrganizationHealthStatus::Unknown(
            OrganizationHealthUnknownReason::Denied
        ))
    );
}

#[tokio::test]
async fn malformed_entity_is_unavailable_without_publishing_event() {
    let mismatched = ResourceKey {
        account: AccountId::parse("222222222222").unwrap(),
        region: Region::parse(REGION).unwrap(),
        kind: inventory_core::inventory::Kind::parse("AWS::Test::Node").unwrap(),
        id: ResourceId::parse("node-1").unwrap(),
    };
    let mut reader = ScriptedReader::new([
        page(
            vec![OrganizationHealthValue::Event(event(
                HealthEventStatus::Scheduled,
            ))],
            None,
        ),
        page(vec![OrganizationHealthValue::Entity(mismatched)], None),
    ]);
    let result = fetch_organization_health(
        &mut reader,
        &snapshot(),
        ReadConsent::Granted,
        budget(),
        &CancellationToken::new(),
    )
    .await
    .unwrap();
    assert!(result.events().is_empty());
    assert_eq!(
        result.scopes().first().map(|scope| scope.status()),
        Some(OrganizationHealthStatus::Unknown(
            OrganizationHealthUnknownReason::InvalidResponse
        ))
    );
}

#[tokio::test]
async fn invalid_budget_is_rejected_before_source_access() {
    let mut reader = ScriptedReader::default();
    let result = fetch_organization_health(
        &mut reader,
        &snapshot(),
        ReadConsent::Granted,
        ReadBudget::new(Duration::from_secs(301), 20_000_000, 32, 4096),
        &CancellationToken::new(),
    )
    .await;
    assert!(matches!(
        result,
        Err(OrganizationHealthError::InvalidBudget)
    ));
    assert!(reader.operations.is_empty());
}

#[test]
fn unavailable_reason_is_not_clear_status() {
    assert_ne!(
        OrganizationHealthStatus::Unknown(OrganizationHealthUnknownReason::Denied),
        OrganizationHealthStatus::NoEventsObserved,
    );
}

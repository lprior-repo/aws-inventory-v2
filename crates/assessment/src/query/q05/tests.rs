use super::{
    AnalyticalInputs, ChangeRow, CostRow, CoverageRow, FindingRow, JoinError, MAX_RELATION_ROWS,
    MAX_RESOURCES, OwnerDisposition, OwnershipRow, PeriodId, RelationshipRow, ResourceRow,
    SourceProvenance, query_analytical_rows,
};
use crate::{
    evidence::{
        e02::{BulkEvidenceState, FieldCoverageAssessment},
        e04::{Finding, FindingReason, FindingStatus, ResourceEligibility},
    },
    history::h01::{Change, FieldChange, SemanticValue},
    ownership::u02::OwnerId,
    prices::p01::{Currency, Money},
};
use inventory_core::inventory::{
    AccountId, Kind, OperationId, Region, Relation, ResourceId, ResourceKey, ScopeKey, ServiceId,
};
use inventory_core::record::{FieldId, ValueKind};
use std::error::Error;
use tokio_util::sync::CancellationToken;

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

fn key(account: &str, id: &str) -> TestResult<ResourceKey> {
    Ok(ResourceKey {
        account: AccountId::parse(account)?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::EC2::Instance")?,
        id: ResourceId::parse(id)?,
    })
}

fn source<'a>(id: &'a str) -> TestResult<SourceProvenance<'a>> {
    Ok(SourceProvenance::new("assessment", id)?)
}

fn empty<'a>() -> AnalyticalInputs<'a> {
    AnalyticalInputs {
        ownership: &[],
        relationships: &[],
        costs: &[],
        changes: &[],
        findings: &[],
        coverage: &[],
    }
}

fn selected() -> TestResult<PeriodId<'static>> {
    PeriodId::parse("2026-01").map_err(|error| error.into())
}

#[test]
fn period_id_requires_canonical_ascii_year_and_calendar_month() {
    for valid in ["0001-01", "2026-09", "9999-12"] {
        assert!(PeriodId::parse(valid).is_ok());
    }
    for invalid in [
        "0000-01",
        "2026-00",
        "2026-13",
        "26-01",
        "2026-1",
        "2026/01",
        "２０２６-01",
    ] {
        assert!(PeriodId::parse(invalid).is_err());
    }
}

#[test]
fn valid_resource_and_cost_join_only_at_selected_period_without_owner_fanout() -> TestResult {
    let resource = key("123456789012", "i-1")?;
    let owner_id = OwnerId::parse("team-a")?;
    let owner_period = selected()?;
    let old_period = PeriodId::parse("2025-12")?;
    let owners = [
        OwnershipRow {
            resource: &resource,
            period: owner_period,
            disposition: OwnerDisposition::Owned(&owner_id),
            provenance: source("owner-current")?,
        },
        OwnershipRow {
            resource: &resource,
            period: old_period,
            disposition: OwnerDisposition::Unowned,
            provenance: source("owner-old")?,
        },
    ];
    let costs = [CostRow {
        resource: &resource,
        period: owner_period,
        amount: Money::new(1_234, Currency::USD),
        provenance: source("spend-current")?,
    }];
    let resources = [ResourceRow::new(&resource, source("resource")?)];
    let result = query_analytical_rows(
        &resources,
        AnalyticalInputs {
            ownership: &owners,
            relationships: &[],
            costs: &costs,
            changes: &[],
            findings: &[],
            coverage: &[],
        },
        owner_period,
        &CancellationToken::new(),
    )?;

    assert_eq!(result.resources.len(), 1);
    let row = result.resources.first().ok_or("one projected resource")?;
    assert_eq!(row.resource, &resource);
    assert_eq!(row.period, owner_period);
    assert_eq!(
        row.ownership.map(|value| value.disposition),
        Some(OwnerDisposition::Owned(&owner_id))
    );
    assert_eq!(
        row.ownership.map(|value| value.provenance.evidence_id()),
        Some("owner-current")
    );
    assert_eq!(
        row.cost
            .map(|value| (value.amount.scaled_units(), value.amount.currency())),
        Some((1_234, Currency::USD))
    );
    assert_eq!(
        row.cost.map(|value| value.provenance.evidence_id()),
        Some("spend-current")
    );
    assert_eq!(result.selected_ownership_count, 1);
    assert_eq!(result.matched_ownership_count, 1);
    assert!(result.unmatched_ownership.is_empty());
    assert!(result.unmatched_spend.is_empty());
    Ok(())
}

#[test]
fn unmatched_selected_spend_stays_distinct_after_a_valid_query_and_recovery_is_fresh() -> TestResult
{
    let local = key("123456789012", "i-1")?;
    let missing = key("123456789012", "i-9")?;
    let period = selected()?;
    let costs = [
        CostRow {
            resource: &local,
            period,
            amount: Money::new(10_000, Currency::USD),
            provenance: source("matched")?,
        },
        CostRow {
            resource: &missing,
            period,
            amount: Money::new(1_234, Currency::USD),
            provenance: source("orphan")?,
        },
    ];
    let resources = [ResourceRow::new(&local, source("resource")?)];
    let inputs = AnalyticalInputs {
        costs: &costs,
        ..empty()
    };
    let valid = query_analytical_rows(&resources, inputs, period, &CancellationToken::new())?;
    assert_eq!(
        valid
            .resources
            .first()
            .and_then(|row| row.cost)
            .map(|row| row.amount.scaled_units()),
        Some(10_000)
    );
    assert_eq!(valid.unmatched_spend.len(), 1);
    let unmatched = valid
        .unmatched_spend
        .first()
        .ok_or("one unmatched spend row")?;
    assert_eq!(unmatched.resource, &missing);
    assert_eq!(unmatched.period, period);
    assert_eq!(unmatched.amount.scaled_units(), 1_234);
    assert_eq!(unmatched.amount.currency(), Currency::USD);
    assert_eq!(unmatched.provenance.evidence_id(), "orphan");

    let matched_costs = costs.get(..1).ok_or("one matched cost row")?;
    let recovered = query_analytical_rows(
        &resources,
        AnalyticalInputs {
            costs: matched_costs,
            ..empty()
        },
        period,
        &CancellationToken::new(),
    )?;
    assert!(recovered.unmatched_spend.is_empty());
    assert_eq!(
        recovered
            .resources
            .first()
            .and_then(|row| row.cost)
            .map(|row| row.amount.scaled_units()),
        Some(10_000)
    );
    Ok(())
}

#[test]
fn duplicate_owners_are_rejected_and_owner_counts_do_not_fan_out() -> TestResult {
    let resource = key("123456789012", "i-1")?;
    let first = OwnerId::parse("team-a")?;
    let second = OwnerId::parse("team-b")?;
    let period = selected()?;
    let owners = [
        OwnershipRow {
            resource: &resource,
            period,
            disposition: OwnerDisposition::Owned(&first),
            provenance: source("first")?,
        },
        OwnershipRow {
            resource: &resource,
            period,
            disposition: OwnerDisposition::Owned(&second),
            provenance: source("second")?,
        },
    ];
    let resources = [ResourceRow::new(&resource, source("resource")?)];
    let inputs = AnalyticalInputs {
        ownership: &owners,
        ..empty()
    };
    assert_eq!(
        query_analytical_rows(&resources, inputs, period, &CancellationToken::new()),
        Err(JoinError::OwnerCardinality)
    );
    Ok(())
}

#[test]
fn duplicate_costs_are_rejected_instead_of_fanning_out() -> TestResult {
    let resource = key("123456789012", "i-1")?;
    let period = selected()?;
    let costs = [
        CostRow {
            resource: &resource,
            period,
            amount: Money::new(100, Currency::USD),
            provenance: source("cost-a")?,
        },
        CostRow {
            resource: &resource,
            period,
            amount: Money::new(200, Currency::USD),
            provenance: source("cost-b")?,
        },
    ];
    let resources = [ResourceRow::new(&resource, source("resource")?)];
    assert_eq!(
        query_analytical_rows(
            &resources,
            AnalyticalInputs {
                costs: &costs,
                ..empty()
            },
            period,
            &CancellationToken::new()
        ),
        Err(JoinError::CostCardinality),
    );
    Ok(())
}

#[test]
fn full_resource_identity_period_and_relation_order_are_not_name_joined() -> TestResult {
    let east = key("123456789012", "same-name")?;
    let west = key("210987654321", "same-name")?;
    let period = selected()?;
    let other = PeriodId::parse("2026-02")?;
    let costs = [
        CostRow {
            resource: &east,
            period,
            amount: Money::new(100, Currency::USD),
            provenance: source("east")?,
        },
        CostRow {
            resource: &west,
            period: other,
            amount: Money::new(200, Currency::USD),
            provenance: source("west-other-period")?,
        },
    ];
    let resources = [
        ResourceRow::new(&west, source("west")?),
        ResourceRow::new(&east, source("east-resource")?),
    ];
    let inputs = AnalyticalInputs {
        costs: &costs,
        ..empty()
    };
    let result = query_analytical_rows(&resources, inputs, period, &CancellationToken::new())?;
    assert_eq!(result.resources.len(), 2);
    assert_eq!(
        result.resources.first().map(|row| row.resource),
        Some(&west)
    );
    assert_eq!(
        result
            .resources
            .get(1)
            .and_then(|row| row.cost)
            .map(|row| row.amount.scaled_units()),
        Some(100)
    );
    assert!(
        result
            .resources
            .first()
            .is_some_and(|row| row.cost.is_none())
    );
    assert!(result.unmatched_spend.is_empty());
    Ok(())
}

#[test]
fn missing_and_unknown_owner_evidence_are_not_relabelled_unowned() -> TestResult {
    let resource = key("123456789012", "i-1")?;
    let period = selected()?;
    let owners = [OwnershipRow {
        resource: &resource,
        period,
        disposition: OwnerDisposition::Unknown,
        provenance: source("unknown-owner")?,
    }];
    let resources = [ResourceRow::new(&resource, source("resource")?)];
    let result = query_analytical_rows(
        &resources,
        AnalyticalInputs {
            ownership: &owners,
            ..empty()
        },
        period,
        &CancellationToken::new(),
    )?;
    assert!(matches!(
        result
            .resources
            .first()
            .and_then(|row| row.ownership)
            .map(|row| row.disposition),
        Some(OwnerDisposition::Unknown)
    ));
    let missing = query_analytical_rows(&resources, empty(), period, &CancellationToken::new())?;
    assert!(
        missing
            .resources
            .first()
            .is_some_and(|row| row.ownership.is_none())
    );
    Ok(())
}

#[test]
fn cancellation_after_valid_result_clears_and_never_returns_partial_success() -> TestResult {
    let resource = key("123456789012", "i-1")?;
    let resources = [ResourceRow::new(&resource, source("resource")?)];
    let period = selected()?;
    let token = CancellationToken::new();
    let accepted = query_analytical_rows(&resources, empty(), period, &token)?;
    assert_eq!(accepted.resources.len(), 1);
    token.cancel();
    assert!(matches!(
        query_analytical_rows(&resources, empty(), period, &token),
        Err(JoinError::Cancelled)
    ));
    let recovered = query_analytical_rows(&resources, empty(), period, &CancellationToken::new())?;
    assert_eq!(recovered.resources.len(), 1);
    assert_eq!(recovered.period, period);
    Ok(())
}

#[test]
fn limits_reject_overbound_inputs_before_projection() -> TestResult {
    let resource = key("123456789012", "i-1")?;
    let provenance = source("bounded")?;
    let keys: Vec<_> = (0..=MAX_RESOURCES)
        .map(resource_with_id)
        .collect::<TestResult<_>>()?;
    let too_many_resources: Vec<_> = keys
        .iter()
        .map(|key| ResourceRow::new(key, provenance))
        .collect();
    assert_eq!(
        query_analytical_rows(
            &too_many_resources,
            empty(),
            selected()?,
            &CancellationToken::new()
        ),
        Err(JoinError::ResourceLimit),
    );
    let period = selected()?;
    let too_many_owners: Vec<_> = (0..=MAX_RELATION_ROWS)
        .map(|_| OwnershipRow {
            resource: &resource,
            period,
            disposition: OwnerDisposition::Unknown,
            provenance,
        })
        .collect();
    let inputs = AnalyticalInputs {
        ownership: &too_many_owners,
        ..empty()
    };
    assert_eq!(
        query_analytical_rows(&[], inputs, period, &CancellationToken::new()),
        Err(JoinError::RelationLimit),
    );
    Ok(())
}

#[test]
fn selected_typed_relations_preserve_full_source_rows() -> TestResult {
    let resource = key("123456789012", "i-1")?;
    let target = key("123456789012", "i-2")?;
    let period = selected()?;
    let later = PeriodId::parse("2026-02")?;
    let relation = Relation::parse("depends-on")?;
    let edges = [
        RelationshipRow {
            from: &resource,
            to: &target,
            relation: &relation,
            provenance: source("edge")?,
        },
        RelationshipRow {
            from: &resource,
            to: &target,
            relation: &relation,
            provenance: source("edge-again")?,
        },
    ];
    let costs = [CostRow {
        resource: &resource,
        period,
        amount: Money::new(12_340, Currency::USD),
        provenance: source("cost")?,
    }];
    let change = FieldChange {
        resource: resource.clone(),
        field: FieldId::new(1)?,
        change: Change::Added(SemanticValue {
            kind: ValueKind::Text,
            fingerprint: [7; 32],
        }),
    };
    let changes = [
        ChangeRow {
            change: &change,
            period,
            provenance: source("change")?,
        },
        ChangeRow {
            change: &change,
            period,
            provenance: source("change-again")?,
        },
        ChangeRow {
            change: &change,
            period: later,
            provenance: source("change-later")?,
        },
    ];
    let scope = ScopeKey::new(
        AccountId::parse("123456789012")?,
        Region::parse("us-east-1")?,
        ServiceId::parse("ec2")?,
        OperationId::parse("DescribeInstances")?,
        None,
    )?;
    let finding = Finding {
        key: &resource,
        eligibility: ResourceEligibility::Eligible,
        status: FindingStatus::SelectedEligible,
        source_scope: &scope,
        tag_source: None,
        reason: FindingReason::None,
    };
    let findings = [
        FindingRow {
            finding: &finding,
            period,
            provenance: source("finding")?,
        },
        FindingRow {
            finding: &finding,
            period,
            provenance: source("finding-again")?,
        },
        FindingRow {
            finding: &finding,
            period: later,
            provenance: source("finding-later")?,
        },
    ];
    let unknown = FieldCoverageAssessment {
        resource: &resource,
        field: FieldId::new(1)?,
        state: BulkEvidenceState::Unknown,
    };
    let verified = FieldCoverageAssessment {
        resource: &resource,
        field: FieldId::new(1)?,
        state: BulkEvidenceState::Verified,
    };
    let coverage = [
        CoverageRow {
            coverage: &unknown,
            period,
            provenance: source("coverage")?,
        },
        CoverageRow {
            coverage: &unknown,
            period,
            provenance: source("coverage-again")?,
        },
        CoverageRow {
            coverage: &verified,
            period: later,
            provenance: source("coverage-later")?,
        },
    ];
    let resources = [ResourceRow::new(&resource, source("resource")?)];
    let result = query_analytical_rows(
        &resources,
        AnalyticalInputs {
            ownership: &[],
            relationships: &edges,
            costs: &costs,
            changes: &changes,
            findings: &findings,
            coverage: &coverage,
        },
        period,
        &CancellationToken::new(),
    )?;
    assert_eq!(result.resources.len(), 1);
    assert_eq!(
        result
            .resources
            .first()
            .and_then(|row| row.cost)
            .map(|row| row.amount.scaled_units()),
        Some(12_340)
    );
    assert_eq!(result.relationships.len(), 2);
    assert_eq!(
        result
            .relationships
            .first()
            .map(|row| (row.from, row.to, row.relation)),
        Some((&resource, &target, &relation))
    );
    assert_eq!(
        result
            .relationships
            .first()
            .map(|row| row.provenance.evidence_id()),
        Some("edge")
    );
    assert_eq!(result.changes.len(), 2);
    assert_eq!(result.changes.first().map(|row| row.change), Some(&change));
    assert_eq!(
        result
            .changes
            .first()
            .map(|row| row.provenance.evidence_id()),
        Some("change")
    );
    assert_eq!(result.findings.len(), 2);
    assert_eq!(
        result.findings.first().map(|row| row.finding),
        Some(&finding)
    );
    assert_eq!(
        result
            .findings
            .first()
            .map(|row| row.provenance.evidence_id()),
        Some("finding")
    );
    assert_eq!(result.coverage.len(), 2);
    assert_eq!(
        result.coverage.first().map(|row| row.coverage.state),
        Some(BulkEvidenceState::Unknown)
    );
    assert_eq!(
        result
            .coverage
            .first()
            .map(|row| row.provenance.evidence_id()),
        Some("coverage")
    );
    Ok(())
}

fn resource_with_id(index: usize) -> TestResult<ResourceKey> {
    key("123456789012", &format!("resource-{index}"))
}

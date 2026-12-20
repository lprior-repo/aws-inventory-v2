//! Kani harnesses for wrds02: threshold exactness both sides, eligibility
//! isolation, duplicate evidence and active counterexamples.

use super::consumer::{BoundaryOutcome, BoundaryRow, UnpricedReason, project_batch};
use super::{
    CheckId, Classification, MonthlyRate, NotAssessedReason, RdsEvidence, ResourceKind, classify,
    threshold_classification,
};

/// The threshold decision is exact on both sides: `Priced` iff
/// `savings > 0 && savings >= threshold`.
#[kani::proof]
#[kani::unwind(8)]
fn threshold_is_exact_either_side() {
    let savings: i128 = kani::any();
    let threshold: i128 = kani::any();
    kani::assume(savings >= i128::MIN / 2 && savings <= i128::MAX / 2);
    kani::assume(threshold >= i128::MIN / 2 && threshold <= i128::MAX / 2);

    match threshold_classification(savings, threshold) {
        Classification::Priced { monthly_savings } => {
            assert!(monthly_savings == savings);
            assert!(savings > 0);
            assert!(savings >= threshold);
        }
        Classification::BelowThreshold { delta } => {
            assert!(delta == savings);
            assert!(savings <= 0 || savings < threshold);
        }
        _ => unreachable!(),
    }
}

/// Eligibility isolates the IDs: only a reader matches IdleReader and only a
/// proxy matches UnusedProxy; the other ID is always NotEligible.
#[kani::proof]
#[kani::unwind(8)]
fn eligibility_isolates_check_ids() {
    let is_reader: bool = kani::any();
    let connections: i128 = kani::any();
    kani::assume(connections >= 0 && connections <= 100);
    let e = RdsEvidence {
        kind: if is_reader {
            ResourceKind::ReaderInstance
        } else {
            ResourceKind::Proxy
        },
        connections_in_window: Some(connections),
        lookback_hours: Some(744),
        protection: None,
        deployed_resource_digest: Some([9; 32]),
    };
    let rate = MonthlyRate::unbound(Some(250));
    let reader_class = classify(CheckId::IdleReader, e, rate, 5, 100);
    let proxy_class = classify(CheckId::UnusedProxy, e, rate, 5, 100);
    if is_reader {
        assert!(matches!(
            reader_class,
            Classification::Priced { .. } | Classification::BelowThreshold { .. }
        ));
        assert_eq!(proxy_class, Classification::NotEligible);
    } else {
        assert_eq!(reader_class, Classification::NotEligible);
        assert!(matches!(
            proxy_class,
            Classification::Priced { .. } | Classification::BelowThreshold { .. }
        ));
    }
    // Exactly one ID can ever be priced for one resource.
    match (reader_class, proxy_class) {
        (Classification::Priced { .. }, Classification::Priced { .. }) => unreachable!(),
        _ => {}
    }
}

/// Exact threshold at the connection boundary: at the ceiling idle, one above
/// an active counterexample with no savings.
#[kani::proof]
#[kani::unwind(8)]
fn connection_boundary_is_exact_either_side() {
    let connections: i128 = kani::any();
    kani::assume(connections >= 0 && connections <= 100);
    let e = RdsEvidence {
        kind: ResourceKind::ReaderInstance,
        connections_in_window: Some(connections),
        lookback_hours: Some(744),
        protection: None,
        deployed_resource_digest: Some([9; 32]),
    };
    let rate = MonthlyRate::unbound(Some(250));
    let class = classify(CheckId::IdleReader, e, rate, 5, 100);
    if connections <= 5 {
        assert!(matches!(
            class,
            Classification::Priced { monthly_savings: 250 }
        ));
    } else {
        assert_eq!(class, Classification::BelowThreshold { delta: 0 });
    }
}

/// Missing evidence is never a zero or a savings claim: any dropped field
/// yields an explicit not-assessed reason.
#[kani::proof]
#[kani::unwind(8)]
fn missing_evidence_is_never_priced() {
    let has_connections: bool = kani::any();
    let has_lookback: bool = kani::any();
    let has_digest: bool = kani::any();
    let rate_resolved: bool = kani::any();
    let e = RdsEvidence {
        kind: ResourceKind::Proxy,
        connections_in_window: if has_connections { Some(1) } else { None },
        lookback_hours: if has_lookback { Some(744) } else { None },
        protection: None,
        deployed_resource_digest: if has_digest { Some([9; 32]) } else { None },
    };
    let rate = MonthlyRate::unbound(if rate_resolved { Some(250) } else { None });
    let class = classify(CheckId::UnusedProxy, e, rate, 5, 100);
    match class {
        Classification::Priced { monthly_savings } => {
            assert!(has_connections && has_lookback && has_digest && rate_resolved);
            assert!(monthly_savings > 0);
        }
        Classification::BelowThreshold { .. } => {
            assert!(has_connections && has_lookback && has_digest && rate_resolved);
        }
        Classification::NotAssessed(_) => {}
        Classification::NotEligible => unreachable!(),
    }
}

/// Duplicate (check, resource) bindings fail closed in a batch; distinct check
/// IDs project in isolation.
#[kani::proof]
#[kani::unwind(10)]
fn duplicate_binding_fails_closed() {
    let connections: i128 = kani::any();
    kani::assume(connections >= 0 && connections <= 100);
    let evidence = RdsEvidence {
        kind: ResourceKind::ReaderInstance,
        connections_in_window: Some(connections),
        lookback_hours: Some(744),
        protection: None,
        deployed_resource_digest: Some([9; 32]),
    };
    let row = BoundaryRow {
        check: CheckId::IdleReader,
        evidence,
        rate: MonthlyRate::unbound(Some(250)),
        idle_connection_ceiling: 5,
        savings_threshold: 100,
    };
    assert!(project_batch(&[row, row]).is_err());
    let proxy_evidence = RdsEvidence {
        kind: ResourceKind::Proxy,
        ..evidence
    };
    let proxy_row = BoundaryRow {
        check: CheckId::UnusedProxy,
        evidence: proxy_evidence,
        ..row
    };
    let outcomes = project_batch(&[row, proxy_row]).expect("distinct IDs project");
    assert_eq!(outcomes.len(), 2);
    if connections <= 5 {
        assert!(matches!(
            outcomes[0],
            BoundaryOutcome::Priced {
                check: CheckId::IdleReader,
                monthly_savings: 250,
                ..
            }
        ));
        assert!(matches!(
            outcomes[1],
            BoundaryOutcome::Priced {
                check: CheckId::UnusedProxy,
                monthly_savings: 250,
                ..
            }
        ));
    } else {
        assert!(matches!(
            outcomes[0],
            BoundaryOutcome::NotPriced {
                check: CheckId::IdleReader,
                reason: UnpricedReason::BelowThreshold,
            }
        ));
    }
}

use super::*;

const ALL: [QueryReason; 20] = [
    QueryReason::UnknownId,
    QueryReason::UnknownName,
    QueryReason::InvalidId,
    QueryReason::DatabaseRequired,
    QueryReason::InvalidFilter,
    QueryReason::UnsupportedSchema,
    QueryReason::DbUnavailable,
    QueryReason::CatalogMismatch,
    QueryReason::TooManyScopes,
    QueryReason::NotSwept,
    QueryReason::CoverageIncomplete,
    QueryReason::SnapshotExpired,
    QueryReason::TooManyRows,
    QueryReason::TooLarge,
    QueryReason::Timeout,
    QueryReason::ResultTooLarge,
    QueryReason::Rejected,
    QueryReason::Unavailable,
    QueryReason::Cancelled,
    QueryReason::InvalidStoredData,
];

#[test]
fn query_reasons_map_onto_the_report_entry_order() {
    for reason in ALL {
        let expected_gate = match reason {
            QueryReason::NotSwept => Some(Gate::NotSwept),
            QueryReason::CoverageIncomplete => Some(Gate::CoverageIncomplete),
            _ => None,
        };
        assert_eq!(gate(reason), expected_gate, "{reason}");
        let over = matches!(
            reason,
            QueryReason::TooLarge | QueryReason::TooManyScopes | QueryReason::TooManyRows
        );
        assert_eq!(capture_fits(reason), !over, "{reason}");
        let expected_run = match reason {
            QueryReason::CoverageIncomplete => RunOutcome::CoverageIncomplete,
            QueryReason::ResultTooLarge => RunOutcome::ResultTooLarge,
            QueryReason::Timeout | QueryReason::Cancelled => RunOutcome::Timeout,
            _ => RunOutcome::Failed,
        };
        assert_eq!(run_outcome(reason), expected_run, "{reason}");
    }
}

#![allow(dead_code)]
use vstd::prelude::*;

verus! {
    #[derive(Clone, Copy, PartialEq, Eq)]
    pub enum ProofError {
        MissingHistoryIdentity,
        SnapshotIdentityMismatch,
        CatalogIdentityMismatch,
        InvalidSnapshot,
        SnapshotDecode,
        SnapshotOutsideRetention,
        NoRevisionAtOrBefore,
    }

    #[derive(Clone, Copy, PartialEq, Eq)]
    pub enum DecisionError {
        Proof(ProofError),
        Rejected,
        Cancelled,
    }

    #[derive(Clone, Copy, PartialEq, Eq)]
    pub enum Decision {
        Ready,
        Unavailable,
        Rejected,
        Cancelled,
    }

    pub open spec fn proof_error_spec(error: ProofError) -> DecisionError {
        DecisionError::Proof(error)
    }

    pub open spec fn decision_spec(error: Option<DecisionError>, cancelled: bool) -> Decision {
        if cancelled {
            Decision::Cancelled
        } else {
            match error {
                None => Decision::Ready,
                Some(DecisionError::Proof(ProofError::NoRevisionAtOrBefore)) => Decision::Unavailable,
                Some(_) => Decision::Rejected,
            }
        }
    }

    pub fn proof_error(error: ProofError) -> (result: DecisionError)
        ensures result == proof_error_spec(error)
    {
        DecisionError::Proof(error)
    }

    pub fn decide(error: Option<DecisionError>, cancelled: bool) -> (result: Decision)
        ensures result == decision_spec(error, cancelled)
    {
        if cancelled {
            Decision::Cancelled
        } else {
            match error {
                None => Decision::Ready,
                Some(DecisionError::Proof(ProofError::NoRevisionAtOrBefore)) => Decision::Unavailable,
                Some(_) => Decision::Rejected,
            }
        }
    }

    pub proof fn cancellation_precedes_every_error(error: Option<DecisionError>)
        ensures decision_spec(error, true) == Decision::Cancelled
    {
    }

    pub proof fn only_missing_revision_is_unavailable(error: DecisionError)
        ensures
            decision_spec(Some(error), false) == Decision::Unavailable <==> {
                &&& error == DecisionError::Proof(ProofError::NoRevisionAtOrBefore)
            },
    {
        match error {
            DecisionError::Proof(ProofError::NoRevisionAtOrBefore) => {},
            _ => {},
        }
    }

    pub proof fn ready_has_no_error()
        ensures decision_spec(None, false) == Decision::Ready
    {
    }
}

fn main() {}

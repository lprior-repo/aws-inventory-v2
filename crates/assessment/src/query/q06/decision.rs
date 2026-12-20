#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ProofError {
    #[cfg_attr(flux, flux::variant(ProofError[0]))]
    MissingHistoryIdentity,
    #[cfg_attr(flux, flux::variant(ProofError[1]))]
    SnapshotIdentityMismatch,
    #[cfg_attr(flux, flux::variant(ProofError[2]))]
    CatalogIdentityMismatch,
    #[cfg_attr(flux, flux::variant(ProofError[3]))]
    InvalidSnapshot,
    #[cfg_attr(flux, flux::variant(ProofError[4]))]
    SnapshotDecode,
    #[cfg_attr(flux, flux::variant(ProofError[5]))]
    SnapshotOutsideRetention,
    #[cfg_attr(flux, flux::variant(ProofError[6]))]
    NoRevisionAtOrBefore,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int, proof_code: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DecisionError {
    #[cfg_attr(flux, flux::variant((ProofError[@proof_code]) -> DecisionError[0, proof_code]))]
    Proof(ProofError),
    #[cfg_attr(flux, flux::variant(DecisionError[1, 0]))]
    Rejected,
    #[cfg_attr(flux, flux::variant(DecisionError[2, 0]))]
    Cancelled,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::reflect)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Decision {
    Ready,
    Unavailable,
    Rejected,
    Cancelled,
}

#[cfg(inventory_verus)]
verus! {
    pub(crate) closed spec fn proof_error_spec(error: ProofError) -> DecisionError {
        DecisionError::Proof(error)
    }

    pub(crate) closed spec fn decision_spec(error: Option<DecisionError>, cancelled: bool) -> Decision {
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
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == proof_error_spec(error),))]
#[cfg_attr(flux, flux::sig(fn(error: ProofError[@code]) -> DecisionError[0, code]))]
pub(crate) const fn proof_error(error: ProofError) -> DecisionError {
    DecisionError::Proof(error)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == decision_spec(error, cancelled),))]

pub(crate) const fn decide(error: Option<DecisionError>, cancelled: bool) -> Decision {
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

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::reflect)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutcomeClass {
    Complete,
    Truncated,
    Unavailable,
    Cancelled,
    Rejected,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::reflect)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Publication {
    PublishedComplete,
    PublishedTruncated,
    Unavailable,
    Cancelled,
    PublishedRejection,
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn publication_spec(
        class: OutcomeClass,
        cancelled: bool,
    ) -> Publication {
        if cancelled {
            Publication::Cancelled
        } else {
            match class {
                OutcomeClass::Complete => Publication::PublishedComplete,
                OutcomeClass::Truncated => Publication::PublishedTruncated,
                OutcomeClass::Unavailable => Publication::Unavailable,
                OutcomeClass::Cancelled => Publication::Cancelled,
                OutcomeClass::Rejected => Publication::PublishedRejection,
            }
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == publication_spec(class, cancelled),))]
#[cfg_attr(flux, flux::sig(fn(class: OutcomeClass, cancelled: bool) -> Publication))]
pub fn publication(class: OutcomeClass, cancelled: bool) -> Publication {
    if cancelled {
        Publication::Cancelled
    } else {
        match class {
            OutcomeClass::Complete => Publication::PublishedComplete,
            OutcomeClass::Truncated => Publication::PublishedTruncated,
            OutcomeClass::Unavailable => Publication::Unavailable,
            OutcomeClass::Cancelled => Publication::Cancelled,
            OutcomeClass::Rejected => Publication::PublishedRejection,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Decision, DecisionError, OutcomeClass, ProofError, Publication, decide, proof_error,
        publication,
    };

    #[test]
    fn cancellation_precedes_every_decision_and_publication() {
        let errors = [
            None,
            Some(proof_error(ProofError::NoRevisionAtOrBefore)),
            Some(proof_error(ProofError::SnapshotIdentityMismatch)),
            Some(DecisionError::Rejected),
            Some(DecisionError::Cancelled),
        ];
        for error in errors {
            assert_eq!(decide(error, true), Decision::Cancelled);
        }
        for class in [
            OutcomeClass::Complete,
            OutcomeClass::Truncated,
            OutcomeClass::Unavailable,
            OutcomeClass::Cancelled,
            OutcomeClass::Rejected,
        ] {
            assert_eq!(publication(class, true), Publication::Cancelled);
        }
    }

    #[test]
    fn missing_revision_is_unavailable_and_other_failures_are_rejected() {
        assert_eq!(decide(None, false), Decision::Ready);
        assert_eq!(
            decide(Some(proof_error(ProofError::NoRevisionAtOrBefore)), false),
            Decision::Unavailable
        );
        for error in [
            proof_error(ProofError::MissingHistoryIdentity),
            proof_error(ProofError::SnapshotIdentityMismatch),
            proof_error(ProofError::CatalogIdentityMismatch),
            proof_error(ProofError::InvalidSnapshot),
            proof_error(ProofError::SnapshotDecode),
            proof_error(ProofError::SnapshotOutsideRetention),
            DecisionError::Rejected,
            DecisionError::Cancelled,
        ] {
            assert_eq!(decide(Some(error), false), Decision::Rejected);
        }
    }

    #[test]
    fn every_terminal_state_has_one_publication_route() {
        let cases = [
            (OutcomeClass::Complete, Publication::PublishedComplete),
            (OutcomeClass::Truncated, Publication::PublishedTruncated),
            (OutcomeClass::Unavailable, Publication::Unavailable),
            (OutcomeClass::Cancelled, Publication::Cancelled),
            (OutcomeClass::Rejected, Publication::PublishedRejection),
        ];
        for (class, expected) in cases {
            assert_eq!(publication(class, false), expected);
            assert_eq!(publication(class, true), Publication::Cancelled);
        }
    }
}

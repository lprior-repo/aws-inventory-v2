#[cfg(flux)]
extern crate flux_core;
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
pub const MAX_STATE_BYTES: usize = 16_777_216;
#[cfg_attr(inventory_verus, verus_verify)]
pub const MAX_STATE_INSTANCES: usize = 8_192;
#[cfg_attr(inventory_verus, verus_verify)]
pub const MAX_STATE_JSON_VALUES: usize = 131_072;
#[cfg_attr(inventory_verus, verus_verify)]
pub const MAX_STATE_DEPTH: usize = 127;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(kind: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnobservedReason {
    #[cfg_attr(flux, flux::variant(UnobservedReason[0]))]
    NotSupplied,
    #[cfg_attr(flux, flux::variant(UnobservedReason[1]))]
    FileAbsent,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(kind: int))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CoverageFailure<E> {
    #[cfg_attr(flux, flux::variant(CoverageFailure<E>[2]))]
    ReadFailed,
    #[cfg_attr(flux, flux::variant((usize) -> CoverageFailure<E>[3]))]
    StateTooLarge { max_bytes: usize },
    #[cfg_attr(flux, flux::variant(CoverageFailure<E>[4]))]
    AmbiguousState,
    #[cfg_attr(flux, flux::variant((usize) -> CoverageFailure<E>[5]))]
    StateExpansionLimit { max_instances: usize },
    #[cfg_attr(flux, flux::variant((usize) -> CoverageFailure<E>[6]))]
    StateComplexityLimit { max_values: usize },
    #[cfg_attr(flux, flux::variant((E) -> CoverageFailure<E>[7]))]
    InvalidState(E),
    #[cfg_attr(flux, flux::variant((usize) -> CoverageFailure<E>[9]))]
    StateDepthLimit { max_depth: usize },
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(kind: int))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TerraformCoverage<T, E> {
    #[cfg_attr(flux, flux::variant(
        (UnobservedReason[@kind]) -> TerraformCoverage<T, E>[kind]
    ))]
    Unobserved(UnobservedReason),
    #[cfg_attr(flux, flux::variant(
        (CoverageFailure<E>[@kind]) -> TerraformCoverage<T, E>[kind]
    ))]
    Failed(CoverageFailure<E>),
    #[cfg_attr(flux, flux::variant((T) -> TerraformCoverage<T, E>[8]))]
    Complete(T),
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(kind: int, len: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StateFileEvidence<'a> {
    #[cfg_attr(flux, flux::variant(StateFileEvidence[0, 0]))]
    NotSupplied,
    #[cfg_attr(flux, flux::variant(StateFileEvidence[1, 0]))]
    Absent,
    #[cfg_attr(flux, flux::variant(StateFileEvidence[2, 0]))]
    Unreadable,
    #[cfg_attr(flux, flux::variant((&[u8][@len]) -> StateFileEvidence[3, len]))]
    Readable(&'a [u8]),
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(kind: int))]
pub(super) enum PreflightRejection<E> {
    #[cfg_attr(flux, flux::variant(PreflightRejection<E>[4]))]
    Ambiguous,
    #[cfg_attr(flux, flux::variant(PreflightRejection<E>[5]))]
    ExpansionLimit,
    #[cfg_attr(flux, flux::variant(PreflightRejection<E>[6]))]
    ComplexityLimit,
    #[cfg_attr(flux, flux::variant((E) -> PreflightRejection<E>[7]))]
    Malformed(E),
    #[cfg_attr(flux, flux::variant(PreflightRejection<E>[9]))]
    DepthLimit,
}

#[cfg(inventory_verus)]
verus! {
    pub(super) open spec fn source_admission<'a, T, E>(
        evidence: StateFileEvidence<'a>,
    ) -> Result<&'a [u8], TerraformCoverage<T, E>> {
        match evidence {
            StateFileEvidence::NotSupplied =>
                Err(TerraformCoverage::Unobserved(UnobservedReason::NotSupplied)),
            StateFileEvidence::Absent =>
                Err(TerraformCoverage::Unobserved(UnobservedReason::FileAbsent)),
            StateFileEvidence::Unreadable => Err(TerraformCoverage::Failed(CoverageFailure::ReadFailed)),
            StateFileEvidence::Readable(bytes) => if bytes@.len() <= MAX_STATE_BYTES {
                Ok(bytes)
            } else {
                Err(TerraformCoverage::Failed(CoverageFailure::StateTooLarge {
                    max_bytes: MAX_STATE_BYTES,
                }))
            },
        }
    }

    pub(super) open spec fn preflight_failure<E>(
        rejection: PreflightRejection<E>,
    ) -> CoverageFailure<E> {
        match rejection {
            PreflightRejection::Ambiguous => CoverageFailure::AmbiguousState,
            PreflightRejection::ExpansionLimit => CoverageFailure::StateExpansionLimit {
                max_instances: MAX_STATE_INSTANCES,
            },
            PreflightRejection::ComplexityLimit => CoverageFailure::StateComplexityLimit {
                max_values: MAX_STATE_JSON_VALUES,
            },
            PreflightRejection::DepthLimit => CoverageFailure::StateDepthLimit {
                max_depth: MAX_STATE_DEPTH,
            },
            PreflightRejection::Malformed(error) => CoverageFailure::InvalidState(error),
        }
    }

    pub(super) open spec fn parser_result_coverage<T, E>(
        parsed: Result<T, E>,
    ) -> TerraformCoverage<T, E> {
        match parsed {
            Ok(state) => TerraformCoverage::Complete(state),
            Err(error) => TerraformCoverage::Failed(CoverageFailure::InvalidState(error)),
        }
    }
}

#[cfg_attr(flux, flux::sig(fn(len: usize) -> bool[len <= 16777216]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures admitted == (len <= MAX_STATE_BYTES),))]
fn state_size_admitted(len: usize) -> bool {
    len <= MAX_STATE_BYTES
}

#[cfg_attr(flux, flux::sig(
    fn(evidence: StateFileEvidence[@kind, @len]) -> Result<
        &[u8][len], TerraformCoverage<T, E>[kind]
    >[kind == 3 && len <= 16777216]
))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == source_admission(evidence),))]
pub(super) fn admit_source<T, E>(
    evidence: StateFileEvidence<'_>,
) -> Result<&[u8], TerraformCoverage<T, E>> {
    match evidence {
        StateFileEvidence::NotSupplied => {
            Err(TerraformCoverage::Unobserved(UnobservedReason::NotSupplied))
        }
        StateFileEvidence::Absent => {
            Err(TerraformCoverage::Unobserved(UnobservedReason::FileAbsent))
        }
        StateFileEvidence::Unreadable => {
            Err(TerraformCoverage::Failed(CoverageFailure::ReadFailed))
        }
        StateFileEvidence::Readable(bytes) => {
            if !state_size_admitted(bytes.len()) {
                return Err(TerraformCoverage::Failed(CoverageFailure::StateTooLarge {
                    max_bytes: MAX_STATE_BYTES,
                }));
            }
            Ok(bytes)
        }
    }
}

#[cfg_attr(flux, flux::sig(
    fn(rejection: PreflightRejection<E>[@kind]) ->
        TerraformCoverage<T, E>{tag: tag == kind && ((4 <= tag && tag <= 7) || tag == 9)}
))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == TerraformCoverage::Failed(preflight_failure(rejection)),
))]
pub(super) fn reject_preflight<T, E>(rejection: PreflightRejection<E>) -> TerraformCoverage<T, E> {
    let failure = match rejection {
        PreflightRejection::Ambiguous => CoverageFailure::AmbiguousState,
        PreflightRejection::ExpansionLimit => CoverageFailure::StateExpansionLimit {
            max_instances: MAX_STATE_INSTANCES,
        },
        PreflightRejection::ComplexityLimit => CoverageFailure::StateComplexityLimit {
            max_values: MAX_STATE_JSON_VALUES,
        },
        PreflightRejection::DepthLimit => CoverageFailure::StateDepthLimit {
            max_depth: MAX_STATE_DEPTH,
        },
        PreflightRejection::Malformed(error) => CoverageFailure::InvalidState(error),
    };
    TerraformCoverage::Failed(failure)
}

#[cfg_attr(flux, flux::sig(
    fn<T, E>(Result<T, E>[@valid]) -> TerraformCoverage<T, E>[if valid { 8 } else { 7 }]
))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == parser_result_coverage(parsed),
    (result is Complete) == (parsed is Ok),
    (result is Failed) == (parsed is Err),
))]
pub(super) fn coverage_from_parser_result<T, E>(parsed: Result<T, E>) -> TerraformCoverage<T, E> {
    match parsed {
        Ok(state) => TerraformCoverage::Complete(state),
        Err(error) => TerraformCoverage::Failed(CoverageFailure::InvalidState(error)),
    }
}

#[cfg(kani)]
mod verification {
    use super::super::{classify_state_source, preflight};
    use super::{
        CoverageFailure, MAX_STATE_BYTES, MAX_STATE_INSTANCES, MAX_STATE_JSON_VALUES,
        PreflightRejection, StateFileEvidence, TerraformCoverage, UnobservedReason, admit_source,
        coverage_from_parser_result, reject_preflight,
    };
    use crate::iac::terraform_state::{TfCapturedState, TfStateError};

    const EMPTY_STATE: &[u8] =
        br#"{"version":4,"serial":0,"lineage":"kani-lineage","resources":[]}"#;

    fn empty_state_is_exact(capture: &TfCapturedState, serial: u64, lineage: &str) -> bool {
        let state = capture.state();
        state.version == 4
            && state.serial == serial
            && state.lineage == lineage
            && state.resources.is_empty()
    }

    #[kani::proof]
    #[kani::unwind(128)]
    fn public_source_classification_preserves_accepted_payload_without_fallback() {
        let case: u8 = kani::any();
        let evidence = match case {
            0 => StateFileEvidence::NotSupplied,
            1 => StateFileEvidence::Absent,
            2 => StateFileEvidence::Unreadable,
            3 => StateFileEvidence::Readable(b""),
            4 => StateFileEvidence::Readable(b"{"),
            5 => StateFileEvidence::Readable(
                br#"{"version":4,"serial":0,"lineage":"kani-lineage","resources":[]"#,
            ),
            6 => StateFileEvidence::Readable(
                br#"{"version":4,"serial":0,"serial":1,"lineage":"kani-lineage","resources":[]}"#,
            ),
            _ => StateFileEvidence::Readable(EMPTY_STATE),
        };
        let result = classify_state_source(evidence);
        let exact = match case {
            0 => result == TerraformCoverage::Unobserved(UnobservedReason::NotSupplied),
            1 => result == TerraformCoverage::Unobserved(UnobservedReason::FileAbsent),
            2 => result == TerraformCoverage::Failed(CoverageFailure::ReadFailed),
            3..=5 => {
                result
                    == TerraformCoverage::Failed(CoverageFailure::InvalidState(
                        TfStateError::MalformedState,
                    ))
            }
            6 => result == TerraformCoverage::Failed(CoverageFailure::AmbiguousState),
            _ => matches!(&result, TerraformCoverage::Complete(state)
                if empty_state_is_exact(state, 0, "kani-lineage")),
        };
        assert!(exact);
        kani::cover!(case == 0 && exact, "no supplied evidence is unobserved");
        kani::cover!(case == 1 && exact, "absent file is unobserved");
        kani::cover!(case == 2 && exact, "unreadable evidence fails");
        kani::cover!(case == 3 && exact, "an empty byte slice fails");
        kani::cover!(case == 4 && exact, "an unterminated object fails");
        kani::cover!(
            case == 5 && exact,
            "removing the final brace prevents completion"
        );
        kani::cover!(
            case == 6 && exact,
            "duplicate serial fails preflight as ambiguous"
        );
        kani::cover!(
            case > 6 && exact,
            "the exact empty artifact with serial zero is complete"
        );
    }

    #[kani::proof]
    #[kani::unwind(128)]
    fn parsed_payload_is_published_or_the_original_error_is_preserved() {
        let case: u8 = kani::any();
        let (bytes, expected): (&[u8], _) = match case {
            0 => (
                br#"{"version":3,"serial":0,"lineage":"kani-lineage","resources":[]}"#,
                Err(TfStateError::UnsupportedVersion(3)),
            ),
            1 => (
                br#"{"version":5,"serial":0,"lineage":"kani-lineage","resources":[]}"#,
                Err(TfStateError::UnsupportedVersion(5)),
            ),
            2 => (
                br#"{"version":4,"serial":0,"lineage":"","resources":[]}"#,
                Err(TfStateError::InvalidIdentity),
            ),
            3 => (
                br#"{"version":4,"lineage":"kani-lineage","resources":[]}"#,
                Err(TfStateError::MalformedState),
            ),
            4 => (EMPTY_STATE, Ok((0, "kani-lineage"))),
            5 => (
                br#"{"version":4,"serial":18446744073709551615,"lineage":"kani-lineage","resources":[]}"#,
                Ok((u64::MAX, "kani-lineage")),
            ),
            6 => (
                br#"{"version":4,"serial":0,"lineage":"kani-\u2603","resources":[]}"#,
                Ok((0, "kani-☃")),
            ),
            7 => (
                br#"{"version":4,"serial":18446744073709551616,"lineage":"kani-lineage","resources":[]}"#,
                Err(TfStateError::MalformedState),
            ),
            8 => (
                br#"{"version":4,"serial":0,"resources":[]}"#,
                Err(TfStateError::MalformedState),
            ),
            _ => (
                br#"{"version":4,"serial":1,"lineage":"another-lineage","resources":[]}"#,
                Ok((1, "another-lineage")),
            ),
        };
        assert!(bytes.len() <= 96);
        let validation = preflight::inspect(bytes).map(TfCapturedState::parse_after_preflight);
        let coverage = classify_state_source(StateFileEvidence::Readable(bytes));
        let exact = match (&validation, &coverage, expected) {
            (Ok(Ok(state)), TerraformCoverage::Complete(capture), Ok((serial, lineage))) => {
                empty_state_is_exact(state, serial, lineage) && capture == state
            }
            (
                Ok(Err(error)),
                TerraformCoverage::Failed(CoverageFailure::InvalidState(reported)),
                Err(expected),
            ) => error == &expected && reported == error,
            _ => false,
        };
        assert!(exact);
        kani::cover!(case == 0 && exact, "unsupported version 3 reaches coverage");
        kani::cover!(case == 1 && exact, "unsupported version 5 reaches coverage");
        kani::cover!(
            case == 2 && exact,
            "invalid lineage is preserved as an identity error"
        );
        kani::cover!(
            case == 3 && exact,
            "missing serial is preserved as a validator error"
        );
        kani::cover!(
            case == 4 && exact,
            "supported version 4 publishes the exact capture"
        );
        kani::cover!(
            case == 5 && exact,
            "maximum serial is preserved with the same lineage"
        );
        kani::cover!(
            case == 6 && exact,
            "escaped lineage is decoded with the same serial"
        );
        kani::cover!(
            case == 7 && exact,
            "one past the maximum serial is rejected"
        );
        kani::cover!(
            case == 8 && exact,
            "missing lineage is preserved as a validator error"
        );
        kani::cover!(
            case > 8 && exact,
            "a distinct serial and lineage reach the capture"
        );
    }

    #[kani::proof]
    #[kani::unwind(128)]
    fn public_source_admission_distinguishes_byte_limit_from_one_more() {
        const BUFFER_BYTES: usize = MAX_STATE_BYTES.saturating_add(1);
        static MALFORMED: [u8; BUFFER_BYTES] = [0; BUFFER_BYTES];

        let over_limit: bool = kani::any();
        let len = if over_limit {
            BUFFER_BYTES
        } else {
            MAX_STATE_BYTES
        };
        let observed = MALFORMED
            .get(..len)
            .map(|bytes| classify_state_source(StateFileEvidence::Readable(bytes)));
        let expected = if over_limit {
            CoverageFailure::StateTooLarge {
                max_bytes: MAX_STATE_BYTES,
            }
        } else {
            CoverageFailure::InvalidState(TfStateError::MalformedState)
        };
        let exact = observed == Some(TerraformCoverage::Failed(expected));
        assert!(exact);
        kani::cover!(
            !over_limit && exact,
            "exact byte cap reaches preflight and fails as malformed"
        );
        kani::cover!(
            over_limit && exact,
            "one extra byte fails public admission as oversized"
        );
    }

    #[kani::proof]
    #[kani::unwind(128)]
    fn symbolic_evidence_checks_the_complete_result_mapping() {
        let source: u8 = kani::any();
        let payload: u64 = kani::any();
        let expected: TerraformCoverage<u64, TfStateError> = match source {
            0 => TerraformCoverage::Unobserved(UnobservedReason::NotSupplied),
            1 => TerraformCoverage::Unobserved(UnobservedReason::FileAbsent),
            2 => TerraformCoverage::Failed(CoverageFailure::ReadFailed),
            3 => TerraformCoverage::Failed(CoverageFailure::AmbiguousState),
            4 => TerraformCoverage::Failed(CoverageFailure::StateExpansionLimit {
                max_instances: MAX_STATE_INSTANCES,
            }),
            5 => TerraformCoverage::Failed(CoverageFailure::StateComplexityLimit {
                max_values: MAX_STATE_JSON_VALUES,
            }),
            6 | 8 => TerraformCoverage::Failed(CoverageFailure::InvalidState(
                TfStateError::MalformedState,
            )),
            7 => TerraformCoverage::Failed(CoverageFailure::InvalidState(
                TfStateError::UnsupportedVersion(payload),
            )),
            _ => TerraformCoverage::Complete(payload),
        };
        let exact = match source {
            0 => admit_source(StateFileEvidence::NotSupplied) == Err(expected),
            1 => admit_source(StateFileEvidence::Absent) == Err(expected),
            2 => admit_source(StateFileEvidence::Unreadable) == Err(expected),
            _ => {
                let observed = match source {
                    3 => reject_preflight(PreflightRejection::Ambiguous),
                    4 => reject_preflight(PreflightRejection::ExpansionLimit),
                    5 => reject_preflight(PreflightRejection::ComplexityLimit),
                    6 => reject_preflight(PreflightRejection::Malformed(
                        TfStateError::MalformedState,
                    )),
                    7 => {
                        coverage_from_parser_result(Err(TfStateError::UnsupportedVersion(payload)))
                    }
                    8 => coverage_from_parser_result(Err(TfStateError::MalformedState)),
                    _ => coverage_from_parser_result(Ok(payload)),
                };
                observed == expected
            }
        };
        assert!(exact);
        kani::cover!(
            source == 0 && exact,
            "not-supplied outcome maps to unobserved"
        );
        kani::cover!(source == 1 && exact, "absent outcome maps to unobserved");
        kani::cover!(
            source == 2 && exact,
            "unreadable outcome maps to read failure"
        );
        kani::cover!(
            source == 3 && exact,
            "ambiguous preflight rejection is preserved"
        );
        kani::cover!(
            source == 4 && exact,
            "preflight expansion rejection preserves the limit"
        );
        kani::cover!(
            source == 5 && exact,
            "preflight complexity rejection preserves the limit"
        );
        kani::cover!(
            source == 6 && exact,
            "malformed preflight rejection fails coverage"
        );
        kani::cover!(source == 7 && exact, "parser error payload is preserved");
        kani::cover!(
            source == 8 && exact,
            "parser malformed error fails coverage"
        );
        kani::cover!(source > 8 && exact, "published state payload is preserved");
    }
}

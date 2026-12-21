use super::decision::{assignment_admitted, evidence_class, EvidenceClass};

#[test]
fn missing_claims_resolve_to_the_missing_class_and_are_not_admitted() {
    let rank = evidence_class(false, false, false, false);
    assert_eq!(rank, EvidenceClass::Missing.rank());
    assert_eq!(rank, 4);
    assert!(!assignment_admitted(rank));
}

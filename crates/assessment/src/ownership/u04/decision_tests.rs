use super::decision::{EvidenceClass, assignment_admitted, evidence_class};

#[test]
fn missing_claims_resolve_to_the_missing_class_and_are_not_admitted() {
    let class = evidence_class(false, false, false, false);
    assert_eq!(class, EvidenceClass::Missing);
    assert_eq!(class.rank(), 4);
    assert!(!assignment_admitted(class));
}

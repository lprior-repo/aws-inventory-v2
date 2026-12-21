use super::decision::{assignment_admitted, evidence_class, EvidenceClass};

#[cfg(kani)]
#[kani::proof]
fn verified_mapping_beats_tag() {
    let class = evidence_class(true, false, true, false);
    assert_eq!(class, EvidenceClass::VerifiedMapping);
    assert!(assignment_admitted(class));
}

#[cfg(kani)]
#[kani::proof]
fn author_alone_is_not_sufficient() {
    let class = evidence_class(false, false, false, true);
    assert_eq!(class, EvidenceClass::Author);
    assert!(!assignment_admitted(class));
}

#[cfg(kani)]
#[kani::proof]
fn missing_repository_is_not_negative_or_assigned() {
    let class = evidence_class(false, false, false, false);
    assert_eq!(class, EvidenceClass::Missing);
    assert!(!assignment_admitted(class));
}

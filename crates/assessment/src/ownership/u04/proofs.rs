use super::decision::{assignment_admitted, evidence_class};

#[cfg(kani)]
#[kani::proof]
fn verified_mapping_beats_tag() {
    let class = evidence_class(true, false, true, false);
    assert_eq!(class, 0);
    assert!(assignment_admitted(class));
}

#[cfg(kani)]
#[kani::proof]
fn author_alone_is_not_sufficient() {
    let class = evidence_class(false, false, false, true);
    assert_eq!(class, 3);
    assert!(!assignment_admitted(class));
}

#[cfg(kani)]
#[kani::proof]
fn missing_repository_is_not_negative_or_assigned() {
    let class = evidence_class(false, false, false, false);
    assert_eq!(class, 4);
    assert!(!assignment_admitted(class));
}

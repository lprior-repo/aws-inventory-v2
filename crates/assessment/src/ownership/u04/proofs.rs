use super::decision::{EvidenceClass, assignment_admitted, evidence_class};

fn expected_evidence_class(mapping: bool, stack: bool, tag: bool, author: bool) -> EvidenceClass {
    if mapping {
        return EvidenceClass::VerifiedMapping;
    }
    if stack {
        return EvidenceClass::VerifiedStack;
    }
    if tag {
        return EvidenceClass::Tag;
    }
    if author {
        return EvidenceClass::Author;
    }
    EvidenceClass::Missing
}

#[cfg(kani)]
#[kani::proof]
fn symbolic_evidence_priority_admission_and_all_classes_are_reachable() {
    let mapping: bool = kani::any();
    let stack: bool = kani::any();
    let tag: bool = kani::any();
    let author: bool = kani::any();

    let class = evidence_class(mapping, stack, tag, author);
    let expected = expected_evidence_class(mapping, stack, tag, author);
    assert_eq!(class, expected);
    assert_eq!(assignment_admitted(class), mapping || stack);

    match class {
        EvidenceClass::VerifiedMapping => assert_eq!(class.rank(), 0),
        EvidenceClass::VerifiedStack => assert_eq!(class.rank(), 1),
        EvidenceClass::Tag => assert_eq!(class.rank(), 2),
        EvidenceClass::Author => assert_eq!(class.rank(), 3),
        EvidenceClass::Missing => assert_eq!(class.rank(), 4),
    }

    kani::cover!(
        class == EvidenceClass::VerifiedMapping,
        "mapping rank reachable"
    );
    kani::cover!(
        class == EvidenceClass::VerifiedStack,
        "stack rank reachable"
    );
    kani::cover!(class == EvidenceClass::Tag, "tag rank reachable");
    kani::cover!(class == EvidenceClass::Author, "author rank reachable");
    kani::cover!(class == EvidenceClass::Missing, "missing rank reachable");
}

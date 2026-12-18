#[cfg(inventory_verus)]
use vstd::prelude::*;

use super::CostDisposition;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum EvidenceKind {
    Shared,
    Exclusive,
    Partial,
    PeriodMismatch,
    Unverified,
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (evidence == EvidenceKind::Shared) ==> result == CostDisposition::Shared,
    (evidence == EvidenceKind::Exclusive) ==> result == CostDisposition::Allocated,
    (evidence == EvidenceKind::Partial || evidence == EvidenceKind::PeriodMismatch
        || evidence == EvidenceKind::Unverified)
        ==> result == CostDisposition::Unallocated,
    (result == CostDisposition::Shared) ==> evidence == EvidenceKind::Shared,
    (result == CostDisposition::Allocated) ==> evidence == EvidenceKind::Exclusive,
    (result == CostDisposition::Unallocated)
        ==> evidence == EvidenceKind::Partial
            || evidence == EvidenceKind::PeriodMismatch
            || evidence == EvidenceKind::Unverified,
))]
pub(super) fn classify(evidence: EvidenceKind) -> CostDisposition {
    match evidence {
        EvidenceKind::Shared => CostDisposition::Shared,
        EvidenceKind::Exclusive => CostDisposition::Allocated,
        EvidenceKind::Partial | EvidenceKind::PeriodMismatch | EvidenceKind::Unverified => {
            CostDisposition::Unallocated
        }
    }
}

#[cfg(inventory_verus)]
verus! {
    proof fn ownership_markers_are_distinct()
        ensures
            classify(EvidenceKind::Shared) == CostDisposition::Shared,
            classify(EvidenceKind::Exclusive) == CostDisposition::Allocated,
            classify(EvidenceKind::Partial) == CostDisposition::Unallocated,
            classify(EvidenceKind::PeriodMismatch) == CostDisposition::Unallocated,
            classify(EvidenceKind::Unverified) == CostDisposition::Unallocated,
    {
        assert(classify(EvidenceKind::Shared) == CostDisposition::Shared);
        assert(classify(EvidenceKind::Exclusive) == CostDisposition::Allocated);
        assert(classify(EvidenceKind::Partial) == CostDisposition::Unallocated);
        assert(classify(EvidenceKind::PeriodMismatch) == CostDisposition::Unallocated);
        assert(classify(EvidenceKind::Unverified) == CostDisposition::Unallocated);
    }
}

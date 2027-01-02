#[cfg(inventory_verus)]
use vstd::prelude::*;

pub use crate::evidence::status::SectionStatus;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(flux, flux::reflect)]
pub enum ScopeOutcomeClass {
    Complete,
    Partial,
    Unavailable,
    Unknown,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::reflect)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EvidenceProjection {
    pub coverage_known: bool,
    pub scope_outcomes_complete: bool,
    pub finding_evidence_complete: bool,
    pub scope_sources_linked: bool,
    pub resource_sources_linked: bool,
    pub finding_sources_linked: bool,
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn outcome_is_complete_spec(class: ScopeOutcomeClass) -> bool {
        match class {
            ScopeOutcomeClass::Complete => true,
            _ => false,
        }
    }

    pub open spec fn outcome_is_partial_spec(class: ScopeOutcomeClass) -> bool {
        match class {
            ScopeOutcomeClass::Partial => true,
            _ => false,
        }
    }

    pub open spec fn outcome_is_unavailable_spec(class: ScopeOutcomeClass) -> bool {
        match class {
            ScopeOutcomeClass::Unavailable => true,
            _ => false,
        }
    }

    pub open spec fn outcome_is_unknown_spec(class: ScopeOutcomeClass) -> bool {
        match class {
            ScopeOutcomeClass::Unknown => true,
            _ => false,
        }
    }

    pub open spec fn resource_count_valid_spec(known: bool, total: u32, observed: u32) -> bool {
        !known || observed <= total
    }

    pub open spec fn scope_counts_valid_spec(known: bool, expected: u32, complete: u32, unknown: u32) -> bool {
        !known || (complete as u64) + (unknown as u64) <= (expected as u64)
    }

    pub open spec fn resource_count_complete_spec(known: bool, total: u32, observed: u32) -> bool {
        known && observed == total
    }

    pub open spec fn scope_count_complete_spec(known: bool, expected: u32, complete: u32, unknown: u32) -> bool {
        known && complete == expected && unknown == 0
    }

    pub open spec fn finding_evidence_complete_spec(
        fresh: bool,
        reason_clear: bool,
        estimate_present: bool,
        eligibility_known: bool,
        scope_known: bool,
    ) -> bool {
        fresh && reason_clear && estimate_present && eligibility_known && scope_known
    }

    pub open spec fn coverage_counts_valid_spec(
        eligible: (bool, u32, u32),
        defaults: (bool, u32, u32),
        scopes: (bool, u32, u32, u32),
    ) -> bool {
        resource_count_valid_spec(eligible.0, eligible.1, eligible.2)
            && resource_count_valid_spec(defaults.0, defaults.1, defaults.2)
            && scope_counts_valid_spec(scopes.0, scopes.1, scopes.2, scopes.3)
    }

    pub open spec fn coverage_complete_spec(
        eligible: (bool, u32, u32),
        defaults: (bool, u32, u32),
        scopes: (bool, u32, u32, u32),
    ) -> bool {
        resource_count_complete_spec(eligible.0, eligible.1, eligible.2)
            && resource_count_complete_spec(defaults.0, defaults.1, defaults.2)
            && scope_count_complete_spec(scopes.0, scopes.1, scopes.2, scopes.3)
    }

    pub open spec fn render_green_spec(status: SectionStatus, complete: bool, evidence_complete: bool) -> bool {
        section_is_complete(status) && complete && evidence_complete
    }

    pub open spec fn admission_decision_spec(is_complete: bool, counts_valid: bool, complete: bool) -> bool {
        counts_valid && (!is_complete || complete)
    }

    pub open spec fn section_admissible_spec(
        status: SectionStatus,
        eligible: (bool, u32, u32),
        defaults: (bool, u32, u32),
        scopes: (bool, u32, u32, u32),
        evidence_complete: bool,
    ) -> bool {
        coverage_counts_valid_spec(eligible, defaults, scopes)
            && (!section_is_complete(status)
                || (coverage_complete_spec(eligible, defaults, scopes) && evidence_complete))
    }

    pub open spec fn evidence_projection_complete_spec(
        coverage_known: bool,
        scope_outcomes_complete: bool,
        finding_evidence_complete: bool,
        scope_sources_linked: bool,
        resource_sources_linked: bool,
        finding_sources_linked: bool,
    ) -> bool {
        coverage_known
            && scope_outcomes_complete
            && finding_evidence_complete
            && scope_sources_linked
            && resource_sources_linked
            && finding_sources_linked
    }
}

#[cfg_attr(flux, flux::sig(fn(class: ScopeOutcomeClass) -> bool[class == ScopeOutcomeClass::Complete]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(complete => ensures complete == outcome_is_complete_spec(class)))]
pub fn outcome_is_complete(class: ScopeOutcomeClass) -> bool {
    matches!(class, ScopeOutcomeClass::Complete)
}

#[cfg_attr(flux, flux::sig(fn(class: ScopeOutcomeClass) -> bool[class == ScopeOutcomeClass::Partial]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(partial => ensures partial == outcome_is_partial_spec(class)))]
pub fn outcome_is_partial(class: ScopeOutcomeClass) -> bool {
    matches!(class, ScopeOutcomeClass::Partial)
}

#[cfg_attr(flux, flux::sig(fn(class: ScopeOutcomeClass) -> bool[class == ScopeOutcomeClass::Unavailable]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(unavailable => ensures unavailable == outcome_is_unavailable_spec(class)))]
pub fn outcome_is_unavailable(class: ScopeOutcomeClass) -> bool {
    matches!(class, ScopeOutcomeClass::Unavailable)
}

#[cfg_attr(flux, flux::sig(fn(class: ScopeOutcomeClass) -> bool[class == ScopeOutcomeClass::Unknown]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(unknown => ensures unknown == outcome_is_unknown_spec(class)))]
pub fn outcome_is_unknown(class: ScopeOutcomeClass) -> bool {
    matches!(class, ScopeOutcomeClass::Unknown)
}

#[cfg_attr(flux, flux::sig(fn(known: bool, total: u32, observed: u32) -> bool[!known || observed <= total]))]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures valid == resource_count_valid_spec(known, total, observed)))]
fn resource_count_valid(known: bool, total: u32, observed: u32) -> bool {
    !known || observed <= total
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(known: bool, expected: u32, complete: u32, unknown: u32) -> bool[!known || complete + unknown <= expected]))]
#[cfg_attr(inventory_verus, verus_spec(fits => ensures fits == scope_counts_valid_spec(known, expected, complete, unknown)))]
fn scope_counts_valid(known: bool, expected: u32, complete: u32, unknown: u32) -> bool {
    !known || matches!(complete.checked_add(unknown), Some(total) if total <= expected)
}

#[cfg_attr(flux, flux::sig(fn(known: bool, total: u32, observed: u32) -> bool[known && observed == total]))]
#[cfg_attr(inventory_verus, verus_spec(complete => ensures complete == resource_count_complete_spec(known, total, observed)))]
fn resource_count_complete(known: bool, total: u32, observed: u32) -> bool {
    known && observed == total
}

#[cfg_attr(flux, flux::sig(fn(known: bool, expected: u32, complete: u32, unknown: u32) -> bool[known && complete == expected && unknown == 0]))]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures valid == scope_count_complete_spec(known, expected, complete, unknown)))]
fn scope_count_complete(known: bool, expected: u32, complete: u32, unknown: u32) -> bool {
    known && complete == expected && unknown == 0
}

#[cfg_attr(flux, flux::sig(fn(fresh: bool, reason_clear: bool, estimate_present: bool, eligibility_known: bool, scope_known: bool) -> bool[fresh && reason_clear && estimate_present && eligibility_known && scope_known]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(complete => ensures
    complete == finding_evidence_complete_spec(fresh, reason_clear, estimate_present, eligibility_known, scope_known),
))]
pub(crate) fn finding_evidence_complete(
    fresh: bool,
    reason_clear: bool,
    estimate_present: bool,
    eligibility_known: bool,
    scope_known: bool,
) -> bool {
    fresh && reason_clear && estimate_present && eligibility_known && scope_known
}

#[cfg_attr(flux, flux::sig(fn(
    eligible: (bool[@eligible_known], u32[@eligible_total], u32[@eligible_observed]),
    defaults: (bool[@defaults_known], u32[@defaults_total], u32[@defaults_observed]),
    scopes: (bool[@scopes_known], u32[@scopes_expected], u32[@scopes_complete], u32[@scopes_unknown]),
) -> bool[
    (!eligible_known || eligible_observed <= eligible_total)
    && (!defaults_known || defaults_observed <= defaults_total)
    && (!scopes_known || (scopes_complete <= scopes_expected && if scopes_complete <= scopes_expected { scopes_unknown <= scopes_expected - scopes_complete } else { false }))
]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures
    valid == coverage_counts_valid_spec(eligible, defaults, scopes),
))]
pub fn coverage_counts_valid(
    eligible: (bool, u32, u32),
    defaults: (bool, u32, u32),
    scopes: (bool, u32, u32, u32),
) -> bool {
    resource_count_valid(eligible.0, eligible.1, eligible.2)
        && resource_count_valid(defaults.0, defaults.1, defaults.2)
        && scope_counts_valid(scopes.0, scopes.1, scopes.2, scopes.3)
}

#[cfg_attr(flux, flux::sig(fn(
    eligible: (bool[@eligible_known], u32[@eligible_total], u32[@eligible_observed]),
    defaults: (bool[@defaults_known], u32[@defaults_total], u32[@defaults_observed]),
    scopes: (bool[@scopes_known], u32[@scopes_expected], u32[@scopes_complete], u32[@scopes_unknown]),
) -> bool[
    eligible_known
    && eligible_observed == eligible_total
    && defaults_known
    && defaults_observed == defaults_total
    && scopes_known
    && scopes_complete == scopes_expected
    && scopes_unknown == 0
]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(complete => ensures
    complete == coverage_complete_spec(eligible, defaults, scopes),
))]
pub fn coverage_complete(
    eligible: (bool, u32, u32),
    defaults: (bool, u32, u32),
    scopes: (bool, u32, u32, u32),
) -> bool {
    resource_count_complete(eligible.0, eligible.1, eligible.2)
        && resource_count_complete(defaults.0, defaults.1, defaults.2)
        && scope_count_complete(scopes.0, scopes.1, scopes.2, scopes.3)
}

#[cfg_attr(flux, flux::sig(fn(projection: EvidenceProjection) -> bool[
    projection.coverage_known
        && projection.scope_outcomes_complete
        && projection.finding_evidence_complete
        && projection.scope_sources_linked
        && projection.resource_sources_linked
        && projection.finding_sources_linked
]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(complete => ensures
    complete == evidence_projection_complete_spec(
        projection.coverage_known,
        projection.scope_outcomes_complete,
        projection.finding_evidence_complete,
        projection.scope_sources_linked,
        projection.resource_sources_linked,
        projection.finding_sources_linked,
    ),
))]
pub fn evidence_projection_complete(projection: EvidenceProjection) -> bool {
    projection.coverage_known
        && projection.scope_outcomes_complete
        && projection.finding_evidence_complete
        && projection.scope_sources_linked
        && projection.resource_sources_linked
        && projection.finding_sources_linked
}

#[cfg(inventory_verus)]
verus! {
    pub proof fn evidence_projection_requires_every_roundtrip(
        coverage_known: bool,
        scope_outcomes_complete: bool,
        finding_evidence_complete: bool,
        scope_sources_linked: bool,
        resource_sources_linked: bool,
        finding_sources_linked: bool,
    )
        ensures
            !evidence_projection_complete_spec(
                coverage_known,
                scope_outcomes_complete,
                finding_evidence_complete,
                scope_sources_linked,
                resource_sources_linked,
                finding_sources_linked,
            ) || coverage_known,
            !evidence_projection_complete_spec(
                coverage_known,
                scope_outcomes_complete,
                finding_evidence_complete,
                scope_sources_linked,
                resource_sources_linked,
                finding_sources_linked,
            ) || scope_outcomes_complete,
            !evidence_projection_complete_spec(
                coverage_known,
                scope_outcomes_complete,
                finding_evidence_complete,
                scope_sources_linked,
                resource_sources_linked,
                finding_sources_linked,
            ) || finding_evidence_complete,
            !evidence_projection_complete_spec(
                coverage_known,
                scope_outcomes_complete,
                finding_evidence_complete,
                scope_sources_linked,
                resource_sources_linked,
                finding_sources_linked,
            ) || scope_sources_linked,
            !evidence_projection_complete_spec(
                coverage_known,
                scope_outcomes_complete,
                finding_evidence_complete,
                scope_sources_linked,
                resource_sources_linked,
                finding_sources_linked,
            ) || resource_sources_linked,
            !evidence_projection_complete_spec(
                coverage_known,
                scope_outcomes_complete,
                finding_evidence_complete,
                scope_sources_linked,
                resource_sources_linked,
                finding_sources_linked,
            ) || finding_sources_linked,
    {
        assert(evidence_projection_complete_spec(
            coverage_known,
            scope_outcomes_complete,
            finding_evidence_complete,
            scope_sources_linked,
            resource_sources_linked,
            finding_sources_linked,
        ) == (coverage_known
            && scope_outcomes_complete
            && finding_evidence_complete
            && scope_sources_linked
            && resource_sources_linked
            && finding_sources_linked));
    }
}

#[cfg(kani)]
mod evidence_projection_proofs {
    use super::{EvidenceProjection, evidence_projection_complete};

    fn complete_projection() -> EvidenceProjection {
        EvidenceProjection {
            coverage_known: true,
            scope_outcomes_complete: true,
            finding_evidence_complete: true,
            scope_sources_linked: true,
            resource_sources_linked: true,
            finding_sources_linked: true,
        }
    }

    #[kani::proof]
    fn evidence_projection_requires_all_roundtrips() {
        let coverage_known: bool = kani::any();
        let scope_outcomes_complete: bool = kani::any();
        let finding_evidence_complete: bool = kani::any();
        let scope_sources_linked: bool = kani::any();
        let resource_sources_linked: bool = kani::any();
        let finding_sources_linked: bool = kani::any();
        let projection = EvidenceProjection {
            coverage_known,
            scope_outcomes_complete,
            finding_evidence_complete,
            scope_sources_linked,
            resource_sources_linked,
            finding_sources_linked,
        };
        let complete = evidence_projection_complete(projection);
        assert_eq!(
            complete,
            coverage_known
                && scope_outcomes_complete
                && finding_evidence_complete
                && scope_sources_linked
                && resource_sources_linked
                && finding_sources_linked,
        );
        assert!(!evidence_projection_complete(EvidenceProjection {
            coverage_known: false,
            ..complete_projection()
        }));
        assert!(!evidence_projection_complete(EvidenceProjection {
            scope_outcomes_complete: false,
            ..complete_projection()
        }));
        assert!(!evidence_projection_complete(EvidenceProjection {
            finding_evidence_complete: false,
            ..complete_projection()
        }));
        assert!(!evidence_projection_complete(EvidenceProjection {
            scope_sources_linked: false,
            ..complete_projection()
        }));
        assert!(!evidence_projection_complete(EvidenceProjection {
            resource_sources_linked: false,
            ..complete_projection()
        }));
        assert!(!evidence_projection_complete(EvidenceProjection {
            finding_sources_linked: false,
            ..complete_projection()
        }));
        assert!(evidence_projection_complete(complete_projection()));
        kani::cover!(complete);
        kani::cover!(!coverage_known);
        kani::cover!(!scope_outcomes_complete);
        kani::cover!(!finding_evidence_complete);
        kani::cover!(!scope_sources_linked);
        kani::cover!(!resource_sources_linked);
        kani::cover!(!finding_sources_linked);
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(status: SectionStatus, complete: bool, evidence_complete: bool) -> bool[status == SectionStatus::Complete && complete && evidence_complete]))]
#[cfg_attr(inventory_verus, verus_spec(green => ensures
    green == render_green_spec(status, complete, evidence_complete),
    section_is_unavailable(status) ==> !green,
))]
pub fn render_green(status: SectionStatus, complete: bool, evidence_complete: bool) -> bool {
    matches!(status, SectionStatus::Complete) && complete && evidence_complete
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(is_complete: bool, counts_valid: bool, complete: bool) -> bool[counts_valid && (!is_complete || complete)]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == admission_decision_spec(is_complete, counts_valid, complete),
))]
pub fn admission_decision(is_complete: bool, counts_valid: bool, complete: bool) -> bool {
    counts_valid && (!is_complete || complete)
}

#[cfg_attr(flux, flux::sig(fn(
    status: SectionStatus,
    eligible: (bool[@eligible_known], u32[@eligible_total], u32[@eligible_observed]),
    defaults: (bool[@defaults_known], u32[@defaults_total], u32[@defaults_observed]),
    scopes: (bool[@scopes_known], u32[@scopes_expected], u32[@scopes_complete], u32[@scopes_unknown]),
    evidence_complete: bool,
) -> bool[
    (!eligible_known || eligible_observed <= eligible_total)
    && (!defaults_known || defaults_observed <= defaults_total)
    && (!scopes_known || (scopes_complete <= scopes_expected && if scopes_complete <= scopes_expected { scopes_unknown <= scopes_expected - scopes_complete } else { false }))
    && (!(status == SectionStatus::Complete)
        || (eligible_known && eligible_observed == eligible_total
            && defaults_known && defaults_observed == defaults_total
            && scopes_known && scopes_complete == scopes_expected && scopes_unknown == 0
            && evidence_complete))
]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == section_admissible_spec(status, eligible, defaults, scopes, evidence_complete),
))]
pub fn section_admissible(
    status: SectionStatus,
    eligible: (bool, u32, u32),
    defaults: (bool, u32, u32),
    scopes: (bool, u32, u32, u32),
    evidence_complete: bool,
) -> bool {
    let counts_valid = coverage_counts_valid(eligible, defaults, scopes);
    let complete = coverage_complete(eligible, defaults, scopes);
    admission_decision(
        matches!(status, SectionStatus::Complete),
        counts_valid,
        complete && evidence_complete,
    )
}

#[cfg(inventory_verus)]
verus! {
    pub proof fn scope_outcome_classes_are_disjoint(class: ScopeOutcomeClass)
        ensures
            !(outcome_is_complete_spec(class) && outcome_is_partial_spec(class)),
            !(outcome_is_complete_spec(class) && outcome_is_unavailable_spec(class)),
            !(outcome_is_complete_spec(class) && outcome_is_unknown_spec(class)),
            !(outcome_is_partial_spec(class) && outcome_is_unavailable_spec(class)),
            !(outcome_is_partial_spec(class) && outcome_is_unknown_spec(class)),
            !(outcome_is_unavailable_spec(class) && outcome_is_unknown_spec(class)),
    {
        assert(!(outcome_is_complete_spec(class) && outcome_is_partial_spec(class)));
        assert(!(outcome_is_complete_spec(class) && outcome_is_unavailable_spec(class)));
        assert(!(outcome_is_complete_spec(class) && outcome_is_unknown_spec(class)));
        assert(!(outcome_is_partial_spec(class) && outcome_is_unavailable_spec(class)));
        assert(!(outcome_is_partial_spec(class) && outcome_is_unknown_spec(class)));
        assert(!(outcome_is_unavailable_spec(class) && outcome_is_unknown_spec(class)));
    }

    pub proof fn complete_scope_outcome_has_only_complete_count()
        ensures
            outcome_is_complete_spec(ScopeOutcomeClass::Complete),
            !outcome_is_partial_spec(ScopeOutcomeClass::Complete),
            !outcome_is_unavailable_spec(ScopeOutcomeClass::Complete),
            !outcome_is_unknown_spec(ScopeOutcomeClass::Complete),
    {
        assert(outcome_is_complete_spec(ScopeOutcomeClass::Complete));
        assert(!outcome_is_partial_spec(ScopeOutcomeClass::Complete));
        assert(!outcome_is_unavailable_spec(ScopeOutcomeClass::Complete));
        assert(!outcome_is_unknown_spec(ScopeOutcomeClass::Complete));
    }

    pub proof fn partial_scope_outcome_has_only_partial_count()
        ensures
            !outcome_is_complete_spec(ScopeOutcomeClass::Partial),
            outcome_is_partial_spec(ScopeOutcomeClass::Partial),
            !outcome_is_unavailable_spec(ScopeOutcomeClass::Partial),
            !outcome_is_unknown_spec(ScopeOutcomeClass::Partial),
    {
        assert(!outcome_is_complete_spec(ScopeOutcomeClass::Partial));
        assert(outcome_is_partial_spec(ScopeOutcomeClass::Partial));
        assert(!outcome_is_unavailable_spec(ScopeOutcomeClass::Partial));
        assert(!outcome_is_unknown_spec(ScopeOutcomeClass::Partial));
    }

    pub proof fn unavailable_scope_outcome_has_only_unavailable_count()
        ensures
            !outcome_is_complete_spec(ScopeOutcomeClass::Unavailable),
            !outcome_is_partial_spec(ScopeOutcomeClass::Unavailable),
            outcome_is_unavailable_spec(ScopeOutcomeClass::Unavailable),
            !outcome_is_unknown_spec(ScopeOutcomeClass::Unavailable),
    {
        assert(!outcome_is_complete_spec(ScopeOutcomeClass::Unavailable));
        assert(!outcome_is_partial_spec(ScopeOutcomeClass::Unavailable));
        assert(outcome_is_unavailable_spec(ScopeOutcomeClass::Unavailable));
        assert(!outcome_is_unknown_spec(ScopeOutcomeClass::Unavailable));
    }

    pub proof fn unknown_scope_outcome_has_only_unknown_count()
        ensures
            !outcome_is_complete_spec(ScopeOutcomeClass::Unknown),
            !outcome_is_partial_spec(ScopeOutcomeClass::Unknown),
            !outcome_is_unavailable_spec(ScopeOutcomeClass::Unknown),
            outcome_is_unknown_spec(ScopeOutcomeClass::Unknown),
    {
        assert(!outcome_is_complete_spec(ScopeOutcomeClass::Unknown));
        assert(!outcome_is_partial_spec(ScopeOutcomeClass::Unknown));
        assert(!outcome_is_unavailable_spec(ScopeOutcomeClass::Unknown));
        assert(outcome_is_unknown_spec(ScopeOutcomeClass::Unknown));
    }

    pub proof fn unavailable_never_renders_green(complete: bool)
        ensures !render_green_spec(SectionStatus::Unavailable, complete, false)
    {
        assert(!section_is_complete(SectionStatus::Unavailable));
    }

    pub proof fn incomplete_evidence_never_renders_green(complete: bool)
        ensures !render_green_spec(SectionStatus::Complete, complete, false)
    {
        assert(!render_green_spec(SectionStatus::Complete, complete, false));
    }

    pub proof fn empty_deployment_scope_gap_is_not_complete(
        expected_scopes: u32,
        complete_scopes: u32,
        unknown_scopes: u32,
    )
        requires
            expected_scopes > 0,
            complete_scopes == 0,
            unknown_scopes == expected_scopes,
            section_admissible_spec(
                SectionStatus::Partial,
                (true, 0, 0),
                (true, 0, 0),
                (true, expected_scopes, complete_scopes, unknown_scopes),
                false,
            ),
        ensures
            !coverage_complete_spec(
                (true, 0, 0),
                (true, 0, 0),
                (true, expected_scopes, complete_scopes, unknown_scopes),
            ),
            !render_green_spec(SectionStatus::Partial, false, false),
    {
        assert(!coverage_complete_spec(
            (true, 0, 0),
            (true, 0, 0),
            (true, expected_scopes, complete_scopes, unknown_scopes),
        ));
    }

    pub proof fn complete_finding_evidence_is_field_sensitive(
        fresh: bool,
        reason_clear: bool,
        estimate_present: bool,
        eligibility_known: bool,
        scope_known: bool,
    )
        ensures
            finding_evidence_complete_spec(
                fresh, reason_clear, estimate_present, eligibility_known, scope_known,
            ) == (fresh && reason_clear && estimate_present && eligibility_known && scope_known),
    {
        assert(finding_evidence_complete_spec(
            fresh, reason_clear, estimate_present, eligibility_known, scope_known,
        ) == (fresh && reason_clear && estimate_present && eligibility_known && scope_known));
    }

    pub proof fn complete_finding_evidence_rejects_each_unresolved_property(
        fresh: bool,
        reason_clear: bool,
        estimate_present: bool,
        eligibility_known: bool,
        scope_known: bool,
    )
        ensures
            !finding_evidence_complete_spec(false, reason_clear, estimate_present, eligibility_known, scope_known),
            !finding_evidence_complete_spec(fresh, false, estimate_present, eligibility_known, scope_known),
            !finding_evidence_complete_spec(fresh, reason_clear, false, eligibility_known, scope_known),
            !finding_evidence_complete_spec(fresh, reason_clear, estimate_present, false, scope_known),
            !finding_evidence_complete_spec(fresh, reason_clear, estimate_present, eligibility_known, false),
    {
        assert(!finding_evidence_complete_spec(false, reason_clear, estimate_present, eligibility_known, scope_known));
        assert(!finding_evidence_complete_spec(fresh, false, estimate_present, eligibility_known, scope_known));
        assert(!finding_evidence_complete_spec(fresh, reason_clear, false, eligibility_known, scope_known));
        assert(!finding_evidence_complete_spec(fresh, reason_clear, estimate_present, false, scope_known));
        assert(!finding_evidence_complete_spec(fresh, reason_clear, estimate_present, eligibility_known, false));
    }

    pub proof fn complete_section_requires_exact_coverage(
        eligible: u32,
        defaults: u32,
        expected_scopes: u32,
        observed: u32,
        observed_defaults: u32,
        complete_scopes: u32,
        unknown_scopes: u32,
    )
        requires section_admissible_spec(
            SectionStatus::Complete,
            (true, eligible, observed),
            (true, defaults, observed_defaults),
            (true, expected_scopes, complete_scopes, unknown_scopes),
            true,
        ),
        ensures
            observed == eligible,
            observed_defaults == defaults,
            complete_scopes == expected_scopes,
            unknown_scopes == 0,
            render_green_spec(
                SectionStatus::Complete,
                coverage_complete_spec(
                    (true, eligible, observed),
                    (true, defaults, observed_defaults),
                    (true, expected_scopes, complete_scopes, unknown_scopes),
                ),
                true,
            ),
    {
        assert(coverage_complete_spec(
            (true, eligible, observed),
            (true, defaults, observed_defaults),
            (true, expected_scopes, complete_scopes, unknown_scopes),
        ));
        assert(observed == eligible);
        assert(observed_defaults == defaults);
        assert(complete_scopes == expected_scopes);
        assert(unknown_scopes == 0);
    }
}

#[cfg(kani)]
mod kani_proofs {
    use super::{
        ScopeOutcomeClass, SectionStatus, coverage_complete, coverage_counts_valid,
        finding_evidence_complete, outcome_is_complete, outcome_is_partial, outcome_is_unavailable,
        outcome_is_unknown, render_green, section_admissible,
    };

    #[kani::proof]
    fn complete_finding_requires_each_evidence_quality_field() {
        let fresh: bool = kani::any();
        let reason_clear: bool = kani::any();
        let estimate_present: bool = kani::any();
        let eligibility_known: bool = kani::any();
        let scope_known: bool = kani::any();
        let complete = finding_evidence_complete(
            fresh,
            reason_clear,
            estimate_present,
            eligibility_known,
            scope_known,
        );
        assert_eq!(
            complete,
            fresh && reason_clear && estimate_present && eligibility_known && scope_known,
        );
        assert!(!finding_evidence_complete(false, true, true, true, true));
        assert!(!finding_evidence_complete(true, false, true, true, true));
        assert!(!finding_evidence_complete(true, true, false, true, true));
        assert!(!finding_evidence_complete(true, true, true, false, true));
        assert!(!finding_evidence_complete(true, true, true, true, false));
        assert!(finding_evidence_complete(true, true, true, true, true));
        kani::cover!(fresh && reason_clear && estimate_present && eligibility_known && scope_known);
        kani::cover!(
            !fresh && reason_clear && estimate_present && eligibility_known && scope_known
        );
        kani::cover!(
            fresh && !reason_clear && estimate_present && eligibility_known && scope_known
        );
        kani::cover!(
            fresh && reason_clear && !estimate_present && eligibility_known && scope_known
        );
        kani::cover!(
            fresh && reason_clear && estimate_present && !eligibility_known && scope_known
        );
        kani::cover!(
            fresh && reason_clear && estimate_present && eligibility_known && !scope_known
        );
    }

    #[kani::proof]
    fn every_scope_outcome_class_counts_in_exactly_one_bucket() {
        let selected: u8 = kani::any();
        let class = match selected {
            0 => ScopeOutcomeClass::Complete,
            1 => ScopeOutcomeClass::Partial,
            2 => ScopeOutcomeClass::Unavailable,
            _ => ScopeOutcomeClass::Unknown,
        };
        let buckets = [
            outcome_is_complete(class),
            outcome_is_partial(class),
            outcome_is_unavailable(class),
            outcome_is_unknown(class),
        ];
        assert_eq!(buckets.iter().filter(|bucket| **bucket).count(), 1);
        assert_eq!(buckets[0], selected == 0);
        assert_eq!(buckets[1], selected == 1);
        assert_eq!(buckets[2], selected == 2);
        assert_eq!(buckets[3], selected >= 3);
        kani::cover!(selected == 0);
        kani::cover!(selected == 1);
        kani::cover!(selected == 2);
        kani::cover!(selected >= 3);
    }

    #[kani::proof]
    fn every_section_status_preserves_unavailable_red_boundary() {
        let selected: u8 = kani::any();
        let status = match selected {
            0 => SectionStatus::Unknown,
            1 => SectionStatus::Complete,
            2 => SectionStatus::Partial,
            _ => SectionStatus::Unavailable,
        };
        let green = render_green(status, true, true);
        if status != SectionStatus::Complete {
            assert!(!green);
        }
        if green {
            assert_eq!(status, SectionStatus::Complete);
        }
        kani::cover!(selected == 0);
        kani::cover!(selected == 1);
        kani::cover!(selected == 2);
        kani::cover!(selected > 2);
    }

    #[kani::proof]
    fn small_scope_counts_require_exact_complete_coverage() {
        let expected: u8 = kani::any();
        let complete: u8 = kani::any();
        let unknown: u8 = kani::any();
        kani::assume(expected <= 2 && complete <= 2 && unknown <= 2);
        let (expected, complete, unknown) =
            (u32::from(expected), u32::from(complete), u32::from(unknown));
        let is_complete = coverage_complete(
            (true, 0, 0),
            (true, 0, 0),
            (true, expected, complete, unknown),
        );
        let accepted = section_admissible(
            SectionStatus::Complete,
            (true, 0, 0),
            (true, 0, 0),
            (true, expected, complete, unknown),
            true,
        );
        if accepted {
            assert!(is_complete);
        }
        if is_complete {
            assert!(accepted);
            assert_eq!(complete, expected);
            assert_eq!(unknown, 0);
        }
        kani::cover!(expected == 0 && complete == 0 && unknown == 0);
        kani::cover!(expected == 1 && complete == 1 && unknown == 0);
        kani::cover!(expected == 1 && complete == 0 && unknown == 1);
    }

    #[kani::proof]
    fn bounded_denominators_reject_adjacent_overcounts_and_preserve_unknowns() {
        let eligible: u8 = kani::any();
        let observed: u8 = kani::any();
        let defaults: u8 = kani::any();
        let observed_defaults: u8 = kani::any();
        let scopes: u8 = kani::any();
        let complete: u8 = kani::any();
        let unknown: u8 = kani::any();
        kani::assume(
            eligible <= 2
                && observed <= 2
                && defaults <= 2
                && observed_defaults <= 2
                && scopes <= 2
                && complete <= 2
                && unknown <= 2,
        );
        let (eligible, observed, defaults, observed_defaults, scopes, complete, unknown) = (
            u32::from(eligible),
            u32::from(observed),
            u32::from(defaults),
            u32::from(observed_defaults),
            u32::from(scopes),
            u32::from(complete),
            u32::from(unknown),
        );
        let valid = coverage_counts_valid(
            (true, eligible, observed),
            (true, defaults, observed_defaults),
            (true, scopes, complete, unknown),
        );
        assert_eq!(
            valid,
            observed <= eligible
                && observed_defaults <= defaults
                && complete <= scopes
                && unknown <= scopes.saturating_sub(complete),
        );
        kani::cover!(eligible == 1 && observed == 1 && defaults == 0 && observed_defaults == 0);
        kani::cover!(eligible == 1 && observed == 2);
        kani::cover!(defaults == 1 && observed_defaults == 2);
        assert!(coverage_counts_valid(
            (true, 0, 0),
            (true, 1, 1),
            (true, 0, 0, 0)
        ));
        kani::cover!(eligible == 0 && observed == 0 && defaults == 1 && observed_defaults == 1);
        kani::cover!(scopes == 1 && complete == 1 && unknown == 0);
        kani::cover!(scopes == 1 && complete == 2);
    }

    #[kani::proof]
    fn empty_deployment_scope_gap_and_invalid_adjacent_values_reject() {
        let complete_section = section_admissible(
            SectionStatus::Complete,
            (true, 0, 0),
            (true, 0, 0),
            (true, 1, 0, 1),
            false,
        );
        assert!(!complete_section);
        assert!(!render_green(
            SectionStatus::Complete,
            coverage_complete((true, 0, 0), (true, 0, 0), (true, 1, 0, 1)),
            false,
        ));
        kani::cover!(!complete_section);

        let resolved_scope = section_admissible(
            SectionStatus::Complete,
            (true, 0, 0),
            (true, 0, 0),
            (true, 1, 1, 0),
            true,
        );
        assert!(resolved_scope);
        assert!(render_green(
            SectionStatus::Complete,
            coverage_complete((true, 0, 0), (true, 0, 0), (true, 1, 1, 0)),
            true,
        ));
        kani::cover!(resolved_scope);

        assert!(!section_admissible(
            SectionStatus::Complete,
            (true, 0, 1),
            (true, 0, 0),
            (true, 1, 1, 0),
            true,
        ));
        assert!(!section_admissible(
            SectionStatus::Complete,
            (true, 0, 0),
            (true, 0, 0),
            (true, 1, 2, 0),
            true,
        ));
        assert!(!section_admissible(
            SectionStatus::Complete,
            (true, 0, 0),
            (true, 0, 0),
            (true, 1, 1, 1),
            true,
        ));
    }
}

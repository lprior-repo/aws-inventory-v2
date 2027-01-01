#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(flux)]
extern crate flux_alloc;
#[cfg(flux)]
extern crate flux_core;
#[cfg(inventory_verus)]
use vstd::prelude::*;

macro_rules! serverless_kinds {
    ($($item:item)*) => {
        $(
            #[cfg(inventory_verus)]
            verus! { $item }
            #[cfg(not(inventory_verus))]
            $item
        )*
    };
}

serverless_kinds! {
    pub const FUNCTION_KIND: &str = "AWS::Lambda::Function";
    pub const ALIAS_KIND: &str = "AWS::Lambda::Alias";
    pub const VERSION_KIND: &str = "AWS::Lambda::Version";
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn is_function_kind_spec(kind: &str) -> bool {
        kind@ == "AWS::Lambda::Function"@
    }

    pub open spec fn is_lambda_invocation_kind_spec(kind: &str) -> bool {
        is_function_kind_spec(kind)
            || kind@ == "AWS::Lambda::Alias"@
            || kind@ == "AWS::Lambda::Version"@
    }

    pub open spec fn is_trigger_relation_spec(relation: &str) -> bool {
        relation@ == "TRIGGERS"@
    }

    pub open spec fn is_downstream_relation_spec(relation: &str) -> bool {
        relation@ == "WRITES_TO"@ || relation@ == "DELIVERS_TO"@
    }

    pub open spec fn incoming_relationship_admitted_spec(
        relation: &str,
        may_target_function: bool,
        may_target_invocation: bool,
    ) -> bool {
        is_trigger_relation_spec(relation) || may_target_function || may_target_invocation
    }

    pub open spec fn reference_may_be_function_spec(
        target_kind: &str,
        candidate_kinds: &[&str],
    ) -> bool {
        is_function_kind_spec(target_kind)
            || exists|index: int| #![trigger is_function_kind_spec(candidate_kinds@[index])]
                0 <= index < candidate_kinds@.len()
                    && is_function_kind_spec(candidate_kinds@[index])
    }

    pub open spec fn reference_may_be_invocation_target_spec(
        target_kind: &str,
        candidate_kinds: &[&str],
    ) -> bool {
        is_lambda_invocation_kind_spec(target_kind)
            || exists|index: int| #![trigger is_lambda_invocation_kind_spec(candidate_kinds@[index])]
                0 <= index < candidate_kinds@.len()
                    && is_lambda_invocation_kind_spec(candidate_kinds@[index])
    }

    pub open spec fn incoming_reference_admitted_spec(
        relation: &str,
        target_kind: &str,
        candidate_kinds: &[&str],
    ) -> bool {
        incoming_relationship_admitted_spec(
            relation,
            reference_may_be_function_spec(target_kind, candidate_kinds),
            reference_may_be_invocation_target_spec(target_kind, candidate_kinds),
        )
    }

    pub open spec fn downstream_relationship_admitted_spec(
        source_is_function: bool,
        relation: &str,
    ) -> bool {
        source_is_function && is_downstream_relation_spec(relation)
    }

    pub open spec fn resolved_function_trigger_admitted_spec(
        relation: &str,
        target_kind: &str,
    ) -> bool {
        is_trigger_relation_spec(relation) && is_lambda_invocation_kind_spec(target_kind)
    }

    pub open spec fn unresolved_reference_may_match_spec(
        account_matches: bool,
        region_matches: bool,
        function_is_invocation_target: bool,
        kind_matches: bool,
        id_matches: bool,
        no_invocation_candidates: bool,
    ) -> bool {
        account_matches && region_matches && function_is_invocation_target && id_matches
            && (kind_matches || no_invocation_candidates)
    }

    pub open spec fn trigger_state_spec(
        coverage_complete: bool,
        verified_observed: bool,
        uncertain: bool,
    ) -> TriggerState {
        if verified_observed {
            TriggerState::Observed
        } else if uncertain {
            TriggerState::Unknown
        } else if coverage_complete {
            TriggerState::CompleteNone
        } else {
            TriggerState::Unknown
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(flux, flux::refined_by(code: int))]
pub enum TriggerState {
    #[cfg_attr(flux, flux::variant(TriggerState[0]))]
    Observed,
    #[cfg_attr(flux, flux::variant(TriggerState[1]))]
    CompleteNone,
    #[cfg_attr(flux, flux::variant(TriggerState[2]))]
    Unknown,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(&str) -> bool))]
#[cfg_attr(inventory_verus, verus_spec(invocation => ensures
    invocation == is_lambda_invocation_kind_spec(kind),
))]
pub(crate) fn is_lambda_invocation_kind(kind: &str) -> bool {
    let function = is_function_kind(kind);
    let alias = kind == ALIAS_KIND;
    let version = kind == VERSION_KIND;
    lambda_invocation_kind_from_facts(function, alias, version)
}

#[cfg_attr(flux, flux::sig(fn(function: bool, alias: bool, version: bool) -> bool[function || alias || version]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (function || alias || version)))]
fn lambda_invocation_kind_from_facts(function: bool, alias: bool, version: bool) -> bool {
    function || alias || version
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(&str) -> bool))]
#[cfg_attr(inventory_verus, verus_spec(function => ensures
    function == is_function_kind_spec(kind),
))]
pub(crate) fn is_function_kind(kind: &str) -> bool {
    kind == "AWS::Lambda::Function"
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(relation: &str, may_target_function: bool, may_target_invocation: bool) -> bool))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == incoming_relationship_admitted_spec(
        relation,
        may_target_function,
        may_target_invocation,
    ),
))]
pub(crate) fn incoming_relationship_admitted(
    relation: &str,
    may_target_function: bool,
    may_target_invocation: bool,
) -> bool {
    let trigger = is_trigger_relation(relation);
    incoming_relationship_from_facts(trigger, may_target_function, may_target_invocation)
}

#[cfg_attr(flux, flux::sig(fn(trigger: bool, may_target_function: bool, may_target_invocation: bool) -> bool[trigger || may_target_function || may_target_invocation]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (trigger || may_target_function || may_target_invocation)))]
fn incoming_relationship_from_facts(
    trigger: bool,
    may_target_function: bool,
    may_target_invocation: bool,
) -> bool {
    trigger || may_target_function || may_target_invocation
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == incoming_reference_admitted_spec(relation, target_kind, candidate_kinds),
))]
#[must_use]
pub fn incoming_reference_admitted(
    relation: &str,
    target_kind: &str,
    candidate_kinds: &[&str],
) -> bool {
    let may_target_function = reference_may_be_function(target_kind, candidate_kinds);
    let may_target_invocation = reference_may_be_invocation_target(target_kind, candidate_kinds);
    incoming_relationship_admitted(relation, may_target_function, may_target_invocation)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(target_kind: &str, candidate_kinds: &[&str]) -> bool))]
#[cfg_attr(inventory_verus, verus_spec(may_target => ensures
    may_target == reference_may_be_function_spec(target_kind, candidate_kinds),
))]
fn reference_may_be_function(target_kind: &str, candidate_kinds: &[&str]) -> bool {
    if is_function_kind(target_kind) {
        return true;
    }
    let mut index = 0usize;
    let mut found = false;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            index <= candidate_kinds.len(),
            found == !forall|i: int| #![trigger is_function_kind_spec(candidate_kinds@[i])]
                0 <= i < index ==> !is_function_kind_spec(candidate_kinds@[i]),
        decreases candidate_kinds.len() - index,
    ))]
    while index < candidate_kinds.len() && !found {
        if let Some(candidate_kind) = candidate_kinds.get(index) {
            found =
                reference_function_candidate_from_facts(found, is_function_kind(candidate_kind));
        }
        let Some(next_index) = index.checked_add(1) else {
            return false;
        };
        index = next_index;
    }
    found
}

#[cfg_attr(flux, flux::sig(fn(found: bool, candidate_is_function: bool) -> bool[found || candidate_is_function]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (found || candidate_is_function)))]
fn reference_function_candidate_from_facts(found: bool, candidate_is_function: bool) -> bool {
    found || candidate_is_function
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(target_kind: &str, candidate_kinds: &[&str]) -> bool))]
#[cfg_attr(inventory_verus, verus_spec(may_target => ensures
    may_target == reference_may_be_invocation_target_spec(target_kind, candidate_kinds),
))]
pub(crate) fn reference_may_be_invocation_target(
    target_kind: &str,
    candidate_kinds: &[&str],
) -> bool {
    if is_lambda_invocation_kind(target_kind) {
        return true;
    }
    let mut index = 0usize;
    let mut found = false;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            index <= candidate_kinds.len(),
            found == !forall|i: int| #![trigger is_lambda_invocation_kind_spec(candidate_kinds@[i])]
                0 <= i < index ==> !is_lambda_invocation_kind_spec(candidate_kinds@[i]),
        decreases candidate_kinds.len() - index,
    ))]
    while index < candidate_kinds.len() && !found {
        if let Some(candidate_kind) = candidate_kinds.get(index) {
            found = reference_invocation_candidate_from_facts(
                found,
                is_lambda_invocation_kind(candidate_kind),
            );
        }
        let Some(next_index) = index.checked_add(1) else {
            return false;
        };
        index = next_index;
    }
    found
}

#[cfg_attr(flux, flux::sig(fn(found: bool, candidate_is_invocation: bool) -> bool[found || candidate_is_invocation]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (found || candidate_is_invocation)))]
fn reference_invocation_candidate_from_facts(found: bool, candidate_is_invocation: bool) -> bool {
    found || candidate_is_invocation
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(&str) -> bool))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == is_trigger_relation_spec(relation),
))]
pub(crate) fn is_trigger_relation(relation: &str) -> bool {
    relation == "TRIGGERS"
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(&str) -> bool))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == is_downstream_relation_spec(relation),
))]
pub(crate) fn is_downstream_relation(relation: &str) -> bool {
    let writes = relation == "WRITES_TO";
    let delivers = relation == "DELIVERS_TO";
    downstream_relation_from_facts(writes, delivers)
}

#[cfg_attr(flux, flux::sig(fn(writes: bool, delivers: bool) -> bool[writes || delivers]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (writes || delivers)))]
fn downstream_relation_from_facts(writes: bool, delivers: bool) -> bool {
    writes || delivers
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(source_is_function: bool, relation: &str) -> bool))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == downstream_relationship_admitted_spec(source_is_function, relation),
))]
pub(crate) fn downstream_relationship_admitted(source_is_function: bool, relation: &str) -> bool {
    let downstream = is_downstream_relation(relation);
    downstream_relationship_from_facts(source_is_function, downstream)
}

#[cfg_attr(flux, flux::sig(fn(source_is_function: bool, downstream: bool) -> bool[source_is_function && downstream]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (source_is_function && downstream)))]
fn downstream_relationship_from_facts(source_is_function: bool, downstream: bool) -> bool {
    source_is_function && downstream
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(coverage_complete: bool, verified_observed: bool, uncertain: bool) -> TriggerState))]
#[cfg_attr(inventory_verus, verus_spec(state => ensures
    state == trigger_state_spec(coverage_complete, verified_observed, uncertain),
    state == if verified_observed {
        TriggerState::Observed
    } else if uncertain {
        TriggerState::Unknown
    } else if coverage_complete {
        TriggerState::CompleteNone
    } else {
        TriggerState::Unknown
    },
))]
pub(crate) fn trigger_state(
    coverage_complete: bool,
    verified_observed: bool,
    uncertain: bool,
) -> TriggerState {
    if verified_observed {
        TriggerState::Observed
    } else if uncertain {
        TriggerState::Unknown
    } else if coverage_complete {
        TriggerState::CompleteNone
    } else {
        TriggerState::Unknown
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(state => ensures
    state == if verified_observed {
        TriggerState::Observed
    } else if uncertain {
        TriggerState::Unknown
    } else if coverage_complete {
        TriggerState::CompleteNone
    } else {
        TriggerState::Unknown
    },
    state == trigger_state_spec(coverage_complete, verified_observed, uncertain),
))]
pub(crate) fn trigger_state_from_evidence(
    coverage_complete: bool,
    verified_observed: bool,
    uncertain: bool,
) -> TriggerState {
    trigger_state(coverage_complete, verified_observed, uncertain)
}
#[cfg(inventory_verus)]
verus! {
    proof fn trigger_state_preserves_complete_none_boundary() {
        assert(trigger_state_spec(true, false, false) == TriggerState::CompleteNone);
        assert(trigger_state_spec(false, false, false) == TriggerState::Unknown);
        assert(trigger_state_spec(true, false, true) == TriggerState::Unknown);
        assert(trigger_state_spec(true, true, true) == TriggerState::Observed);
    }
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == resolved_function_trigger_admitted_spec(relation, target_kind),
))]
pub(crate) fn resolved_function_trigger_admitted(relation: &str, target_kind: &str) -> bool {
    let trigger = is_trigger_relation(relation);
    let invocation = is_lambda_invocation_kind(target_kind);
    resolved_function_trigger_from_facts(trigger, invocation)
}

#[cfg_attr(flux, flux::sig(fn(trigger: bool, invocation: bool) -> bool[trigger && invocation]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (trigger && invocation)))]
fn resolved_function_trigger_from_facts(trigger: bool, invocation: bool) -> bool {
    trigger && invocation
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(
    account_matches: bool,
    region_matches: bool,
    function_is_invocation_target: bool,
    kind_matches: bool,
    id_matches: bool,
    no_invocation_candidates: bool,
) -> bool[
    account_matches && region_matches && function_is_invocation_target && id_matches
        && (kind_matches || no_invocation_candidates)
]))]
#[cfg_attr(inventory_verus, verus_spec(matches => ensures
    matches == unresolved_reference_may_match_spec(
        account_matches,
        region_matches,
        function_is_invocation_target,
        kind_matches,
        id_matches,
        no_invocation_candidates,
    ),
    matches == (account_matches && region_matches && function_is_invocation_target
        && id_matches && (kind_matches || no_invocation_candidates)),
))]
pub(crate) fn unresolved_reference_may_match(
    account_matches: bool,
    region_matches: bool,
    function_is_invocation_target: bool,
    kind_matches: bool,
    id_matches: bool,
    no_invocation_candidates: bool,
) -> bool {
    function_is_invocation_target
        && account_matches
        && region_matches
        && id_matches
        && (kind_matches || no_invocation_candidates)
}

#[cfg(inventory_verus)]
verus! {
    proof fn lambda_kinds_are_distinguished() {
        assert(is_function_kind_spec("AWS::Lambda::Function"));
        assert(is_lambda_invocation_kind_spec("AWS::Lambda::Alias"));
        assert(is_lambda_invocation_kind_spec("AWS::Lambda::Version"));
        assert(!is_lambda_invocation_kind_spec("aws::custom::unknown"));
    }

    proof fn incoming_reference_candidates_are_typed() {
        let candidates = &["AWS::Lambda::Alias"];
        assert(candidates@.len() == 1);
        assert(candidates@[0] == "AWS::Lambda::Alias");
        assert(is_lambda_invocation_kind_spec(candidates@[0]));
        assert(exists|index: int| #![trigger is_lambda_invocation_kind_spec(candidates@[index])]
            0 <= index < candidates@.len()
                && is_lambda_invocation_kind_spec(candidates@[index])) by {
            assert(0 <= 0 < candidates@.len());
            assert(is_lambda_invocation_kind_spec(candidates@[0]));
        }
        assert(incoming_reference_admitted_spec(
            "ASSOCIATED_WITH",
            "aws::custom::unknown",
            candidates,
        ));
        let unknown = &["aws::custom::unknown"];
        assert(unknown@.len() == 1);
        assert(unknown@[0] == "aws::custom::unknown");
        assert(!is_function_kind_spec(unknown@[0]));
        assert(!is_lambda_invocation_kind_spec(unknown@[0]));
        assert(!exists|index: int| #![trigger is_function_kind_spec(unknown@[index])]
            0 <= index < unknown@.len()
                && is_function_kind_spec(unknown@[index])) by {
            assert(unknown@[0] == "aws::custom::unknown");
            assert(!is_function_kind_spec(unknown@[0]));
        }
        assert(!exists|index: int| #![trigger is_lambda_invocation_kind_spec(unknown@[index])]
            0 <= index < unknown@.len()
                && is_lambda_invocation_kind_spec(unknown@[index])) by {
            assert(unknown@[0] == "aws::custom::unknown");
            assert(!is_lambda_invocation_kind_spec(unknown@[0]));
        }
        assert(!incoming_reference_admitted_spec(
            "ASSOCIATED_WITH",
            "aws::custom::unknown",
            unknown,
        ));
        assert(incoming_reference_admitted_spec(
            "TRIGGERS",
            "aws::custom::unknown",
            unknown,
        ));
    }

}

#![forbid(unsafe_code)]

#[path = "../../crates/assessment/src/waste/micros.rs"]
mod micros;
#[path = "../../crates/assessment/src/waste/wnetwork04/decision.rs"]
#[allow(dead_code)]
mod production_decision;

#[flux::sig(fn() -> bool[true])]
pub fn exact_threshold_is_priced() -> bool {
    production_decision::amount_has_savings(100, 100)
}

#[flux::sig(fn() -> bool[false])]
pub fn below_threshold_is_not_priced() -> bool {
    production_decision::amount_has_savings(99, 100)
}

#[flux::sig(fn() -> bool[false])]
pub fn credible_zero_is_not_positive_savings() -> bool {
    production_decision::amount_has_savings(0, 100)
}

#[flux::sig(fn() -> bool[false])]
pub fn negative_amount_is_not_savings() -> bool {
    production_decision::amount_has_savings(-1, 100)
}

#[flux::sig(fn(protection: production_decision::Protection) -> bool{result:
    result == (protection == production_decision::Protection::Unprotected)
})]
pub fn unprotected_guidance_is_allowed(protection: production_decision::Protection) -> bool {
    production_decision::guidance_allowed(protection)
}

#[flux::sig(fn(protection: production_decision::Protection) -> bool{result:
    result == (protection != production_decision::Protection::Unprotected)
})]
pub fn retained_guidance_is_blocked(protection: production_decision::Protection) -> bool {
    !production_decision::guidance_allowed(protection)
}

#[flux::sig(fn() -> bool[true])]
pub fn protected_guidance_is_blocked() -> bool {
    !production_decision::guidance_allowed(production_decision::Protection::Protected)
}

#[flux::sig(fn() -> bool[true])]
pub fn retained_guidance_is_blocked_constant() -> bool {
    !production_decision::guidance_allowed(production_decision::Protection::Retained)
}

#[flux::sig(fn() -> bool[true])]
pub fn unknown_protection_guidance_is_blocked() -> bool {
    !production_decision::guidance_allowed(production_decision::Protection::Unknown)
}

#[flux::sig(fn(amount: i128, threshold: i128) -> bool{result:
    result == (amount > 0 && amount >= threshold)
})]
pub fn production_amount_gate(amount: i128, threshold: i128) -> bool {
    production_decision::amount_has_savings(amount, threshold)
}

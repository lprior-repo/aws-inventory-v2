#[cfg(not(flux))]
use vstd::prelude::*;

#[cfg(flux)]
extern crate flux_core;
#[cfg(flux)]
use flux_rs::assert;

#[cfg(not(flux))]
#[path = "crates/assessment/src/ops/o24/decision.rs"]
mod production_decision;

#[cfg(flux)]
#[path = "crates/assessment/src/ops/o24/decision.rs"]
mod flux_production_decision;

#[cfg(flux)]
fn interval_contract(start: i64, end: i64, outer_start: i64, outer_end: i64) -> bool {
    flux_production_decision::interval_covers(start, end, outer_start, outer_end)
}

#[cfg(flux)]
#[flux_rs::sig(fn(state: flux_production_decision::EnrollmentState[@s]) -> flux_production_decision::EnrollmentGate[s])]
fn enrollment_gate_contract(
    state: flux_production_decision::EnrollmentState,
) -> flux_production_decision::EnrollmentGate {
    flux_production_decision::enrollment_gate(state)
}

#[cfg(flux)]
#[flux_rs::sig(fn(state: flux_production_decision::EnrollmentState[@s]) -> flux_production_decision::EnrollmentDisposition[s])]
fn enrollment_disposition_contract(
    state: flux_production_decision::EnrollmentState,
) -> flux_production_decision::EnrollmentDisposition {
    flux_production_decision::enrollment_disposition(state)
}

#[cfg(flux)]
#[flux_rs::sig(fn<SourceDate, EffectiveStart>(
    source_date: SourceDate[@source], rate_effective_start: EffectiveStart[@effective]
) -> (SourceDate[source], EffectiveStart[effective]))]
fn rate_evidence_dates_contract<SourceDate, EffectiveStart>(
    source_date: SourceDate,
    rate_effective_start: EffectiveStart,
) -> (SourceDate, EffectiveStart) {
    flux_production_decision::rate_evidence_dates(source_date, rate_effective_start)
}

#[cfg(flux)]
fn main() {
    match enrollment_gate_contract(flux_production_decision::EnrollmentState::Enrolled) {
        flux_production_decision::EnrollmentGate::Eligible => (),
        flux_production_decision::EnrollmentGate::NotEligible => assert(false),
        flux_production_decision::EnrollmentGate::ConditionalOnly => assert(false),
    }
    match enrollment_gate_contract(flux_production_decision::EnrollmentState::NotEnrolled) {
        flux_production_decision::EnrollmentGate::Eligible => assert(false),
        flux_production_decision::EnrollmentGate::NotEligible => (),
        flux_production_decision::EnrollmentGate::ConditionalOnly => assert(false),
    }
    match enrollment_gate_contract(flux_production_decision::EnrollmentState::Unknown) {
        flux_production_decision::EnrollmentGate::Eligible => assert(false),
        flux_production_decision::EnrollmentGate::NotEligible => assert(false),
        flux_production_decision::EnrollmentGate::ConditionalOnly => (),
    }
    match enrollment_disposition_contract(flux_production_decision::EnrollmentState::Enrolled) {
        flux_production_decision::EnrollmentDisposition::Eligible => (),
        flux_production_decision::EnrollmentDisposition::NotEligible => assert(false),
        flux_production_decision::EnrollmentDisposition::ConditionalOnly => assert(false),
    }
    match enrollment_disposition_contract(flux_production_decision::EnrollmentState::NotEnrolled) {
        flux_production_decision::EnrollmentDisposition::Eligible => assert(false),
        flux_production_decision::EnrollmentDisposition::NotEligible => (),
        flux_production_decision::EnrollmentDisposition::ConditionalOnly => assert(false),
    }
    match enrollment_disposition_contract(flux_production_decision::EnrollmentState::Unknown) {
        flux_production_decision::EnrollmentDisposition::Eligible => assert(false),
        flux_production_decision::EnrollmentDisposition::NotEligible => assert(false),
        flux_production_decision::EnrollmentDisposition::ConditionalOnly => (),
    }

    let evidence_dates = rate_evidence_dates_contract(20261217_i64, 20260301_i64);
    assert(evidence_dates.0 == 20261217_i64);
    assert(evidence_dates.1 == 20260301_i64);
    assert(evidence_dates.0 != evidence_dates.1);
}
#[cfg(flux)]
#[cfg_attr(flux, flux::sig(fn(
    julian_day: i64,
    second_of_day: i64
) -> Option<i64[86_400 * julian_day + second_of_day]>[
    i64::MIN as int <= julian_day as int * 86_400 + second_of_day as int
        && julian_day as int * 86_400 + second_of_day as int <= i64::MAX as int
]))]
fn instant_contract(julian_day: i64, second_of_day: i64) -> Option<i64> {
    flux_production_decision::instant_key(julian_day, second_of_day)
}

#[cfg(not(flux))]
verus! {

fn interval_contract(start: i64, end: i64, outer_start: i64, outer_end: i64) -> (covers: bool)
    ensures
        covers == (outer_start <= start && start < end && end <= outer_end),
{
    production_decision::interval_covers(start, end, outer_start, outer_end)
}

fn instant_contract(julian_day: i64, second_of_day: i64) -> (key: Option<i64>)
    ensures
        key == production_decision::instant_key_result(julian_day, second_of_day),
{
    production_decision::instant_key(julian_day, second_of_day)
}

fn rate_evidence_dates_contract(source_date: i64, rate_effective_start: i64) -> (dates: (i64, i64))
    ensures
        dates.0 == source_date,
        dates.1 == rate_effective_start,
{
    production_decision::rate_evidence_dates(source_date, rate_effective_start)
}

fn enrollment_disposition_contract(state: production_decision::EnrollmentState) -> (disposition:
    production_decision::EnrollmentDisposition)
    ensures
        disposition == match state {
            production_decision::EnrollmentState::Enrolled => production_decision::EnrollmentDisposition::Eligible,
            production_decision::EnrollmentState::NotEnrolled => production_decision::EnrollmentDisposition::NotEligible,
            production_decision::EnrollmentState::Unknown => production_decision::EnrollmentDisposition::ConditionalOnly,
        },
{
    production_decision::enrollment_disposition(state)
}

fn enrollment_gate_contract(state: production_decision::EnrollmentState) -> (gate:
    production_decision::EnrollmentGate)
    ensures
        gate == match state {
            production_decision::EnrollmentState::Enrolled => production_decision::EnrollmentGate::Eligible,
            production_decision::EnrollmentState::NotEnrolled => production_decision::EnrollmentGate::NotEligible,
            production_decision::EnrollmentState::Unknown => production_decision::EnrollmentGate::ConditionalOnly,
        },
{
    production_decision::enrollment_gate(state)
}

fn main() {
    assert(enrollment_disposition_contract(production_decision::EnrollmentState::Enrolled)
        == production_decision::EnrollmentDisposition::Eligible);
    assert(enrollment_disposition_contract(production_decision::EnrollmentState::NotEnrolled)
        == production_decision::EnrollmentDisposition::NotEligible);
    assert(enrollment_disposition_contract(production_decision::EnrollmentState::Unknown)
        == production_decision::EnrollmentDisposition::ConditionalOnly);
    assert(enrollment_gate_contract(production_decision::EnrollmentState::Enrolled)
        == production_decision::EnrollmentGate::Eligible);
    assert(enrollment_gate_contract(production_decision::EnrollmentState::NotEnrolled)
        == production_decision::EnrollmentGate::NotEligible);
    assert(enrollment_gate_contract(production_decision::EnrollmentState::NotEnrolled)
        != production_decision::EnrollmentGate::Eligible);
    assert(enrollment_gate_contract(production_decision::EnrollmentState::Unknown)
        == production_decision::EnrollmentGate::ConditionalOnly);
    assert(enrollment_gate_contract(production_decision::EnrollmentState::Unknown)
        != production_decision::EnrollmentGate::Eligible);

    assert((enrollment_gate_contract(production_decision::EnrollmentState::Enrolled)
        == production_decision::EnrollmentGate::Eligible) == (
    production_decision::EnrollmentState::Enrolled
        == production_decision::EnrollmentState::Enrolled));
    assert((enrollment_gate_contract(production_decision::EnrollmentState::NotEnrolled)
        == production_decision::EnrollmentGate::Eligible) == (
    production_decision::EnrollmentState::NotEnrolled
        == production_decision::EnrollmentState::Enrolled));
    assert((enrollment_gate_contract(production_decision::EnrollmentState::Unknown)
        == production_decision::EnrollmentGate::Eligible) == (
    production_decision::EnrollmentState::Unknown
        == production_decision::EnrollmentState::Enrolled));

    let published_evidence_dates = rate_evidence_dates_contract(20261217, 20260301);
    assert(published_evidence_dates.0 == 20261217);
    assert(published_evidence_dates.1 == 20260301);
    assert(published_evidence_dates.0 != published_evidence_dates.1);
}

} // verus!

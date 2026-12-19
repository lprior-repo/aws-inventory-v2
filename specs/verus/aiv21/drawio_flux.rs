#![allow(unexpected_cfgs)]

extern crate flux_core;

#[path = "../../../crates/assessment/src/maps/drawio/decision.rs"]
mod production_decision;

#[flux::opts(check_overflow = "strict")]
#[flux::sig(fn(current: usize, next: usize) -> Option<usize[current + next]>[current + next <= usize::MAX])]
fn checked_total_fits(current: usize, next: usize) -> Option<usize> {
    production_decision::checked_label_total(current, next)
}

fn output_fits(actual: usize, limit: usize) -> bool {
    production_decision::output_admitted(actual, limit)
}

fn xml_character_fits(value: u32) -> bool {
    production_decision::xml_character_admitted(value)
}

#[flux::opts(check_overflow = "strict")]
#[flux::sig(fn(index: usize, spacing: usize) -> Option<usize[index * spacing]>[index * spacing <= usize::MAX])]
fn coordinate_product(index: usize, spacing: usize) -> Option<usize> {
    production_decision::coordinate(index, spacing)
}

fn evidence_count_fits(count: usize) -> bool {
    production_decision::evidence_count_admitted(count)
}

fn identity_component_fits(length: usize) -> bool {
    production_decision::identity_component_fits(length)
}

#[flux::opts(check_overflow = "strict")]
#[flux::sig(fn(current: usize, component_size: usize) -> Option<usize[current + component_size]>[current + component_size <= usize::MAX])]
fn identity_component_end(current: usize, component_size: usize) -> Option<usize> {
    production_decision::checked_identity_end_from_component(current, component_size)
}

fn serializer_character_emission(value: u32) -> Option<production_decision::XmlCharacterEmission> {
    production_decision::xml_character_emission(value)
}

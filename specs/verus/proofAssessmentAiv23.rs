#![feature(proc_macro_hygiene)]

macro_rules! graph_limits {
    ($($item:item)*) => {
        $(
            #[cfg(inventory_verus)]
            verus! { $item }
            #[cfg(not(inventory_verus))]
            $item
        )*
    };
}

pub mod maps {
    pub mod graph {
        #[cfg(inventory_verus)]
        use vstd::prelude::*;

        include!("../../crates/assessment/src/maps/graph/limits.rs");
    }
}

#[path = "../../crates/assessment/src/maps/pdf/decision.rs"]
mod production_decision;

use production_decision::{limits_valid, output_admitted, page_admitted, scene_counts_admitted};
use vstd::prelude::*;

verus! {

fn production_pdf_limits_are_bounded(bytes: usize, lines: usize) -> (valid: bool)
    ensures
        valid == (bytes >= 1024 && bytes <= 2 * 1024 * 1024 && lines >= 1 && lines <= 48),
{
    limits_valid(bytes, lines)
}

fn production_pdf_page_gate_is_exact(actual: usize, limit: usize) -> (admitted: bool)
    ensures
        admitted == (actual <= limit && limit <= 48),
{
    page_admitted(actual, limit)
}

fn production_pdf_output_gate_is_exact(actual: usize, limit: usize) -> (admitted: bool)
    ensures
        admitted == (actual <= limit && limit <= 2 * 1024 * 1024),
{
    output_admitted(actual, limit)
}

fn production_pdf_scene_gate_is_exact(nodes: usize, edges: usize, evidence: usize) -> (admitted:
    bool)
    ensures
        admitted == (nodes <= 2000 && edges <= 4000 && evidence <= 16384),
{
    scene_counts_admitted(nodes, edges, evidence)
}

fn accepted_page_boundary_is_included() -> (out: bool)
    ensures
        out,
{
    page_admitted(48, 48)
}

fn rejected_page_boundary_is_excluded() -> (out: bool)
    ensures
        !out,
{
    page_admitted(49, 48)
}

fn accepted_output_boundary_is_included() -> (out: bool)
    ensures
        out,
{
    output_admitted(2 * 1024 * 1024, 2 * 1024 * 1024)
}

fn rejected_output_boundary_is_excluded() -> (out: bool)
    ensures
        !out,
{
    output_admitted(2 * 1024 * 1024 + 1, 2 * 1024 * 1024)
}

fn main() {
}

} // verus!

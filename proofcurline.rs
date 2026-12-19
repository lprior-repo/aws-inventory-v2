#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(inventory_verus)]
use vstd::prelude::*;

// Resolve cur_line.rs's `use crate::prices::p01::{Currency, Money, PriceError, add_money}`.
// Point the real prices/p01.rs at the harness crate root, then alias it as prices::p01.
// prices/p01.rs's own `mod decision;` / `mod tiers;` resolve relative to its real
// location (crates/assessment/src/prices/), so prices/p01/{decision,tiers,decimal}.rs are found.
// Stripped thiserror-free copies; submodule #[path]s inside resolve to the real sources.
#[path = "proof_prices_p01.rs"]
pub mod prices_p01_file;

pub mod prices {
    pub use crate::prices_p01_file as p01;
}

// cur_line.rs's own `mod decision;` / `mod identity;` resolve relative to its directory
// (finance/cur_line/), and cur_line/decision.rs's
// `#[path = "../../prices/p01/decision.rs"] mod pricing;` resolves to prices/p01/decision.rs.
#[path = "proof_cur_line.rs"]
pub mod cur_line;
#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[path = "proof_prices_p01.rs"]
pub mod prices_p01_file;

pub mod prices {
    pub use crate::prices_p01_file as p01;
}

pub mod cur_line {
    include!("proof_cur_line.rs");
}

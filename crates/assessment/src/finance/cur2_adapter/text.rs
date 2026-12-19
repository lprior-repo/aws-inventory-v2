// Verus harness redirect: pipeline.rs declares `mod text;` and, when included via
// #[path] from the repo root, resolves it here (cur2_adapter/text.rs) instead of the
// real cur2_adapter/pipeline/text.rs. Re-export the real source unchanged.
#[path = "pipeline/text.rs"]
mod pipeline_text_impl;
pub use pipeline_text_impl::*;

// pipeline/text.rs does `use super::{RequiredField, UsageInterval}`; its super is this
// module, so surface them from the real cur2_adapter scope the harness already exports.
pub use crate::cur2_adapter_file::{RequiredField, UsageInterval};
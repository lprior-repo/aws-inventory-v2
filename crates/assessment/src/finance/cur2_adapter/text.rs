#[path = "pipeline/text.rs"]
mod pipeline_text_impl;
pub use pipeline_text_impl::*;

pub use crate::cur2_adapter_file::{RequiredField, UsageInterval};

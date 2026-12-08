mod part_0;
mod part_1;
mod part_2;
mod part_3;
mod part_4;
mod part_5;
mod part_6;
mod part_7;
mod part_8;
use super::{path, service};
use crate::overlay::{NameError, Paginator, ServiceOverlay, TokenPair};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    let operations = [
        part_0::operations()?,
        part_1::operations()?,
        part_2::operations()?,
        part_3::operations()?,
        part_4::operations()?,
        part_5::operations()?,
        part_6::operations()?,
        part_7::operations()?,
        part_8::operations()?,
    ]
    .into_iter()
    .flatten()
    .collect();
    let mut overlay = service("iam", operations)?;
    overlay.reviewed = "2026-11-15".to_owned();
    overlay.reviewer = "Automated Sol model review; no human approval".to_owned();
    Ok(overlay)
}

// Shared only by operations whose request and response both use Marker.
fn marker_paginator() -> Result<Paginator, NameError> {
    let marker = path("Marker")?;
    Ok(Paginator::Tokens {
        pairs: vec![TokenPair {
            input: marker.clone(),
            output: marker,
            optional: false,
        }],
        truncated: Some(path("IsTruncated")?),
    })
}

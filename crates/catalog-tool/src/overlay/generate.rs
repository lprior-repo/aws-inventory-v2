mod bind_by_name;
mod children;
mod derive;
mod engine;
mod expand;
mod identity;
mod items;
mod output;
mod pagination;
mod publish;
mod render;
mod safety;
pub(in crate::overlay) mod selection;
mod service;

pub const GENERATED_RULES_DATE: &str = "2026-11-15";

pub use engine::{Generated, Generator};
pub use render::render_skip_receipts;

use crate::{ReportMode, classes::DenyList, overlay::ServiceOverlay};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

type Failure = Box<dyn std::error::Error>;
type ModelValues = BTreeMap<String, Value>;
type PoliciesWithValues = (ModelValues, Vec<ServiceOverlay>);

pub fn run(
    root: &Path,
    source: &Path,
    services: &BTreeSet<String>,
    mode: ReportMode,
) -> Result<(), Failure> {
    let snapshot = publish::Snapshot::read(root)?;
    let generator = Generator::read(source, |values| selection::services(root, services, values))?;
    let text = selection::deny_text(root)?;
    let deny = DenyList::parse(&text)?;
    let generated = generator.generate(&deny)?;
    snapshot.publish(root, &generated, mode)
}

/// Effective policies for the configured selection, without a TOML round trip.
pub(super) fn policies(
    root: &Path,
    source: &Path,
    deny: &DenyList<'_>,
) -> Result<Vec<ServiceOverlay>, Failure> {
    let generator = Generator::read(source, |values| selection::compiled_services(root, values))?;
    generator.merge_compiled(deny).map(|(_, policies)| policies)
}

pub(super) fn policies_with_values(
    root: &Path,
    source: &Path,
    deny: &DenyList<'_>,
    values: ModelValues,
) -> Result<PoliciesWithValues, Failure> {
    let generator = Generator::from_values(source, values, |values| {
        selection::compiled_services(root, values)
    })?;
    generator.merge_compiled(deny)
}

use super::OperationOverlay;

pub(crate) type Derived = Result<OperationOverlay, String>;

#[cfg(test)]
mod tests;

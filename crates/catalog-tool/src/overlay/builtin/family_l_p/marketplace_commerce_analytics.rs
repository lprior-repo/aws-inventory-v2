use super::policy::{Group, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[Group::deny(
    &["GenerateDataSet", "StartSupportDataExport"],
    DenyReason::Mutating,
)];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("marketplace-commerce-analytics", GROUPS, &[])
}

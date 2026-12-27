use super::policy::Group;
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = &[Group::deny(
    ops![GenerateDataSet, StartSupportDataExport],
    DenyReason::Mutating,
)];

define_overlay!("marketplace-commerce-analytics", GROUPS, &[]);

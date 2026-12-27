use super::policy::Group;
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = decision_groups! {
    deny(DenyReason::Mutating) => [GenerateDataSet, StartSupportDataExport],
};

define_overlay!("marketplace-commerce-analytics", GROUPS, &[]);

use super::policy::Group;
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = decision_groups! {
    deny(DenyReason::ReferenceData) => [
        DescribeServices, GetAttributeValues, GetPriceListFileUrl, GetProducts, ListPriceLists,
    ],
};

define_overlay!("pricing", GROUPS, &[]);

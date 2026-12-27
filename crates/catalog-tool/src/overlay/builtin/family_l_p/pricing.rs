use super::policy::Group;
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = &[Group::deny(
    ops![
        DescribeServices,
        GetAttributeValues,
        GetPriceListFileUrl,
        GetProducts,
        ListPriceLists
    ],
    DenyReason::ReferenceData,
)];

define_overlay!("pricing", GROUPS, &[]);

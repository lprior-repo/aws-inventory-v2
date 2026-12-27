use super::policy::{Group, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[Group::deny(
    &[
        "DescribeServices",
        "GetAttributeValues",
        "GetPriceListFileUrl",
        "GetProducts",
        "ListPriceLists",
    ],
    DenyReason::ReferenceData,
)];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("pricing", GROUPS, &[])
}

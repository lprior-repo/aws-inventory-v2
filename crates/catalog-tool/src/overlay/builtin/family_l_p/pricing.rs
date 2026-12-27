use crate::classes::DenyReason;

define_overlay! { "pricing";
    deny(DenyReason::ReferenceData) => [
        DescribeServices, GetAttributeValues, GetPriceListFileUrl, GetProducts, ListPriceLists,
    ],
}

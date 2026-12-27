use super::policy::{Group, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::deny(
        &[
            "GetListing",
            "GetOffer",
            "GetOfferSet",
            "GetOfferTerms",
            "GetProduct",
            "ListFulfillmentOptions",
            "ListPurchaseOptions",
        ],
        DenyReason::ReferenceData,
    ),
    Group::defer(
        &["SearchFacets", "SearchListings"],
        "Product and offer catalog is reference data, not caller-owned resource inventory.",
    ),
    Group::defer(
        &["ListListingAttributes"],
        "Returns product reference attributes rather than caller-owned inventory resources.",
    ),
];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("marketplace-discovery", GROUPS, &[])
}

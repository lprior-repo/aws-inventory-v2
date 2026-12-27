use super::policy::Group;
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = &[
    Group::deny(
        ops![
            GetListing,
            GetOffer,
            GetOfferSet,
            GetOfferTerms,
            GetProduct,
            ListFulfillmentOptions,
            ListPurchaseOptions
        ],
        DenyReason::ReferenceData,
    ),
    Group::defer(
        ops![SearchFacets, SearchListings],
        "Product and offer catalog is reference data, not caller-owned resource inventory.",
    ),
    Group::defer(
        ops![ListListingAttributes],
        "Returns product reference attributes rather than caller-owned inventory resources.",
    ),
];

define_overlay!("marketplace-discovery", GROUPS, &[]);

use super::policy::Group;
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = decision_groups! {
    deny(DenyReason::ReferenceData) => [
        GetListing, GetOffer, GetOfferSet, GetOfferTerms, GetProduct, ListFulfillmentOptions,
        ListPurchaseOptions,
    ],
    defer("Product and offer catalog is reference data, not caller-owned resource inventory.") => [
        SearchFacets, SearchListings,
    ],
    defer("Returns product reference attributes rather than caller-owned inventory resources.") => [
        ListListingAttributes,
    ],
};

define_overlay!("marketplace-discovery", GROUPS, &[]);

use crate::classes::DenyReason;

define_overlay! { "marketplace-discovery";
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
}

reviewed_service! {
    "geo-places", vec![];
    defer "Place lookup, geocoding, autocomplete and search are billed data-plane products, not account resource enumeration; none is callable." => [];
    Paid => [
        Autocomplete Geocode GetPlace ReverseGeocode SearchNearby SearchText Suggest
    ];
}

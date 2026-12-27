define_overlay! { "marketplace-reporting";
    defer("Buyer dashboard is an embedded commerce-report URL, not resource inventory.") => [
        GetBuyerDashboard,
    ],
}

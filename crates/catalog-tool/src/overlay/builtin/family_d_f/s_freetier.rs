use super::support::Review;

service_policy! {
    "freetier", Vec::new();
    defer {
        GetAccountActivity => Review::FreeTier("Returns a specific activity record that is available to the customer."),
        GetAccountPlanState => Review::FreeTier("This returns all of the information related to the state of the account plan related to Free Tier."),
        GetFreeTierUsage => Review::FreeTier("Returns a list of all Free Tier usage objects that match your filters."),
        ListAccountActivities => Review::FreeTier("Returns a list of activities that are available."),
        UpgradeAccountPlan => Review::FreeTier("The account plan type for the Amazon Web Services account."),
    }
}

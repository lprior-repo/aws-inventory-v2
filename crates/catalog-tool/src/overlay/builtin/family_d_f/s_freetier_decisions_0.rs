use super::support::{Review, decisions};
decisions! {
    "GetAccountActivity" => Review::free_tier("Returns a specific activity record that is available to the customer."),
    "GetAccountPlanState" => Review::free_tier("This returns all of the information related to the state of the account plan related to Free Tier."),
    "GetFreeTierUsage" => Review::free_tier("Returns a list of all Free Tier usage objects that match your filters."),
    "ListAccountActivities" => Review::free_tier("Returns a list of activities that are available."),
    "UpgradeAccountPlan" => Review::free_tier("The account plan type for the Amazon Web Services account."),
}

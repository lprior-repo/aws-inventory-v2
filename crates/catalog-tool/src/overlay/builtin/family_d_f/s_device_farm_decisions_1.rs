use super::support::{Review, decisions};
decisions! {
    "ListOfferingPromotions" => Review::summary("Returns a list of offering promotions."),
    "ListOfferingTransactions" => Review::custom("Returns purchase and renewal history, which is billing history rather than owned-resource inventory.", "Returns a list of all historical purchases, renewals, and system renewal transactions for an AWS account."),
    "ListOfferings" => Review::custom("Returns Device Farm offerings, a managed product catalog rather than account-owned inventory.", "Returns a list of products or offerings that the user can manage through the API."),
}

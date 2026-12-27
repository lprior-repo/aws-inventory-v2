use super::support::{Review, decisions};
decisions! {
    "ListActions" => Review::custom("AWS-managed FIS action catalog is reference data, not account-owned inventory.", "Lists the available FIS actions."),
    "ListTargetResourceTypes" => Review::custom("AWS-managed FIS target-resource-type catalog is reference data, not account-owned inventory.", "Lists the target resource types."),
}

use super::support::{Review, decisions};
decisions! {
    "GetAccountUsage" => Review::summary("Retrieves monthly account usage metrics and limits for the AWS account."),
    "ListAssetTypes" => Review::custom("The supported asset types are an AWS-defined reference catalog, not account-owned inventory.", "Lists the supported asset types"),
}

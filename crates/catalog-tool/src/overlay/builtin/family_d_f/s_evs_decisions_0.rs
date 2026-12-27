use super::support::{Review, decisions};
decisions! {
    "GetAccountSettings" => Review::summary("Returns the configured EVS settings for your Amazon Web Services account in the specified Amazon Web Services Region."),
    "GetVersions" => Review::summary("Returns information about VCF versions, ESX versions and EC2 instance types provided by Amazon EVS."),
}

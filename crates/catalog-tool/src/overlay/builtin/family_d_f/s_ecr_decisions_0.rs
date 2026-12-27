use super::support::{Review, decisions};
decisions! {
    "DeleteRegistryPolicy" => Review::summary("Deletes the registry permissions policy."),
    "DeleteSigningConfiguration" => Review::summary("Deletes the registry's signing configuration."),
    "DescribeRegistry" => Review::summary("Describes the settings for a registry."),
    "GetRegistryPolicy" => Review::summary("Retrieves the permissions policy for a registry."),
    "GetRegistryScanningConfiguration" => Review::summary("Retrieves the scanning configuration for a registry."),
    "GetSigningConfiguration" => Review::summary("Retrieves the registry's signing configuration, which defines rules for automatically signing images using Amazon Web Services Signer."),
    "ListPullTimeUpdateExclusions" => Review::summary("Lists the IAM principals that are excluded from having their image pull times recorded."),
}

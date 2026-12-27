use super::support::*;

plans! { part_0 {
    ("ListExtensions", deferred("Lists the AWS-published extension catalog (release notes, documentation links), which is reference data rather than account-owned resources.")),
    ("ListProfileEntries", project!(
            super::regional_arn("items", "arn", Some(("nextToken", "nextToken")))?, ["arn", "name"],
            expand: from_binding("profileIdentifier", "ListProfiles", "id")?)),
    ("ListProfiles", project!(super::regional_arn("items", "arn", Some(("nextToken", "nextToken")))?, ["arn", "id", "name"])),
}}

model_deferrals! { pub(super),
    CreateProfile, CreateProfileEntry, DeleteProfile, DeleteProfileEntry, GetExtension, GetProfile,
    GetProfileEntry, ListExtensionVersions, ListTagsForResource, TagResource, UntagResource,
    UpdateProfile, UpdateProfileEntry,
}

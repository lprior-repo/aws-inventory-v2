use super::support::*;

plans! { part_0 {
    ("ListExtensions", deferred("Lists the AWS-published extension catalog (release notes, documentation links), which is reference data rather than account-owned resources.")),
    ("ListProfileEntries", arn_expanded("items", "arn", NEXT_TOKEN, &["arn", "name"], ("profileIdentifier", "ListProfiles", "id"))?),
    ("ListProfiles", arn_query("items", "arn", NEXT_TOKEN, &["arn", "id", "name"])?),
}}

model_deferrals! { pub(super),
    CreateProfile, CreateProfileEntry, DeleteProfile, DeleteProfileEntry, GetExtension, GetProfile,
    GetProfileEntry, ListExtensionVersions, ListTagsForResource, TagResource, UntagResource,
    UpdateProfile, UpdateProfileEntry,
}

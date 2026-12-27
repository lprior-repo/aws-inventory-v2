use super::policy;
use crate::overlay::{MemberPath, MissingSelected, RowPredicate, RowValueType};

reviewed_service! {
    "identitystore", {
        let mut groups = listing!(
            "Groups", policy::arn("GroupArn")?, policy::NEXT,
            &["GroupArn", "GroupId", "IdentityStoreId"],
            bind: ("IdentityStoreId", "ListIdentityStores", "IdentityStoreId"),
        )?;
        groups
            .row_policy
            .assertions
            .push(RowPredicate::SelectedRequestEquals {
                selected: MemberPath::selected("IdentityStoreId")?,
                request: MemberPath::selected("IdentityStoreId")?,
                value_type: RowValueType::String,
                missing: MissingSelected::AllowAbsent,
            });
        let approved = vec![
            regional!(ListIdentityStores => "IdentityStores", arn("IdentityStoreArn"), policy::NEXT)?,
            (
                "DescribeIdentityStore",
                listing!(
                    "$", policy::arn("IdentityStoreArn")?, None, &["IdentityStoreArn"],
                    bind: ("IdentityStoreId", "ListIdentityStores", "IdentityStoreId"),
                )?,
            ),
            ("ListGroups", groups),
        ];
        approved
    };
    defer "Identity-store containers, network metadata and store-bound group metadata are approved. Group descriptions, external IDs and audit identifiers are configuration metadata, not user credentials or contact profiles. User profiles remain content-denied; membership traversal is separately reviewed." => [
        DescribeGroup DescribeGroupMembership GetGroupId GetGroupMembershipId GetUserId IsMemberInGroups
        ListGroupMemberships ListGroupMembershipsForMember
    ];
    Mutating => [
        CreateGroup CreateGroupMembership CreateUser DeleteGroup DeleteGroupMembership DeleteUser
        UpdateGroup UpdateIdentityStore UpdateUser
    ];
    Content => [DescribeUser ListUsers];
}

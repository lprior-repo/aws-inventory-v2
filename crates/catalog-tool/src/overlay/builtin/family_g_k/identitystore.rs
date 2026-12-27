use super::policy;
use crate::overlay::{
    MemberPath, MissingSelected, NameError, RowPredicate, RowValueType, ServiceOverlay,
};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    let mut groups = policy::query(
        policy::bind(
            policy::enumerate("Groups", policy::arn("GroupArn")?, policy::NEXT)?,
            "IdentityStoreId",
            "ListIdentityStores",
            "IdentityStoreId",
        )?,
        &["GroupArn", "GroupId", "IdentityStoreId"],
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
        policy::regional_arn_query(
            "ListIdentityStores",
            "IdentityStores",
            "IdentityStoreArn",
            policy::NEXT,
        )?,
        (
            "DescribeIdentityStore",
            policy::query(
                policy::bind(
                    policy::enumerate("$", policy::arn("IdentityStoreArn")?, None)?,
                    "IdentityStoreId",
                    "ListIdentityStores",
                    "IdentityStoreId",
                )?,
                &["IdentityStoreArn"],
            )?,
        ),
        ("ListGroups", groups),
    ];
    policy::finish(
        "identitystore",
        approved,
        DEFERRED,
        "Identity-store containers, network metadata and store-bound group metadata are approved. Group descriptions, external IDs and audit identifiers are configuration metadata, not user credentials or contact profiles. User profiles remain content-denied; membership traversal is separately reviewed.",
        &[
            (policy::DenyReason::Mutating, MUTATING),
            (policy::DenyReason::Content, CONTENT),
        ],
    )
}

const DEFERRED: &[&str] = ops![
    DescribeGroup DescribeGroupMembership GetGroupId GetGroupMembershipId GetUserId IsMemberInGroups
    ListGroupMemberships ListGroupMembershipsForMember
];

const MUTATING: &[&str] = ops![
    CreateGroup CreateGroupMembership CreateUser DeleteGroup DeleteGroupMembership DeleteUser
    UpdateGroup UpdateIdentityStore UpdateUser
];

const CONTENT: &[&str] = ops![
    DescribeUser ListUsers
];

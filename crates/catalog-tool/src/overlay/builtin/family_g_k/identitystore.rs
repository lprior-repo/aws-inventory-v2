use super::super::lowering;
use super::policy;
use crate::overlay::{
    MemberPath, MissingSelected, NameError, OperationOverlay, RowPredicate, RowValueType,
    ServiceOverlay,
};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    let mut groups = policy::query(
        policy::bind(
            policy::enumerate(
                "Groups",
                policy::arn("GroupArn")?,
                Some(("NextToken", "NextToken")),
            )?,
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
    let mut approved = vec![
        (
            "ListIdentityStores",
            policy::query(
                policy::enumerate(
                    "IdentityStores",
                    policy::arn("IdentityStoreArn")?,
                    Some(("NextToken", "NextToken")),
                )?,
                &["IdentityStoreArn"],
            )?,
        ),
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
    approved.push(membership_entry()?);
    approved.push((
        "ListGroupMembershipsForMember",
        lowering::deferred("MemberId is a union (UserId) and cannot bind or query as a scalar; no callable parent yields a scalar member identifier"),
    ));
    policy::finish(
        "identitystore",
        approved,
        DEFERRED,
        "Identity-store containers, network metadata and store-bound group metadata are approved. Group descriptions, external IDs and audit identifiers are configuration metadata, not user credentials or contact profiles. User profiles remain content-denied. ListGroupMembershipsForMember is bound from the IdentityStoreId and MemberId returned by the callable ListGroupMemberships operation.",
        &[
            (policy::DenyReason::Mutating, MUTATING),
            (policy::DenyReason::Content, CONTENT),
        ],
    )
}

fn membership_entry() -> Result<(&'static str, OperationOverlay), NameError> {
    let memberships = policy::query(
        policy::bind(
            policy::bind(
                policy::enumerate(
                    "GroupMemberships",
                    policy::arn("MembershipArn")?,
                    Some(("NextToken", "NextToken")),
                )?,
                "IdentityStoreId",
                "ListGroups",
                "IdentityStoreId",
            )?,
            "GroupId",
            "ListGroups",
            "GroupId",
        )?,
        &[
            "MembershipArn",
            "MembershipId",
            "IdentityStoreId",
            "GroupId",
        ],
    )?;
    Ok(("ListGroupMemberships", memberships))
}

const DEFERRED: &[&str] = &[
    "DescribeGroup",
    "DescribeGroupMembership",
    "GetGroupId",
    "GetGroupMembershipId",
    "GetUserId",
    "IsMemberInGroups",
];

const MUTATING: &[&str] = &[
    "CreateGroup",
    "CreateGroupMembership",
    "CreateUser",
    "DeleteGroup",
    "DeleteGroupMembership",
    "DeleteUser",
    "UpdateGroup",
    "UpdateIdentityStore",
    "UpdateUser",
];

const CONTENT: &[&str] = &["DescribeUser", "ListUsers"];

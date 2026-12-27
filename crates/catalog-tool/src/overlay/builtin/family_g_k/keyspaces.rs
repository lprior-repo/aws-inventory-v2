use super::policy;
use crate::overlay::{
    ContextSource, Identity, IdentityField, MemberPath, NameError, RowOperand, RowPredicate,
    RowValueType, ServiceOverlay,
};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    let mut keyspaces = policy::regional_query(
        "ListKeyspaces",
        "keyspaces",
        policy::arn("resourceArn")?,
        policy::NEXT_LOWER,
        &["resourceArn", "keyspaceName"],
    )?;
    keyspaces.1.row_policy.owned = Some(RowPredicate::StringNotIn {
        operand: RowOperand {
            source: ContextSource::SelectedItem,
            path: MemberPath::selected("keyspaceName")?,
            value_type: RowValueType::String,
        },
        values: [
            "system",
            "system_schema",
            "system_schema_mcs",
            "system_multiregion_info",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect(),
    });
    let approved = vec![
        keyspaces,
        (
            "ListTables",
            policy::query(
                policy::bind(
                    policy::enumerate("tables", policy::arn("resourceArn")?, policy::NEXT_LOWER)?,
                    "keyspaceName",
                    "ListKeyspaces",
                    "keyspaceName",
                )?,
                &["resourceArn", "keyspaceName"],
            )?,
        ),
        (
            "GetTable",
            policy::query(
                policy::bind(
                    policy::bind(
                        policy::enumerate("$", policy::arn("resourceArn")?, None)?,
                        "keyspaceName",
                        "ListTables",
                        "keyspaceName",
                    )?,
                    "tableName",
                    "ListTables",
                    "tableName",
                )?,
                &["resourceArn"],
            )?,
        ),
        (
            "ListTypes",
            policy::query(
                policy::bind(
                    policy::enumerate(
                        "types",
                        Identity::CorrelatedKey(vec![
                            IdentityField::Request(MemberPath::new("keyspaceName")?),
                            IdentityField::Selected(MemberPath::selected("$")?),
                        ]),
                        policy::NEXT_LOWER,
                    )?,
                    "keyspaceName",
                    "ListKeyspaces",
                    "keyspaceName",
                )?,
                &["$"],
            )?,
        ),
    ];
    policy::finish(
        "keyspaces",
        approved,
        DEFERRED,
        "User keyspaces drive table and scalar UDT enumeration. Reserved system keyspaces expose service metadata, not user tables. Type definition details and tags remain separately unapproved.",
        &[(policy::DenyReason::Mutating, MUTATING)],
    )
}

const DEFERRED: &[&str] = ops![
    GetKeyspace GetTableAutoScalingSettings GetType ListTagsForResource
];

const MUTATING: &[&str] = ops![
    CreateKeyspace CreateTable CreateType DeleteKeyspace DeleteTable DeleteType
    RestoreTable TagResource UntagResource UpdateKeyspace UpdateTable
];

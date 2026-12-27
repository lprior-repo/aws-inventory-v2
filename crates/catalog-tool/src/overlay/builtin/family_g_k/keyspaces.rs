use super::policy;
use crate::overlay::{
    ContextSource, Identity, IdentityField, MemberPath, RowOperand, RowPredicate, RowValueType,
};

reviewed_service! {
    "keyspaces", {
        let mut keyspaces = regional!(ListKeyspaces => "keyspaces", arn("resourceArn", "keyspaceName"), policy::NEXT_LOWER)?;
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
                policy::bound_listing(
                    "tables",
                    policy::arn("resourceArn")?,
                    policy::NEXT_LOWER,
                    "keyspaceName",
                    "ListKeyspaces",
                    "keyspaceName",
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
                policy::bound_listing(
                    "types",
                    Identity::CorrelatedKey(vec![
                        IdentityField::Request(MemberPath::new("keyspaceName")?),
                        IdentityField::Selected(MemberPath::selected("$")?),
                    ]),
                    policy::NEXT_LOWER,
                    "keyspaceName",
                    "ListKeyspaces",
                    "keyspaceName",
                    &["$"],
                )?,
            ),
        ];
        approved
    };
    defer "User keyspaces drive table and scalar UDT enumeration. Reserved system keyspaces expose service metadata, not user tables. Type definition details and tags remain separately unapproved." => [GetKeyspace GetTableAutoScalingSettings GetType ListTagsForResource];
    Mutating => [
        CreateKeyspace CreateTable CreateType DeleteKeyspace DeleteTable DeleteType RestoreTable
        TagResource UntagResource UpdateKeyspace UpdateTable
    ];
}

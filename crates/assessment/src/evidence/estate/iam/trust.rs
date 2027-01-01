use super::{Fields, ValueRef, arn};
use std::collections::BTreeSet;

fn allows_assume(statement: Fields<'_, '_>) -> Option<bool> {
    if statement.text("effect")? != "Allow"
        || !matches!(
            statement.field("has_not_action"),
            Some(ValueRef::Bool(false))
        )
        || !matches!(
            statement.field("has_not_principal"),
            Some(ValueRef::Bool(false))
        )
    {
        return Some(false);
    }
    let ValueRef::List(actions) = statement.field("actions")? else {
        return None;
    };
    if actions.count().ok()? > 64 {
        return None;
    }
    let mut matched = false;
    for action in actions.iter().ok()? {
        let ValueRef::Text(text_action) = action.ok()? else {
            return None;
        };
        matched |= text_action == "sts:AssumeRole";
    }
    Some(matched)
}

pub(super) fn accounts<'a>(role: Fields<'a, '_>, partition: &str) -> Option<BTreeSet<&'a str>> {
    let summary = role.child("AssumeRolePolicyDocument")?;
    if !matches!(
        summary.field("trust_policy_values_omitted"),
        Some(ValueRef::Bool(true))
    ) {
        return None;
    }
    let ValueRef::List(statements) = summary.field("trust_statements")? else {
        return None;
    };
    if statements.count().ok()? > 128 {
        return None;
    }
    let mut result = BTreeSet::new();
    let mut remaining = 256;
    for statement in statements.iter().ok()? {
        let ValueRef::Map(root) = statement.ok()? else {
            return None;
        };
        let next_statement = Fields { root, ..role };
        if !allows_assume(next_statement)? {
            continue;
        }
        let Some(values) = next_statement.child("principals")?.lookup("AWS")? else {
            continue;
        };
        let ValueRef::List(list_values) = values else {
            return None;
        };
        remaining = usize::checked_sub(remaining, list_values.count().ok()?)?;
        for value in list_values.iter().ok()? {
            let ValueRef::Text(text_value) = value.ok()? else {
                return None;
            };
            if let Some((owner_partition, account, "root")) = arn(text_value, "iam", "")
                && owner_partition == partition
            {
                result.insert(account);
            }
        }
    }
    Some(result)
}

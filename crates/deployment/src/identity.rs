use super::{AccountId, Catalog, ClassifyError, MapRef, Stored, ValueRef, field};
use inventory_core::inventory::RegionId;

const SPECIAL: &[(&str, &str)] = &[
    ("cn-", "aws-cn"),
    ("us-gov-", "aws-us-gov"),
    ("us-iso-", "aws-iso"),
    ("us-isob-", "aws-iso-b"),
    ("eu-isoe-", "aws-iso-e"),
    ("us-isof-", "aws-iso-f"),
    ("eusc-", "aws-eusc"),
];

#[must_use]
pub fn regional_partition(region: &str) -> Option<&'static str> {
    RegionId::is_valid(region).then(|| {
        SPECIAL
            .iter()
            .find_map(|(prefix, partition)| region.starts_with(prefix).then_some(*partition))
            .unwrap_or("aws")
    })
}

fn global<'a>(arn: &'a str, service: &str) -> Option<(&'a str, &'a str, &'a str)> {
    let mut parts = arn.strip_prefix("arn:")?.splitn(5, ':');
    let partition = parts.next()?;
    if (partition != "aws" && !SPECIAL.iter().any(|(_, p)| *p == partition))
        || parts.next()? != service
        || !parts.next()?.is_empty()
    {
        return None;
    }
    Some((partition, parts.next()?, parts.next()?))
}

#[must_use]
pub fn organization_partition<'a>(arn: &'a str, member: &str) -> Option<&'a str> {
    let (partition, management, resource) = global(arn, "organizations")?;
    let (org, id) = resource.strip_prefix("account/o-")?.split_once('/')?;
    (AccountId::is_valid(management)
        && AccountId::is_valid(member)
        && id == member
        && (10..=32).contains(&org.len())
        && org
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()))
    .then_some(partition)
}

pub struct IamIdentity<'a> {
    pub partition: &'a str,
    pub path: &'a str,
    pub name: &'a str,
    pub name_field: &'static str,
}

#[must_use]
pub fn iam_identity<'a>(arn: &'a str, kind: &str, account: &str) -> Option<IamIdentity<'a>> {
    let (prefix, name_field, max_len) = match kind {
        "AWS::IAM::Role" => ("role", "RoleName", 64),
        "AWS::IAM::User" => ("user", "UserName", 64),
        "AWS::IAM::ManagedPolicy" => ("policy", "PolicyName", 128),
        "AWS::IAM::InstanceProfile" => ("instance-profile", "InstanceProfileName", 128),
        _ => return None,
    };
    let (partition, owner, resource) = global(arn, "iam")?;
    let suffix = resource.strip_prefix(prefix)?;
    let name = suffix.rsplit_once('/')?.1;
    let path = suffix.strip_suffix(name)?;
    (owner == account
        && AccountId::is_valid(owner)
        && path.starts_with('/')
        && path.len() <= 512
        && path.bytes().all(|b| b.is_ascii_graphic())
        && (1..=max_len).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_+=,.@-".contains(&b)))
    .then_some(IamIdentity {
        partition,
        path,
        name,
        name_field,
    })
}

pub(super) fn consistent(
    stored: &Stored<'_>,
    root: MapRef<'_>,
    catalog: &Catalog<'_>,
) -> Result<bool, ClassifyError> {
    let arn = match field(root, "Arn", catalog)? {
        None if !stored.id.starts_with("arn:") => return Ok(true),
        None => stored.id,
        Some(ValueRef::Text(value)) if value == stored.id => value,
        _ => return Ok(false),
    };
    if stored.kind == "AWS::IAM::ManagedPolicy"
        && global(arn, "iam").is_some_and(|(_, owner, _)| owner == "aws")
    {
        return Ok(true);
    }
    let Some(identity) = iam_identity(arn, stored.kind, stored.account) else {
        return Ok(false);
    };
    for (key, expected) in [
        ("Path", identity.path),
        (identity.name_field, identity.name),
    ] {
        if let Some(value) = field(root, key, catalog)?
            && !matches!(value, ValueRef::Text(actual) if actual == expected)
        {
            return Ok(false);
        }
    }
    Ok(true)
}

#[cfg(test)]
mod invariant_tests;

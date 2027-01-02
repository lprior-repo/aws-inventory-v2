use super::{AccountId, Catalog, KeyRef, MapRef, Stored, ValueRef, regional_partition};

pub const TASK_DEFINITION: &str = "AWS::ECS::TaskDefinition";

fn exact<'a>(bytes: &'a [u8], catalog: &Catalog<'_>, name: &str) -> Option<&'a str> {
    let root = MapRef::from_bytes_bounded(bytes).ok()?;
    let mut found = None;
    let Ok(entry_iter) = root.try_iter() else {
        return None;
    };
    for entry in entry_iter {
        let (key, value) = entry.ok()?;
        let inner_key = match key {
            KeyRef::Field(id) => catalog.field_name(id).ok()?,
            KeyRef::Name(name_key) => name_key,
        };
        if inner_key != name {
            continue;
        }
        let ValueRef::Text(text_value) = value else {
            return None;
        };
        if found.replace(text_value).is_some() {
            return None;
        }
    }
    found
}

fn resource<'a>(arn: &'a str, row: &Stored<'_>) -> Option<&'a str> {
    let mut parts = arn.strip_prefix("arn:")?.splitn(5, ':');
    if parts.next()? != regional_partition(row.region)? {
        return None;
    }
    if parts.next()? != "ecs" {
        return None;
    }
    if parts.next()? != row.region {
        return None;
    }
    if parts.next()? != row.account {
        return None;
    }
    if !AccountId::is_valid(row.account) {
        return None;
    }
    parts.next()
}

fn revision(arn: &str, row: &Stored<'_>) -> Option<()> {
    let (family, number) = resource(arn, row)?
        .strip_prefix("task-definition/")?
        .split_once(':')?;
    if !(1..=255).contains(&family.len()) {
        return None;
    }
    if !family
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
    {
        return None;
    }
    if !number.starts_with(|c: char| matches!(c, '1'..='9')) {
        return None;
    }
    if !number.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    if number.parse::<u32>().is_err() {
        return None;
    }
    Some(())
}

pub fn inactive_definition(
    row: Stored<'_>,
    catalog: Catalog<'_>,
    request: &[u8],
    facet: &[u8],
) -> bool {
    row.kind == TASK_DEFINITION
        && row.record == facet
        && revision(row.id, &row).is_some()
        && MapRef::from_bytes_bounded(facet)
            .and_then(MapRef::count)
            .ok()
            == Some(1)
        && MapRef::from_bytes_bounded(request)
            .and_then(MapRef::count)
            .ok()
            == Some(2)
        && exact(facet, &catalog, "$") == Some(row.id)
        && exact(request, &catalog, "status") == Some("INACTIVE")
        && exact(request, &catalog, "sort") == Some("ASC")
}

pub fn live_definition<'a>(row: Stored<'a>, catalog: Catalog<'_>) -> Option<&'a str> {
    let field = |name| exact(row.record, &catalog, name);
    let (prefix, identity, arn) = match row.kind {
        "AWS::ECS::Task" if field("lastStatus")? == "RUNNING" => {
            ("task/", "taskArn", field("taskDefinitionArn")?)
        }
        "AWS::ECS::Service" if field("status")? == "ACTIVE" => {
            ("service/", "serviceArn", field("taskDefinition")?)
        }
        _ => return None,
    };
    let path = resource(row.id, &row)?.strip_prefix(prefix)?;
    if field(identity)? != row.id || path.split('/').any(str::is_empty) || path.contains(':') {
        return None;
    }
    revision(arn, &row)?;
    Some(arn)
}

#[cfg(test)]
mod tests;

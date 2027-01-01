use super::pipeline::{BenchResult, Phase};
use inventory_core::{
    catalog::runtime::{CallablePlan, IdentityPart, IdentityPlan, ItemPlan, RuntimeProtocol},
    inventory::{
        AccountId, Observation, OperationId, Region, ResourceId, ResourceKey, ScopeKey, ServiceId,
        Tag, TagCoverage, TagObservation,
    },
    record::{FieldId, Key, MapRef, Record, Value, ValueRef, scalar_item, scalar_record},
};
use std::collections::BTreeMap;

pub(super) const REGION: &str = "us-east-1";

pub(super) fn workload_scope(index: usize, same_account: bool) -> BenchResult<ScopeKey> {
    if same_account {
        scope_in_one_sweep(index)
    } else {
        scope(index)
    }
}

pub(super) fn scope(shard: usize) -> BenchResult<ScopeKey> {
    let account = shard.checked_add(1).ok_or("account overflow")?;
    Ok(ScopeKey::new(
        AccountId::parse(&format!("{account:012}"))?,
        Region::parse(REGION)?,
        ServiceId::parse("dynamodb")?,
        OperationId::parse("ListTables")?,
        None,
    )?)
}

pub(super) fn scope_in_one_sweep(index: usize) -> BenchResult<ScopeKey> {
    let region = index.checked_add(1).ok_or("region index overflow")?;
    Ok(ScopeKey::new(
        AccountId::parse("000000000001")?,
        Region::parse(&format!("us-east-{region}"))?,
        ServiceId::parse("dynamodb")?,
        OperationId::parse("ListTables")?,
        None,
    )?)
}

pub(super) struct TablePage {
    pub start: usize,
    pub rows: usize,
}

impl TablePage {
    fn output(&self, path: &[FieldId]) -> BenchResult<Record> {
        let items = (0..self.rows)
            .map(|offset| {
                let index = self
                    .start
                    .checked_add(offset)
                    .ok_or("fixture index overflow")?;
                Ok(Value::Text(format!("bench-{index:012}")))
            })
            .collect::<BenchResult<Vec<_>>>()?;
        let output = path.iter().rev().fold(Value::List(items), |value, field| {
            Value::Map(BTreeMap::from([(Key::Field(*field), value)]))
        });
        Ok(Record::encode(&output)?)
    }
}

pub(super) fn decode(
    plan: &CallablePlan<'_>,
    scope: &ScopeKey,
    fixture: &TablePage,
) -> BenchResult<Vec<Observation>> {
    if plan.protocol() != RuntimeProtocol::AwsJson10 {
        return Err("ListTables benchmark requires its current AWS JSON 1.0 protocol".into());
    }
    let ItemPlan::Path(path) = plan.items() else {
        return Err("ListTables must select the modeled TableNames list".into());
    };
    let record = fixture.output(path)?;
    let Some(ValueRef::List(items)) = value_at(record.root(), path)? else {
        return Err("SDK output omitted the modeled table-name list".into());
    };
    if items.count()? != fixture.rows {
        return Err("SDK output table count mismatch".into());
    }
    items
        .try_iter()?
        .map(|item| {
            let ValueRef::Text(name) = item? else {
                return Err("decoded table name is not text".into());
            };
            let resolved_record = scalar_record(ValueRef::Text(name))?;
            let key = ResourceKey {
                account: scope.account().clone(),
                region: scope.region().clone(),
                kind: plan.kind().clone(),
                id: identity(&resolved_record, plan.identity(), scope)?,
            };
            Ok(Observation::new(
                key,
                resolved_record,
                plan.hash_exclusions(),
                Some(name.into()),
            )?)
        })
        .collect()
}

fn value_at<'a>(root: MapRef<'a>, path: &[FieldId]) -> BenchResult<Option<ValueRef<'a>>> {
    let Some((leaf, parents)) = path.split_last() else {
        return Ok(scalar_item(root)?);
    };
    let parent = parents
        .iter()
        .try_fold(Some(root), |current, field| -> BenchResult<_> {
            match current
                .map(|map| map.get_field(*field))
                .transpose()?
                .flatten()
            {
                Some(ValueRef::Map(child)) => Ok(Some(child)),
                None => Ok(None),
                _ => Err("identity parent is not a structure".into()),
            }
        })?;
    Ok(parent
        .map(|map| map.get_field(*leaf))
        .transpose()?
        .flatten())
}

fn text_at<'a>(record: &'a Record, path: &[FieldId]) -> BenchResult<&'a str> {
    match value_at(record.root(), path)? {
        Some(ValueRef::Text(text)) => Ok(text),
        _ => Err("table identity field is missing or is not text".into()),
    }
}

fn identity(record: &Record, plan: &IdentityPlan, scope: &ScopeKey) -> BenchResult<ResourceId> {
    let text = match plan {
        IdentityPlan::Arn(path) => text_at(record, path)?.to_owned(),
        IdentityPlan::Key(paths) => match paths.as_ref() {
            [path] => text_at(record, path)?.to_owned(),
            _ => return Err("table benchmark requires a scalar identity or ARN template".into()),
        },
        IdentityPlan::Template(parts) => {
            parts
                .iter()
                .try_fold(String::new(), |mut text, part| -> BenchResult<_> {
                    let value = match part {
                        IdentityPart::Literal(value) => value.as_str(),
                        IdentityPart::Field(path) => text_at(record, path)?,
                        IdentityPart::Partition => "aws",
                        IdentityPart::Account => scope.account().as_str(),
                        IdentityPart::Region => scope.region().as_str(),
                    };
                    if text.len().saturating_add(value.len()) > 4096 {
                        return Err("identity exceeds bound".into());
                    }
                    text.try_reserve(value.len())?;
                    text.push_str(value);
                    Ok(text)
                })?
        }
        IdentityPlan::Choice(_) | IdentityPlan::CorrelatedKey(_) | IdentityPlan::MapArn { .. } => {
            return Err("table benchmark requires a scalar identity or ARN template".into());
        }
    };
    Ok(ResourceId::parse(&text)?)
}

pub(super) fn tags(
    observations: &[Observation],
    start: usize,
    phase: Phase,
) -> BenchResult<Vec<TagObservation>> {
    observations
        .iter()
        .enumerate()
        .map(|(offset, observation)| {
            let index = start.checked_add(offset).ok_or("tag index overflow")?;
            let (coverage, tags) = tag_state(index, phase)?;
            Ok(TagObservation::new(
                observation.key().clone(),
                coverage,
                tags,
            )?)
        })
        .collect()
}

fn tag_state(index: usize, phase: Phase) -> BenchResult<(TagCoverage, Vec<Tag>)> {
    if phase != Phase::Initial && index.is_multiple_of(4) {
        return Ok((TagCoverage::Complete, Vec::new()));
    }
    if phase != Phase::Initial && index % 4 == 2 {
        return Ok((
            TagCoverage::Partial,
            vec![Tag::new("environment", "must-not-replace")?],
        ));
    }
    let environment = if phase != Phase::Initial && index % 4 == 1 {
        "bench-updated"
    } else {
        "bench"
    };
    Ok((
        TagCoverage::Complete,
        vec![
            Tag::new("environment", environment)?,
            Tag::new("owner", "inventory")?,
        ],
    ))
}

pub(super) fn expected_tags(rows_per_scope: usize, phase: Phase) -> BenchResult<usize> {
    let removed = if phase == Phase::Initial {
        0
    } else {
        rows_per_scope.div_ceil(4)
    };
    rows_per_scope
        .checked_sub(removed)
        .and_then(|rows| rows.checked_mul(2))
        .ok_or_else(|| "tag count overflow".into())
}

pub(super) fn expected_tag_vertices(rows_per_scope: usize, phase: Phase) -> usize {
    if rows_per_scope == 0 {
        return 0;
    }
    if phase == Phase::Initial {
        return 2;
    }
    match rows_per_scope {
        1 => 0,
        2 => 2,
        _ => 3,
    }
}

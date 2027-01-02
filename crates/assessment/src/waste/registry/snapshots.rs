use super::kinds;
use super::{Context, Disposition};
use crate::waste::wbackup01::{CoreOutcome, Observed, ProtectionState, classify_old_manual};
use inventory_core::{
    catalog::{
        Member, Service, Target,
        runtime::{IdentityPlan, ItemPlan, RuntimeCatalog, TagPlan},
    },
    inventory::ResourceKey,
    record::{FieldId, MapRef, Record, ValueRef},
};

const PROTECTION_TAG: &str = "inventory:waste-protection";
pub(super) const PROTECTION_REQUIRED: &str = "explicit snapshot protection (tag inventory:waste-protection: unprotected, legal-hold, vault-lock or retained)";
const SECONDS_PER_DAY: i64 = 86_400;

pub(super) struct Fields<'a> {
    arn: FieldId,
    snapshot_type: FieldId,
    created: FieldId,
    tags: &'a TagPlan,
}

pub(super) fn member<'a>(service: &Service<'a>, target: Target, name: &str) -> Option<Member<'a>> {
    let Target::Shape(index) = target else {
        return None;
    };
    service
        .shape(index)
        .ok()??
        .members()
        .ok()?
        .find_map(|candidate| {
            let resolved_candidate = candidate.ok()?;
            (resolved_candidate.name().ok()? == name).then_some(resolved_candidate)
        })
}

pub(super) fn item_shape<'a>(
    plan: &inventory_core::catalog::runtime::CallablePlan<'a>,
    emission: &inventory_core::catalog::runtime::ResourceEmissionPlan,
) -> Option<Target> {
    let service = plan.service();
    let Target::Shape(output) = plan.operation().output().ok()? else {
        return None;
    };
    let mut current = Target::Shape(output);
    match emission.items() {
        ItemPlan::Path(path) | ItemPlan::Select { path, .. } => {
            for items in &**path {
                let Target::Shape(index) = current else { return None };
                let member = service.shape(index).ok()?? .members().ok()? .find_map(|entry| { let resolved = entry.ok()?; (resolved.id == *items).then_some(resolved.target) })?;
                let Target::Shape(list_shape) = member else { return None };
                current = service.shape(list_shape).ok()?? .element().ok()? .unwrap_or(member);
            }
        }
        ItemPlan::Nested { parents, items, .. } => {
            for parent in &**parents {
                let Target::Shape(index) = current else { return None };
                let member = service.shape(index).ok()?? .members().ok()? .find_map(|entry| { let resolved = entry.ok()?; (resolved.id == *parent).then_some(resolved.target) })?;
                let Target::Shape(list_shape) = member else { return None };
                current = service.shape(list_shape).ok()?? .element().ok()? .unwrap_or(member);
            }
            let Target::Shape(index) = current else { return None };
            let member = service.shape(index).ok()?? .members().ok()? .find_map(|entry| { let resolved = entry.ok()?; (resolved.id == *items).then_some(resolved.target) })?;
            let Target::Shape(list_shape) = member else { return None };
            current = service.shape(list_shape).ok()?? .element().ok()? .unwrap_or(member);
        }
        ItemPlan::Root => {}
    }
    Some(current)
}

impl<'a> Fields<'a> {
    pub(super) fn new(catalog: &'a RuntimeCatalog<'_>) -> Option<Self> {
        let plan = catalog.lookup("rds", "DescribeDBSnapshots")?;
        let emission = plan
            .resource_emissions()
            .iter()
            .find(|item| item.kind().as_str() == kinds::RDS_DB_SNAPSHOT)?;
        let IdentityPlan::Arn(arn_path) = emission.identity() else {
            return None;
        };
        let [arn] = &**arn_path else { return None };
        let service = plan.service();
        let item = item_shape(plan, emission)?;
        Some(Self {
            arn: *arn,
            snapshot_type: member(&service, item, "SnapshotType")?.id,
            created: member(&service, item, "SnapshotCreateTime")?.id,
            tags: emission.tags()?,
        })
    }
}

pub(super) fn field(map: MapRef<'_>, id: FieldId) -> Option<ValueRef<'_>> {
    map.get_field(id).ok().flatten()
}

pub(super) fn protection(record: MapRef<'_>, plan: &TagPlan) -> Observed<ProtectionState> {
    let TagPlan::List { path, key, value } = plan else {
        return Observed::Missing;
    };
    let [tags] = &**path else {
        return Observed::Missing;
    };
    let Some(ValueRef::List(list)) = field(record, *tags) else {
        return Observed::Missing;
    };
    let Ok(entries) = list.try_iter() else {
        return Observed::Partial;
    };
    let mut state = Observed::Missing;
    for entry in entries {
        let Ok(ValueRef::Map(tag)) = entry else {
            return Observed::Partial;
        };
        let Some(ValueRef::Text(name)) = field(tag, *key) else {
            return Observed::Partial;
        };
        if name != PROTECTION_TAG {
            continue;
        }
        if state != Observed::Missing {
            return Observed::Partial;
        }
        state = match field(tag, *value) {
            Some(ValueRef::Text("unprotected")) => Observed::Known(ProtectionState::Unprotected),
            Some(ValueRef::Text("legal-hold")) => Observed::Known(ProtectionState::LegalHold),
            Some(ValueRef::Text("vault-lock")) => Observed::Known(ProtectionState::VaultLock),
            Some(ValueRef::Text("retained")) => Observed::Known(ProtectionState::RetainedPolicy),
            _ => return Observed::Partial,
        };
    }
    state
}

pub(super) fn created_day(root: MapRef<'_>, time_field: FieldId) -> Observed<i64> {
    match field(root, time_field) {
        Some(ValueRef::Time(time)) => Observed::Known(time.seconds().div_euclid(SECONDS_PER_DAY)),
        _ => Observed::Missing,
    }
}

pub(super) const fn day_at(milliseconds: i64) -> Observed<i64> {
    Observed::Known(milliseconds.div_euclid(1_000 * SECONDS_PER_DAY))
}

pub(super) fn manual(
    context: &Context<'_>,
    resource: &ResourceKey,
    record: &Record,
) -> Disposition {
    let Some(fields) = &context.manual_snapshot else {
        return Disposition::NotAssessed("reviewed DescribeDBSnapshots schema and tag mapping");
    };
    if !context.scope_complete(resource, "rds", "DescribeDBSnapshots") {
        return Disposition::NotAssessed(
            "complete latest DescribeDBSnapshots scope for this snapshot's account and region",
        );
    }
    let root = record.root();
    if !matches!(field(root, fields.arn), Some(ValueRef::Text(arn)) if arn == resource.id.as_str())
    {
        return Disposition::NotAssessed("Snapshot ARN matching the inventory resource ID");
    }
    let manual = match field(root, fields.snapshot_type) {
        Some(ValueRef::Text("manual")) => Observed::Known(true),
        Some(ValueRef::Text("automated" | "awsbackup" | "shared" | "public")) => {
            Observed::Known(false)
        }
        _ => Observed::Missing,
    };
    match classify_old_manual(
        created_day(root, fields.created),
        day_at(context.observed_at_ms),
        manual,
        protection(root, fields.tags),
    ) {
        CoreOutcome::Waste { age_days } => Disposition::Finding {
            reason: "Old manual DB snapshot explicitly marked unprotected; review retention with the owner",
            age_days: Some(age_days),
            savings: None,
        },
        CoreOutcome::BelowAgeThreshold { .. }
        | CoreOutcome::NotManual
        | CoreOutcome::ExclusionProtected { .. } => Disposition::NoFinding,
        CoreOutcome::MissingProtectionState => Disposition::NotAssessed(PROTECTION_REQUIRED),
        CoreOutcome::MissingManualFlag => Disposition::NotAssessed("recognized SnapshotType"),
        CoreOutcome::AmIReferenced
        | CoreOutcome::VolumeReferenced
        | CoreOutcome::MissingCreationTime
        | CoreOutcome::MissingWindowEnd
        | CoreOutcome::MissingScope
        | CoreOutcome::PartialScope
        | CoreOutcome::IncompleteScopeCoverage { .. }
        | CoreOutcome::MissingAmIReference
        | CoreOutcome::MissingVolumeReference
        | CoreOutcome::InvalidObservation { .. } => Disposition::NotAssessed(
            "valid SnapshotCreateTime at or before the snapshot observation",
        ),
    }
}

use super::kinds;
use super::{Context, Disposition};
use crate::waste::registry::snapshots::{field, item_shape, member};
use crate::waste::wbackup01::{Observed, ProtectionState};
use inventory_core::{
    catalog::{
        Target,
        runtime::{RuntimeCatalog, TagPlan},
    },
    inventory::ResourceKey,
    record::{FieldId, MapRef, Record, ValueRef},
};
use std::collections::{BTreeMap, BTreeSet};

const EC2: &str = "ec2";
const EFS: &str = "efs";
const BACKUP: &str = "backup";

const VOLUME_KIND: &str = "AWS::EC2::Volume";
const EFS_KIND: &str = "AWS::EFS::FileSystem";
const EFS_MOUNT_TARGET_KIND: &str = "AWS::EFS::MountTarget";
const RECOVERY_POINT_KIND: &str = "AWS::Backup::RecoveryPoint";

fn drill_field(
    catalog: &RuntimeCatalog<'_>,
    service: &str,
    operation: &str,
    path: &[&str],
) -> Option<FieldId> {
    let plan = catalog.lookup(service, operation)?;
    let svc = plan.service();
    let mut current = plan
        .resource_emissions()
        .iter()
        .find_map(|emission| item_shape(plan, emission))?;
    for name in path {
        let Target::Shape(index) = current else {
            return None;
        };
        let member = member(&svc, current, name)?;
        if name == path.last()? {
            return Some(member.id);
        }
        current = member.target;
        if let Target::Shape(next) = current {
            current = svc.shape(next).ok()??.element().ok()?.unwrap_or(current);
        }
    }
    None
}

fn item_field(
    catalog: &RuntimeCatalog<'_>,
    service: &str,
    operation: &str,
    name: &str,
) -> Option<FieldId> {
    let plan = catalog.lookup(service, operation)?;
    for emission in plan.resource_emissions().iter() {
        if let Some(item) = item_shape(plan, emission) {
            if let Some(m) = member(&plan.service(), item, name) {
                return Some(m.id);
            }
        }
    }
    None
}

fn text_field<'a>(root: MapRef<'a>, id: FieldId) -> Option<&'a str> {
    match field(root, id) {
        Some(ValueRef::Text(text)) => Some(text),
        _ => None,
    }
}

fn float_field(root: MapRef<'_>, id: FieldId) -> Option<f64> {
    match field(root, id) {
        Some(ValueRef::Float(v)) => Some(v.to_f64()),
        Some(ValueRef::Int(v)) => Some(v as f64),
        _ => None,
    }
}

#[derive(PartialEq)]
enum ListState {
    Missing,
    Empty,
    NonEmpty,
    Unreadable,
}

fn list_state(root: MapRef<'_>, id: FieldId) -> ListState {
    match field(root, id) {
        None => ListState::Missing,
        Some(ValueRef::List(list)) => {
            let Ok(entries) = list.try_iter() else {
                return ListState::Unreadable;
            };
            let mut any = false;
            for entry in entries {
                if entry.is_err() {
                    return ListState::Unreadable;
                }
                any = true;
            }
            if any {
                ListState::NonEmpty
            } else {
                ListState::Empty
            }
        }
        Some(_) => ListState::Unreadable,
    }
}

fn delete_at_seconds(root: MapRef<'_>, calc_id: FieldId, delete_at_id: FieldId) -> Option<i64> {
    let Some(ValueRef::Map(calc)) = field(root, calc_id) else {
        return None;
    };
    match field(calc, delete_at_id) {
        Some(ValueRef::Time(time)) => Some(time.seconds()),
        _ => None,
    }
}

fn scope<'a>(resource: &'a ResourceKey) -> (&'a str, &'a str) {
    (resource.account.as_str(), resource.region.as_str())
}

fn complete(context: &Context<'_>, resource: &ResourceKey, service: &str, operation: &str) -> bool {
    context.scope_complete(resource, service, operation)
}

pub(super) struct Inventory<'a> {
    volume_id: Option<FieldId>,
    volume_state: Option<FieldId>,
    volume_attachments: Option<FieldId>,
    efs_id: Option<FieldId>,
    efs_throughput_mode: Option<FieldId>,
    efs_provisioned: Option<FieldId>,
    efs_mount_id: Option<FieldId>,
    recovery_arn: Option<FieldId>,
    recovery_status: Option<FieldId>,
    recovery_calc: Option<FieldId>,
    recovery_delete_at: Option<FieldId>,
    volume_tags: Option<&'a TagPlan>,
    efs_tags: Option<&'a TagPlan>,
    scoped: BTreeMap<(&'a str, &'a str), Refs<'a>>,
}

#[derive(Default)]
struct Refs<'a> {
    efs_mount_ids: BTreeSet<&'a str>,
    efs_mount_unreadable: bool,
}

impl<'a> Inventory<'a> {
    pub(super) fn build(
        catalog: &'a RuntimeCatalog<'a>,
        records: &'a [(ResourceKey, Record)],
    ) -> Option<Self> {
        let volume_id = item_field(catalog, EC2, "DescribeVolumes", "VolumeId");
        let volume_state = item_field(catalog, EC2, "DescribeVolumes", "State");
        let volume_attachments = item_field(catalog, EC2, "DescribeVolumes", "Attachments");
        let efs_id = item_field(catalog, EFS, "DescribeFileSystems", "FileSystemId");
        let efs_throughput_mode = item_field(catalog, EFS, "DescribeFileSystems", "ThroughputMode");
        let efs_provisioned = item_field(
            catalog,
            EFS,
            "DescribeFileSystems",
            "ProvisionedThroughputInMibps",
        );
        let efs_mount_id = item_field(catalog, EFS, "DescribeMountTargets", "FileSystemId");
        let recovery_arn = item_field(
            catalog,
            BACKUP,
            "ListRecoveryPointsByBackupVault",
            "RecoveryPointArn",
        );
        let recovery_status =
            item_field(catalog, BACKUP, "ListRecoveryPointsByBackupVault", "Status");
        let recovery_calc = item_field(
            catalog,
            BACKUP,
            "ListRecoveryPointsByBackupVault",
            "CalculatedLifecycle",
        );
        let recovery_delete_at = drill_field(
            catalog,
            BACKUP,
            "ListRecoveryPointsByBackupVault",
            &["CalculatedLifecycle", "DeleteAt"],
        );
        let mut scoped: BTreeMap<(&str, &str), Refs> = BTreeMap::new();
        for (resource, record) in records {
            if resource.kind.as_str() != EFS_MOUNT_TARGET_KIND {
                continue;
            }
            let refs = scoped.entry(scope(resource)).or_default();
            match efs_mount_id.and_then(|id| text_field(record.root(), id)) {
                Some(file_system) => {
                    refs.efs_mount_ids.insert(file_system);
                }
                None => refs.efs_mount_unreadable = true,
            }
        }
        let volume_tags = catalog
            .lookup(EC2, "DescribeVolumes")
            .and_then(|plan| plan.resource_emissions().iter().find_map(|e| e.tags()));
        let efs_tags = catalog
            .lookup(EFS, "DescribeFileSystems")
            .and_then(|plan| plan.resource_emissions().iter().find_map(|e| e.tags()));
        Some(Self {
            volume_tags,
            efs_tags,
            volume_id,
            volume_state,
            volume_attachments,
            efs_id,
            efs_throughput_mode,
            efs_provisioned,
            efs_mount_id,
            recovery_arn,
            recovery_status,
            recovery_calc,
            recovery_delete_at,
            scoped,
        })
    }
}

#[derive(PartialEq)]
enum TagProtection {
    Unprotected,
    Protected,
    Unknown,
}

fn protection_state(tags: Option<&TagPlan>, root: MapRef<'_>) -> TagProtection {
    let Some(plan) = tags else {
        return TagProtection::Unknown;
    };
    match super::snapshots::protection(root, plan) {
        Observed::Known(ProtectionState::Unprotected) => TagProtection::Unprotected,
        Observed::Known(_) => TagProtection::Protected,
        Observed::Missing | Observed::Partial => TagProtection::Unknown,
    }
}

pub fn unattached_volume(
    context: &Context<'_>,
    resource: &ResourceKey,
    record: &Record,
) -> Disposition {
    let Some(inv) = &context.storage else {
        return Disposition::NotAssessed("reviewed EC2 DescribeVolumes catalog schema");
    };
    let (Some(id), Some(state), Some(attachments)) =
        (inv.volume_id, inv.volume_state, inv.volume_attachments)
    else {
        return Disposition::NotAssessed("reviewed EC2 DescribeVolumes catalog schema");
    };
    match protection_state(inv.volume_tags, record.root()) {
        TagProtection::Protected => return Disposition::NoFinding,
        TagProtection::Unknown => {
            return Disposition::NotAssessed(super::snapshots::PROTECTION_REQUIRED);
        }
        TagProtection::Unprotected => {}
    }
    if !complete(context, resource, EC2, "DescribeVolumes") {
        return Disposition::NotAssessed(
            "complete DescribeVolumes scope for this volume's account and region",
        );
    }
    let Some(volume) = text_field(record.root(), id) else {
        return Disposition::NotAssessed("VolumeId matching the inventory resource ID");
    };
    if volume != resource.id.as_str() {
        return Disposition::NotAssessed("VolumeId matching the inventory resource ID");
    }
    let Some(state) = text_field(record.root(), state) else {
        return Disposition::NotAssessed("State field present in text form");
    };
    if state != "available" {
        return Disposition::NoFinding;
    }
    match list_state(record.root(), attachments) {
        ListState::Empty => Disposition::Finding {
            reason: "available volume with empty Attachments in complete DescribeVolumes scope; no attachment, duration or billed GiB-month evidence",
            age_days: None,
            savings: None,
        },
        ListState::NonEmpty => Disposition::NoFinding,
        ListState::Unreadable => {
            Disposition::NotAssessed("readable Attachments list in DescribeVolumes scope")
        }
        ListState::Missing => {
            Disposition::NotAssessed("Attachments field present in DescribeVolumes scope")
        }
    }
}

pub fn unused_efs_throughput(
    context: &Context<'_>,
    resource: &ResourceKey,
    record: &Record,
) -> Disposition {
    let Some(inv) = &context.storage else {
        return Disposition::NotAssessed("reviewed EFS DescribeFileSystems catalog schema");
    };
    let (Some(id), Some(mode), Some(provisioned)) =
        (inv.efs_id, inv.efs_throughput_mode, inv.efs_provisioned)
    else {
        return Disposition::NotAssessed("reviewed EFS DescribeFileSystems catalog schema");
    };
    match protection_state(inv.efs_tags, record.root()) {
        TagProtection::Protected => return Disposition::NoFinding,
        TagProtection::Unknown => {
            return Disposition::NotAssessed(super::snapshots::PROTECTION_REQUIRED);
        }
        TagProtection::Unprotected => {}
    }
    if !complete(context, resource, EFS, "DescribeFileSystems")
        || !complete(context, resource, EFS, "DescribeMountTargets")
    {
        return Disposition::NotAssessed(
            "complete DescribeFileSystems and DescribeMountTargets scope for this file system's account and region",
        );
    }
    let Some(fs) = text_field(record.root(), id) else {
        return Disposition::NotAssessed("FileSystemId matching the inventory resource ID");
    };
    if fs != resource.id.as_str() {
        return Disposition::NotAssessed("FileSystemId matching the inventory resource ID");
    }
    let Some(mode) = text_field(record.root(), mode) else {
        return Disposition::NotAssessed("ThroughputMode field present in text form");
    };
    if mode != "provisioned" {
        return Disposition::NoFinding;
    }
    let Some(provisioned) = float_field(record.root(), provisioned) else {
        return Disposition::NotAssessed(
            "ProvisionedThroughputInMibps field present in float form",
        );
    };
    if !provisioned.is_finite() {
        return Disposition::NotAssessed("finite ProvisionedThroughputInMibps value");
    }
    if provisioned <= 0.0 {
        return Disposition::NoFinding;
    }
    let empty = Refs::default();
    let refs = inv.scoped.get(&scope(resource)).unwrap_or(&empty);
    if refs.efs_mount_unreadable {
        return Disposition::NotAssessed("readable FileSystemId in DescribeMountTargets scope");
    }
    if refs.efs_mount_ids.contains(fs) {
        return Disposition::NoFinding;
    }
    Disposition::Finding {
        reason: "provisioned file system with positive ProvisionedThroughputInMibps and no mount target in complete DescribeMountTargets scope; mount consumers and billed throughput unknown",
        age_days: None,
        savings: None,
    }
}

pub fn expired_recovery_point(
    context: &Context<'_>,
    resource: &ResourceKey,
    record: &Record,
) -> Disposition {
    let Some(inv) = &context.storage else {
        return Disposition::NotAssessed(
            "reviewed Backup ListRecoveryPointsByBackupVault catalog schema",
        );
    };
    let (Some(arn), Some(status), Some(calc), Some(delete_at)) = (
        inv.recovery_arn,
        inv.recovery_status,
        inv.recovery_calc,
        inv.recovery_delete_at,
    ) else {
        return Disposition::NotAssessed(
            "reviewed Backup ListRecoveryPointsByBackupVault catalog schema",
        );
    };
    if !complete(context, resource, BACKUP, "ListRecoveryPointsByBackupVault") {
        return Disposition::NotAssessed(
            "complete ListRecoveryPointsByBackupVault scope for this recovery point's account and region",
        );
    }
    let Some(arn) = text_field(record.root(), arn) else {
        return Disposition::NotAssessed("RecoveryPointArn matching the inventory resource ID");
    };
    if arn != resource.id.as_str() {
        return Disposition::NotAssessed("RecoveryPointArn matching the inventory resource ID");
    }
    let Some(status) = text_field(record.root(), status) else {
        return Disposition::NotAssessed("Status field present in text form");
    };
    if status != "COMPLETE" {
        return Disposition::NoFinding;
    }
    let Some(delete_at) = delete_at_seconds(record.root(), calc, delete_at) else {
        return Disposition::NotAssessed("readable CalculatedLifecycle DeleteAt");
    };
    let observed_seconds = context.observed_at_ms.div_euclid(1000);
    if delete_at < observed_seconds {
        Disposition::Finding {
            reason: "COMPLETE recovery point with CalculatedLifecycle DeleteAt earlier than the observation in complete ListRecoveryPointsByBackupVault scope; retention expiry, legal-hold and Vault Lock state unknown; protection tags not read",
            age_days: None,
            savings: None,
        }
    } else {
        Disposition::NoFinding
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use inventory_core::{
        inventory::{AccountId, Kind, Region, ResourceId},
        record::{Key, Value},
    };

    fn catalog() -> Result<RuntimeCatalog<'static>, String> {
        RuntimeCatalog::from_bytes(include_bytes!("../../../../../catalog/aws-api.catalog"))
            .map_err(|e| format!("catalog bytes: {e:?}"))
    }

    fn record(pairs: &[(FieldId, Value)]) -> Result<Record, String> {
        let map: std::collections::BTreeMap<Key, Value> = pairs
            .iter()
            .map(|(id, value)| (Key::Field(*id), value.clone()))
            .collect();
        Record::encode(&Value::Map(map)).map_err(|e| format!("record encodes: {e:?}"))
    }

    fn field_id(
        cat: &RuntimeCatalog<'_>,
        svc: &str,
        op: &str,
        name: &str,
    ) -> Result<FieldId, String> {
        item_field(cat, svc, op, name).ok_or_else(|| format!("{svc} {op} {name}"))
    }

    fn drill(
        cat: &RuntimeCatalog<'_>,
        svc: &str,
        op: &str,
        path: &[&str],
    ) -> Result<FieldId, String> {
        drill_field(cat, svc, op, path).ok_or_else(|| format!("{svc} {op} {path:?}"))
    }

    fn key(kind: &str, id: &str) -> Result<ResourceKey, String> {
        Ok(ResourceKey {
            account: AccountId::parse("123456789012").map_err(|e| format!("account: {e:?}"))?,
            region: Region::parse("us-east-1").map_err(|e| format!("region: {e:?}"))?,
            kind: Kind::parse(kind).map_err(|e| format!("kind: {e:?}"))?,
            id: ResourceId::parse(id).map_err(|e| format!("id: {e:?}"))?,
        })
    }

    fn eval<'a>(
        catalog: RuntimeCatalog<'a>,
        records: Vec<(ResourceKey, Record)>,
        complete: bool,
        f: fn(&Context<'_>, &ResourceKey, &Record) -> Disposition,
    ) -> Disposition {
        let ctx = Context::new(&catalog, &records, 86_400_000 * 100, |_, _, _| complete);
        f(&ctx, &ctx.records[0].0, &ctx.records[0].1)
    }

    fn tags_plan(
        cat: &RuntimeCatalog<'_>,
        svc: &str,
        op: &str,
    ) -> Result<(FieldId, FieldId, FieldId), String> {
        let plan = cat.lookup(svc, op).ok_or_else(|| format!("{svc} {op}"))?;
        let TagPlan::List { path, key, value } = plan
            .resource_emissions()
            .iter()
            .find_map(|e| e.tags())
            .ok_or_else(|| format!("tags plan {svc} {op}"))?
        else {
            return Err("tags plan not List".into());
        };
        let [tags] = &**path else {
            return Err("tags path".into());
        };
        Ok((*tags, *key, *value))
    }

    fn tag_record(
        pairs: &[(FieldId, Value)],
        tags: FieldId,
        key: FieldId,
        value: FieldId,
        name: &str,
        val: &str,
    ) -> Result<Record, String> {
        let mut tag = std::collections::BTreeMap::new();
        tag.insert(Key::Field(key), Value::Text(name.into()));
        tag.insert(Key::Field(value), Value::Text(val.into()));
        let mut all: Vec<(FieldId, Value)> = pairs.to_vec();
        all.push((tags, Value::List(vec![Value::Map(tag)])));
        record(&all)
    }

    #[test]
    fn unattached_volume_finding_no_finding_missing_scope_unreadable() -> Result<(), String> {
        let cat = catalog()?;
        let id = field_id(&cat, EC2, "DescribeVolumes", "VolumeId")?;
        let state = field_id(&cat, EC2, "DescribeVolumes", "State")?;
        let attachments = field_id(&cat, EC2, "DescribeVolumes", "Attachments")?;
        let (tags, tkey, tval) = tags_plan(&cat, EC2, "DescribeVolumes")?;
        let vol = "vol-01234567";
        let unprotected = tag_record(
            &[
                (id, Value::Text(vol.into())),
                (state, Value::Text("available".into())),
                (attachments, Value::List(vec![])),
            ],
            tags,
            tkey,
            tval,
            "inventory:waste-protection",
            "unprotected",
        )?;
        assert!(matches!(
            eval(
                cat.clone(),
                vec![(key(VOLUME_KIND, vol)?, unprotected.clone())],
                true,
                unattached_volume
            ),
            Disposition::Finding { .. }
        ));
        let protected = tag_record(
            &[
                (id, Value::Text(vol.into())),
                (state, Value::Text("available".into())),
                (attachments, Value::List(vec![])),
            ],
            tags,
            tkey,
            tval,
            "inventory:waste-protection",
            "legal-hold",
        )?;
        assert_eq!(
            eval(
                cat.clone(),
                vec![(key(VOLUME_KIND, vol)?, protected)],
                true,
                unattached_volume
            ),
            Disposition::NoFinding
        );
        let no_tags = record(&[
            (id, Value::Text(vol.into())),
            (state, Value::Text("available".into())),
            (attachments, Value::List(vec![])),
        ])?;
        assert!(matches!(
            eval(
                cat.clone(),
                vec![(key(VOLUME_KIND, vol)?, no_tags)],
                true,
                unattached_volume
            ),
            Disposition::NotAssessed(_)
        ));
        let attached = tag_record(
            &[
                (id, Value::Text(vol.into())),
                (state, Value::Text("available".into())),
                (
                    attachments,
                    Value::List(vec![Value::Map(std::collections::BTreeMap::new())]),
                ),
            ],
            tags,
            tkey,
            tval,
            "inventory:waste-protection",
            "unprotected",
        )?;
        assert_eq!(
            eval(
                cat.clone(),
                vec![(key(VOLUME_KIND, vol)?, attached)],
                true,
                unattached_volume
            ),
            Disposition::NoFinding
        );
        let unreadable = tag_record(
            &[
                (id, Value::Text(vol.into())),
                (state, Value::Text("available".into())),
                (attachments, Value::Text("x".into())),
            ],
            tags,
            tkey,
            tval,
            "inventory:waste-protection",
            "unprotected",
        )?;
        assert!(matches!(
            eval(
                cat.clone(),
                vec![(key(VOLUME_KIND, vol)?, unreadable)],
                true,
                unattached_volume
            ),
            Disposition::NotAssessed(_)
        ));
        assert!(matches!(
            eval(
                cat,
                vec![(key(VOLUME_KIND, vol)?, unprotected.clone())],
                false,
                unattached_volume
            ),
            Disposition::NotAssessed(_)
        ));
        Ok(())
    }

    #[test]
    fn unused_efs_throughput_finding_no_finding_missing_scope_unreadable() -> Result<(), String> {
        let cat = catalog()?;
        let id = field_id(&cat, EFS, "DescribeFileSystems", "FileSystemId")?;
        let mode = field_id(&cat, EFS, "DescribeFileSystems", "ThroughputMode")?;
        let provisioned = field_id(
            &cat,
            EFS,
            "DescribeFileSystems",
            "ProvisionedThroughputInMibps",
        )?;
        let (tags, tkey, tval) = tags_plan(&cat, EFS, "DescribeFileSystems")?;
        let fs = "fs-01234567";
        let unprotected = tag_record(
            &[
                (id, Value::Text(fs.into())),
                (mode, Value::Text("provisioned".into())),
                (
                    provisioned,
                    Value::Float(inventory_core::record::Float::new(100.0)),
                ),
            ],
            tags,
            tkey,
            tval,
            "inventory:waste-protection",
            "unprotected",
        )?;
        assert!(matches!(
            eval(
                cat.clone(),
                vec![(key(EFS_KIND, fs)?, unprotected)],
                true,
                unused_efs_throughput
            ),
            Disposition::Finding { .. }
        ));
        let bursting = tag_record(
            &[
                (id, Value::Text(fs.into())),
                (mode, Value::Text("bursting".into())),
                (
                    provisioned,
                    Value::Float(inventory_core::record::Float::new(100.0)),
                ),
            ],
            tags,
            tkey,
            tval,
            "inventory:waste-protection",
            "unprotected",
        )?;
        assert_eq!(
            eval(
                cat.clone(),
                vec![(key(EFS_KIND, fs)?, bursting)],
                true,
                unused_efs_throughput
            ),
            Disposition::NoFinding
        );
        let zero = tag_record(
            &[
                (id, Value::Text(fs.into())),
                (mode, Value::Text("provisioned".into())),
                (
                    provisioned,
                    Value::Float(inventory_core::record::Float::new(0.0)),
                ),
            ],
            tags,
            tkey,
            tval,
            "inventory:waste-protection",
            "unprotected",
        )?;
        assert_eq!(
            eval(
                cat.clone(),
                vec![(key(EFS_KIND, fs)?, zero)],
                true,
                unused_efs_throughput
            ),
            Disposition::NoFinding
        );
        for nonfinite in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let nonfinite_record = tag_record(
                &[
                    (id, Value::Text(fs.into())),
                    (mode, Value::Text("provisioned".into())),
                    (
                        provisioned,
                        Value::Float(inventory_core::record::Float::new(nonfinite)),
                    ),
                ],
                tags,
                tkey,
                tval,
                "inventory:waste-protection",
                "unprotected",
            )?;
            assert_eq!(
                eval(
                    cat.clone(),
                    vec![(key(EFS_KIND, fs)?, nonfinite_record)],
                    true,
                    unused_efs_throughput
                ),
                Disposition::NotAssessed("finite ProvisionedThroughputInMibps value")
            );
        }
        let no_tags = record(&[
            (id, Value::Text(fs.into())),
            (mode, Value::Text("provisioned".into())),
            (
                provisioned,
                Value::Float(inventory_core::record::Float::new(100.0)),
            ),
        ])?;
        assert!(matches!(
            eval(
                cat,
                vec![(key(EFS_KIND, fs)?, no_tags)],
                true,
                unused_efs_throughput
            ),
            Disposition::NotAssessed(_)
        ));
        Ok(())
    }

    #[test]
    fn expired_recovery_point_finding_no_finding_missing_scope_unreadable() -> Result<(), String> {
        let cat = catalog()?;
        let arn = field_id(
            &cat,
            BACKUP,
            "ListRecoveryPointsByBackupVault",
            "RecoveryPointArn",
        )?;
        let status = field_id(&cat, BACKUP, "ListRecoveryPointsByBackupVault", "Status")?;
        let calc = field_id(
            &cat,
            BACKUP,
            "ListRecoveryPointsByBackupVault",
            "CalculatedLifecycle",
        )?;
        let delete_at = drill(
            &cat,
            BACKUP,
            "ListRecoveryPointsByBackupVault",
            &["CalculatedLifecycle", "DeleteAt"],
        )?;
        let rp = "arn:aws:backup:us-east-1:123456789012:recovery-point:01234567";
        let old_time = inventory_core::record::Time::new(86_400 * 50, 0)
            .map_err(|e| format!("time: {e:?}"))?;
        let mut old_map = std::collections::BTreeMap::new();
        old_map.insert(Key::Field(delete_at), Value::Time(old_time));
        let expired = record(&[
            (arn, Value::Text(rp.into())),
            (status, Value::Text("COMPLETE".into())),
            (calc, Value::Map(old_map)),
        ])?;
        assert!(
            matches!(eval(cat.clone(), vec![(key(RECOVERY_POINT_KIND, rp)?, expired.clone())], true, expired_recovery_point), Disposition::Finding { reason, .. } if reason.ends_with("; protection tags not read"))
        );
        assert!(matches!(
            eval(
                cat.clone(),
                vec![(key(RECOVERY_POINT_KIND, rp)?, expired)],
                false,
                expired_recovery_point
            ),
            Disposition::NotAssessed(_)
        ));
        let future_time = inventory_core::record::Time::new(86_400 * 200, 0)
            .map_err(|e| format!("time: {e:?}"))?;
        let mut future_map = std::collections::BTreeMap::new();
        future_map.insert(Key::Field(delete_at), Value::Time(future_time));
        let future = record(&[
            (arn, Value::Text(rp.into())),
            (status, Value::Text("COMPLETE".into())),
            (calc, Value::Map(future_map)),
        ])?;
        assert_eq!(
            eval(
                cat.clone(),
                vec![(key(RECOVERY_POINT_KIND, rp)?, future)],
                true,
                expired_recovery_point
            ),
            Disposition::NoFinding
        );
        let unreadable = record(&[
            (arn, Value::Text(rp.into())),
            (status, Value::Text("COMPLETE".into())),
        ])?;
        assert!(matches!(
            eval(
                cat,
                vec![(key(RECOVERY_POINT_KIND, rp)?, unreadable)],
                true,
                expired_recovery_point
            ),
            Disposition::NotAssessed(_)
        ));
        Ok(())
    }
}

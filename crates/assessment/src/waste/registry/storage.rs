use super::kinds;
use super::{Context, Disposition};
use crate::waste::registry::snapshots::{field, item_shape, member};
use inventory_core::{
    catalog::{Target, runtime::RuntimeCatalog},
    inventory::ResourceKey,
    record::{FieldId, MapRef, Record, ValueRef},
};
use std::collections::{BTreeMap, BTreeSet};

const EC2: &str = "ec2";
const EFS: &str = "efs";
const BACKUP: &str = "backup";

const VOLUME_KIND: &str = "AWS::EC2::Volume";
const IMAGE_KIND: &str = "AWS::EC2::Image";
const INSTANCE_KIND: &str = "AWS::EC2::Instance";
const LAUNCH_TEMPLATE_VERSION_KIND: &str = "AWS::EC2::LaunchTemplateVersion";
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
    let mut current = plan.operation().output().ok()?;
    for name in path {
        let Target::Shape(index) = current else { return None };
        let shape = svc.shape(index).ok()??;
        let member = shape.members().ok()?.find_map(|entry| {
            let resolved = entry.ok()?;
            (resolved.name().ok()? == *name).then_some(resolved)
        })?;
        if let Some(last) = path.last() {
            if name == last {
                return Some(member.id);
            }
        }
        let Target::Shape(next) = member.target else { return None };
        let shape = svc.shape(next).ok()??;
        current = shape.element().ok()??;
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
            let svc = plan.service();
            if let Some(m) = member(&svc, item, name) {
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

fn list_present(root: MapRef<'_>, id: FieldId) -> Option<bool> {
    match field(root, id) {
        Some(ValueRef::List(list)) => Some(list.try_iter().is_ok()),
        Some(_) => Some(false),
        None => None,
    }
}

fn list_non_empty(root: MapRef<'_>, id: FieldId) -> Option<bool> {
    match field(root, id) {
        Some(ValueRef::List(list)) => {
            let Ok(entries) = list.try_iter() else { return Some(false); };
            let mut any = false;
            for entry in entries {
                if entry.is_ok() { any = true; }
            }
            Some(any)
        }
        Some(_) => Some(false),
        None => None,
    }
}

fn time_day(root: MapRef<'_>, id: FieldId) -> Option<i64> {
    match field(root, id) {
        Some(ValueRef::Time(time)) => Some(time.seconds().div_euclid(86_400)),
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
    volume_attachments: Option<FieldId>,
    image_id: Option<FieldId>,
    image_mappings: Option<FieldId>,
    instance_image_id: Option<FieldId>,
    launch_template_image_id: Option<FieldId>,
    efs_id: Option<FieldId>,
    efs_state: Option<FieldId>,
    efs_mount_id: Option<FieldId>,
    efs_mount_state: Option<FieldId>,
    recovery_arn: Option<FieldId>,
    recovery_created: Option<FieldId>,
    recovery_tier: Option<FieldId>,
    scoped: BTreeMap<(&'a str, &'a str), Refs<'a>>,
}

#[derive(Default)]
struct Refs<'a> {
    instance_image_ids: BTreeSet<&'a str>,
    launch_template_image_ids: BTreeSet<&'a str>,
    efs_mount_ids: BTreeSet<&'a str>,
    instance_unreadable: bool,
    launch_template_unreadable: bool,
    efs_mount_unreadable: bool,
    incomplete_ops: BTreeSet<(&'static str, &'static str)>,
}

impl<'a> Inventory<'a> {
    pub(super) fn build(
        catalog: &'a RuntimeCatalog<'a>,
        records: &'a [(ResourceKey, Record)],
        complete: impl Fn(&ResourceKey, &str, &str) -> bool,
    ) -> Option<Self> {
        let volume_id = item_field(catalog, EC2, "DescribeVolumes", "VolumeId");
        let volume_attachments = item_field(catalog, EC2, "DescribeVolumes", "Attachments");
        let image_id = item_field(catalog, EC2, "DescribeImages", "ImageId");
        let image_mappings = item_field(catalog, EC2, "DescribeImages", "BlockDeviceMappings");
        let instance_image_id = drill_field(catalog, EC2, "DescribeInstances", &["Reservations", "Instances", "ImageId"]);
        let launch_template_image_id = item_field(
            catalog,
            EC2,
            "DescribeLaunchTemplateVersions",
            "ImageId",
        );
        let efs_id = item_field(catalog, EFS, "DescribeFileSystems", "FileSystemId");
        let efs_state = item_field(catalog, EFS, "DescribeFileSystems", "LifeCycleState");
        let efs_mount_id = item_field(catalog, EFS, "DescribeMountTargets", "FileSystemId");
        let efs_mount_state = item_field(catalog, EFS, "DescribeMountTargets", "LifeCycleState");
        let recovery_arn = item_field(
            catalog,
            BACKUP,
            "ListRecoveryPointsByBackupVault",
            "RecoveryPointArn",
        );
        let recovery_created = item_field(
            catalog,
            BACKUP,
            "ListRecoveryPointsByBackupVault",
            "CreationDate",
        );
        let recovery_tier = item_field(
            catalog,
            BACKUP,
            "ListRecoveryPointsByBackupVault",
            "Status",
        );
        let mut scoped: BTreeMap<(&str, &str), Refs> = BTreeMap::new();
        for (resource, _) in records {
            let op: Option<(&'static str, &'static str)> = match resource.kind.as_str() {
                INSTANCE_KIND => Some((EC2, "DescribeInstances")),
                LAUNCH_TEMPLATE_VERSION_KIND => Some((EC2, "DescribeLaunchTemplateVersions")),
                EFS_MOUNT_TARGET_KIND => Some((EFS, "DescribeMountTargets")),
                _ => None,
            };
            if let Some((svc, op)) = op {
                if !complete(resource, svc, op) {
                    scoped.entry(scope(resource)).or_default().incomplete_ops.insert((svc, op));
                }
            }
        }
        for (resource, record) in records {
            let refs = scoped.entry(scope(resource)).or_default();
            match resource.kind.as_str() {
                INSTANCE_KIND if complete(resource, EC2, "DescribeInstances") => {
                    if let Some(id) = instance_image_id {
                        match text_field(record.root(), id) {
                            Some(image) => { refs.instance_image_ids.insert(image); }
                            None if field(record.root(), id).is_some() => {
                                refs.instance_unreadable = true;
                            }
                            _ => {}
                        }
                    }
                }
                LAUNCH_TEMPLATE_VERSION_KIND if complete(resource, EC2, "DescribeLaunchTemplateVersions") => {
                    if let Some(id) = launch_template_image_id {
                        match text_field(record.root(), id) {
                            Some(image) => { refs.launch_template_image_ids.insert(image); }
                            None if field(record.root(), id).is_some() => {
                                refs.launch_template_unreadable = true;
                            }
                            _ => {}
                        }
                    }
                }
                EFS_MOUNT_TARGET_KIND if complete(resource, EFS, "DescribeMountTargets") => {
                    if let (Some(id), Some(state)) = (efs_mount_id, efs_mount_state) {
                        match text_field(record.root(), id) {
                            Some(fs) => {
                                if let Some(s) = text_field(record.root(), state) {
                                    if s == "available" {
                                        refs.efs_mount_ids.insert(fs);
                                    }
                                } else if field(record.root(), state).is_some() {
                                    refs.efs_mount_unreadable = true;
                                }
                            }
                            None if field(record.root(), id).is_some() => {
                                refs.efs_mount_unreadable = true;
                            }
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
        }
        Some(Self {
            volume_id,
            volume_attachments,
            image_id,
            image_mappings,
            instance_image_id,
            launch_template_image_id,
            efs_id,
            efs_state,
            efs_mount_id,
            efs_mount_state,
            recovery_arn,
            recovery_created,
            recovery_tier,
            scoped,
        })
    }
}

fn incomplete(refs: &Refs, ops: &[(&str, &str)]) -> bool {
    ops.iter().any(|(svc, op)| refs.incomplete_ops.contains(&(*svc, *op)))
}

pub fn unattached_volume(
    context: &Context<'_>,
    resource: &ResourceKey,
    record: &Record,
) -> Disposition {
    let Some(inv) = &context.storage else {
        return Disposition::NotAssessed("reviewed EC2 DescribeVolumes catalog schema");
    };
    let (Some(id), Some(attachments)) = (inv.volume_id, inv.volume_attachments) else {
        return Disposition::NotAssessed("reviewed EC2 DescribeVolumes catalog schema");
    };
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
    match list_present(record.root(), attachments) {
        Some(true) => {
            if list_non_empty(record.root(), attachments).unwrap_or(false) {
                return Disposition::NoFinding;
            }
            Disposition::Finding {
                reason: "volume with empty Attachments in complete DescribeVolumes scope; no attachment, duration or billed GiB-month evidence",
                age_days: None,
                savings: None,
            }
        }
        Some(false) => Disposition::NotAssessed("readable Attachments list in DescribeVolumes scope"),
        None => Disposition::NotAssessed("Attachments field present in DescribeVolumes scope"),
    }
}

pub fn stale_ami_backing_chain(
    context: &Context<'_>,
    resource: &ResourceKey,
    record: &Record,
) -> Disposition {
    let Some(inv) = &context.storage else {
        return Disposition::NotAssessed("reviewed EC2 DescribeImages catalog schema");
    };
    let (Some(id), Some(mappings)) = (inv.image_id, inv.image_mappings) else {
        return Disposition::NotAssessed("reviewed EC2 DescribeImages catalog schema");
    };
    if !complete(context, resource, EC2, "DescribeImages")
        || !complete(context, resource, EC2, "DescribeInstances")
        || !complete(context, resource, EC2, "DescribeLaunchTemplateVersions")
    {
        return Disposition::NotAssessed(
            "complete DescribeImages, DescribeInstances and DescribeLaunchTemplateVersions scope for this image's account and region",
        );
    }
    let Some(image) = text_field(record.root(), id) else {
        return Disposition::NotAssessed("ImageId matching the inventory resource ID");
    };
    if image != resource.id.as_str() {
        return Disposition::NotAssessed("ImageId matching the inventory resource ID");
    }
    match list_present(record.root(), mappings) {
        Some(true) => {}
        Some(false) => return Disposition::NotAssessed("readable BlockDeviceMappings in DescribeImages scope"),
        None => return Disposition::NotAssessed("BlockDeviceMappings field present in DescribeImages scope"),
    }
    let Some(refs) = inv.scoped.get(&scope(resource)) else {
        return Disposition::Finding {
            reason: "image with backing snapshot and no instance or launch template reference in complete scope; billed snapshot bytes unknown",
            age_days: None,
            savings: None,
        };
    };
    if incomplete(refs, &[("ec2", "DescribeInstances"), ("ec2", "DescribeLaunchTemplateVersions")]) {
        return Disposition::NotAssessed(
            "complete DescribeInstances and DescribeLaunchTemplateVersions scope for this image's account and region",
        );
    }
    if refs.instance_unreadable || refs.launch_template_unreadable {
        return Disposition::NotAssessed("readable ImageId in complete DescribeInstances and DescribeLaunchTemplateVersions scope");
    }
    if refs.instance_image_ids.contains(image) || refs.launch_template_image_ids.contains(image) {
        return Disposition::NoFinding;
    }
    Disposition::Finding {
        reason: "image with backing snapshot and no instance or launch template reference in complete scope; billed snapshot bytes unknown",
        age_days: None,
        savings: None,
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
    let (Some(id), Some(state)) = (inv.efs_id, inv.efs_state) else {
        return Disposition::NotAssessed("reviewed EFS DescribeFileSystems catalog schema");
    };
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
    let Some(state) = text_field(record.root(), state) else {
        return Disposition::NotAssessed("State field present in text form");
    };
    if state != "available" {
        return Disposition::NoFinding;
    }
    let Some(refs) = inv.scoped.get(&scope(resource)) else {
        return Disposition::Finding {
            reason: "available file system with no mount target in complete DescribeMountTargets scope; mount consumers and billed throughput unknown",
            age_days: None,
            savings: None,
        };
    };
    if incomplete(refs, &[(EFS, "DescribeMountTargets")]) {
        return Disposition::NotAssessed(
            "complete DescribeMountTargets scope for this file system's account and region",
        );
    }
    if refs.efs_mount_unreadable {
        return Disposition::NotAssessed("readable FileSystemId and State in DescribeMountTargets scope");
    }
    if refs.efs_mount_ids.contains(fs) {
        return Disposition::NoFinding;
    }
    Disposition::Finding {
        reason: "available file system with no mount target in complete DescribeMountTargets scope; mount consumers and billed throughput unknown",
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
        return Disposition::NotAssessed("reviewed Backup DescribeRecoveryPointsByBackupVault catalog schema");
    };
    let (Some(arn), Some(created), Some(tier)) = (inv.recovery_arn, inv.recovery_created, inv.recovery_tier) else {
        return Disposition::NotAssessed("reviewed Backup DescribeRecoveryPointsByBackupVault catalog schema");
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
    let Some(tier) = text_field(record.root(), tier) else {
        return Disposition::NotAssessed("StorageTier field present in text form");
    };
    let Some(day) = time_day(record.root(), created) else {
        return Disposition::NotAssessed("valid CreationDate at or before the observation");
    };
    let age = context.observed_at_ms.div_euclid(86_400_000) - day;
    if tier == "COMPLETE" && age >= 30 {
        Disposition::Finding {
            reason: "WARM recovery point older than 30 days in complete DescribeRecoveryPointsByBackupVault scope; retention expiry, legal-hold and Vault Lock state unknown",
            age_days: Some(age),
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

    fn catalog() -> RuntimeCatalog<'static> {
        RuntimeCatalog::from_bytes(include_bytes!("../../../../../catalog/aws-api.catalog")).expect("catalog bytes")
    }

    fn record_with(id: FieldId, value: Value) -> Record {
        Record::encode(&Value::Map(std::collections::BTreeMap::from([(Key::Field(id), value)]))).expect("record encodes")
    }

    fn record_two(a: FieldId, av: Value, b: FieldId, bv: Value) -> Record {
        Record::encode(&Value::Map(std::collections::BTreeMap::from([(Key::Field(a), av), (Key::Field(b), bv)]))).expect("record encodes")
    }

    fn key(kind: &str, id: &str) -> ResourceKey {
        ResourceKey {
            account: AccountId::parse("123456789012").expect("account"),
            region: Region::parse("us-east-1").expect("region"),
            kind: Kind::parse(kind).expect("kind"),
            id: ResourceId::parse(id).expect("id"),
        }
    }

    fn eval<'a>(catalog: RuntimeCatalog<'a>, records: Vec<(ResourceKey, Record)>, complete: bool, f: fn(&Context<'_>, &ResourceKey, &Record) -> Disposition) -> Disposition {
        let ctx = Context::new(&catalog, &records, 86_400_000 * 100, |_, _, _| complete);
        f(&ctx, &ctx.records[0].0, &ctx.records[0].1)
    }

    #[test]
    fn unattached_volume_finding_no_finding_missing_scope_unreadable() {
        let cat = catalog();
        let id = item_field(&cat, EC2, "DescribeVolumes", "VolumeId").expect("VolumeId");
        let attachments = item_field(&cat, EC2, "DescribeVolumes", "Attachments").expect("Attachments");
        let vol = "vol-01234567";
        assert!(matches!(eval(cat.clone(), vec![(key(VOLUME_KIND, vol), record_two(id, Value::Text(vol.into()), attachments, Value::List(vec![])))], true, unattached_volume), Disposition::Finding { .. }));
        assert_eq!(eval(cat.clone(), vec![(key(VOLUME_KIND, vol), record_two(id, Value::Text(vol.into()), attachments, Value::List(vec![Value::Map(std::collections::BTreeMap::new())])))], true, unattached_volume), Disposition::NoFinding);
        assert!(matches!(eval(cat.clone(), vec![(key(VOLUME_KIND, vol), record_two(id, Value::Text(vol.into()), attachments, Value::Text("x".into())))], true, unattached_volume), Disposition::NotAssessed(_)));
        assert!(matches!(eval(cat, vec![(key(VOLUME_KIND, vol), record_two(id, Value::Text(vol.into()), attachments, Value::List(vec![])))], false, unattached_volume), Disposition::NotAssessed(_)));
    }

    #[test]
    fn stale_ami_backing_chain_finding_no_finding_missing_scope_unreadable() {
        let cat = catalog();
        let id = item_field(&cat, EC2, "DescribeImages", "ImageId").expect("ImageId");
        let mappings = item_field(&cat, EC2, "DescribeImages", "BlockDeviceMappings").expect("BlockDeviceMappings");
        let image = "ami-01234567";
        assert!(matches!(eval(cat.clone(), vec![(key(IMAGE_KIND, image), record_two(id, Value::Text(image.into()), mappings, Value::List(vec![Value::Map(std::collections::BTreeMap::new())])))], true, stale_ami_backing_chain), Disposition::Finding { .. }));
        let inst_id = drill_field(&cat, EC2, "DescribeInstances", &["Reservations", "Instances", "ImageId"]).expect("DescribeInstances ImageId");
        assert_eq!(eval(cat.clone(), vec![(key(IMAGE_KIND, image), record_two(id, Value::Text(image.into()), mappings, Value::List(vec![Value::Map(std::collections::BTreeMap::new())]))), (key(INSTANCE_KIND, "i-01234567"), record_with(inst_id, Value::Text(image.into())))], true, stale_ami_backing_chain), Disposition::NoFinding);
        assert!(matches!(eval(cat.clone(), vec![(key(IMAGE_KIND, image), record_two(id, Value::Text(image.into()), mappings, Value::Text("x".into())))], true, stale_ami_backing_chain), Disposition::NotAssessed(_)));
        assert!(matches!(eval(cat, vec![(key(IMAGE_KIND, image), record_two(id, Value::Text(image.into()), mappings, Value::List(vec![Value::Map(std::collections::BTreeMap::new())])))], false, stale_ami_backing_chain), Disposition::NotAssessed(_)));
    }

    #[test]
    fn unused_efs_throughput_finding_no_finding_missing_scope_unreadable() {
        let cat = catalog();
        let id = item_field(&cat, EFS, "DescribeFileSystems", "FileSystemId").expect("FileSystemId");
        let state = item_field(&cat, EFS, "DescribeFileSystems", "LifeCycleState").expect("LifeCycleState");
        let fs = "fs-01234567";
        assert!(matches!(eval(cat.clone(), vec![(key(EFS_KIND, fs), record_two(id, Value::Text(fs.into()), state, Value::Text("available".into())))], true, unused_efs_throughput), Disposition::Finding { .. }));
        let mount_id = item_field(&cat, EFS, "DescribeMountTargets", "FileSystemId").expect("DescribeMountTargets FileSystemId");
        let mount_state = item_field(&cat, EFS, "DescribeMountTargets", "LifeCycleState").expect("DescribeMountTargets LifeCycleState");
        assert_eq!(eval(cat.clone(), vec![(key(EFS_KIND, fs), record_two(id, Value::Text(fs.into()), state, Value::Text("available".into()))), (key(EFS_MOUNT_TARGET_KIND, "mt-01234567"), record_two(mount_id, Value::Text(fs.into()), mount_state, Value::Text("available".into())))], true, unused_efs_throughput), Disposition::NoFinding);
        assert!(matches!(eval(cat.clone(), vec![(key(EFS_KIND, fs), record_two(id, Value::Text(fs.into()), state, Value::Bool(true)))], true, unused_efs_throughput), Disposition::NotAssessed(_)));
        assert!(matches!(eval(cat, vec![(key(EFS_KIND, fs), record_two(id, Value::Text(fs.into()), state, Value::Text("available".into())))], false, unused_efs_throughput), Disposition::NotAssessed(_)));
    }

    #[test]
    fn expired_recovery_point_finding_no_finding_missing_scope_unreadable() {
        let cat = catalog();
        let arn = item_field(&cat, BACKUP, "ListRecoveryPointsByBackupVault", "RecoveryPointArn").expect("RecoveryPointArn");
        let created = item_field(&cat, BACKUP, "ListRecoveryPointsByBackupVault", "CreationDate").expect("CreationDate");
        let tier = item_field(&cat, BACKUP, "ListRecoveryPointsByBackupVault", "Status").expect("Status");
        let rp = "arn:aws:backup:us-east-1:123456789012:recovery-point:01234567";
        let mut m = std::collections::BTreeMap::new();
        m.insert(Key::Field(arn), Value::Text(rp.into()));
        m.insert(Key::Field(created), Value::Time(inventory_core::record::Time::new(86_400 * 50, 0).expect("time")));
        m.insert(Key::Field(tier), Value::Text("COMPLETE".into()));
        let old = Record::encode(&Value::Map(m)).expect("record encodes");
        assert!(matches!(eval(cat.clone(), vec![(key(RECOVERY_POINT_KIND, rp), old.clone())], true, expired_recovery_point), Disposition::Finding { .. }));
        let mut m2 = std::collections::BTreeMap::new();
        m2.insert(Key::Field(arn), Value::Text(rp.into()));
        m2.insert(Key::Field(created), Value::Time(inventory_core::record::Time::new(86_400 * 99, 0).expect("time")));
        m2.insert(Key::Field(tier), Value::Text("COMPLETE".into()));
        let cold = Record::encode(&Value::Map(m2)).expect("record encodes");
        assert_eq!(eval(cat.clone(), vec![(key(RECOVERY_POINT_KIND, rp), cold)], true, expired_recovery_point), Disposition::NoFinding);
        let mut m3 = std::collections::BTreeMap::new();
        m3.insert(Key::Field(arn), Value::Text(rp.into()));
        m3.insert(Key::Field(created), Value::Text("2024-01-01".into()));
        m3.insert(Key::Field(tier), Value::Text("COMPLETE".into()));
        let bad = Record::encode(&Value::Map(m3)).expect("record encodes");
        assert!(matches!(eval(cat.clone(), vec![(key(RECOVERY_POINT_KIND, rp), bad)], true, expired_recovery_point), Disposition::NotAssessed(_)));
        assert!(matches!(eval(cat, vec![(key(RECOVERY_POINT_KIND, rp), old)], false, expired_recovery_point), Disposition::NotAssessed(_)));
    }
}

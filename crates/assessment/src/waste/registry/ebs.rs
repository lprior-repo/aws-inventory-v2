use super::{
    Context, Disposition, kinds,
    snapshots::{PROTECTION_REQUIRED, field, item_shape, member, protection},
};
use crate::waste::wbackup01::{CoreOutcome, Observed, classify_unreferenced_ebs};
use inventory_core::{
    catalog::{
        Target,
        runtime::{RuntimeCatalog, TagPlan},
    },
    inventory::ResourceKey,
    record::{FieldId, MapRef, Record, ValueRef},
};
use std::collections::{BTreeMap, BTreeSet};

pub(super) const REQUIRED_SCOPES: [&str; 4] = [
    "DescribeSnapshots",
    "DescribeImages",
    "DescribeVolumes",
    "DescribeLockedSnapshots",
];
const SCOPES_MISSING: &str = "complete same-account and same-region DescribeSnapshots, DescribeImages, DescribeVolumes and DescribeLockedSnapshots";
const REFERENCES_MISSING: &str = "readable same-account AMI and volume snapshot references";

#[derive(Clone, Copy)]
struct ImageFields {
    mappings: FieldId,
    ebs: FieldId,
    snapshot: FieldId,
}

struct Fields<'a> {
    snapshot_id: FieldId,
    snapshot_created: FieldId,
    snapshot_tags: &'a TagPlan,
    volume_snapshot: FieldId,
    image: ImageFields,
}

#[derive(Default)]
struct References<'a> {
    ami: BTreeSet<&'a str>,
    volume: BTreeSet<&'a str>,
    locked: BTreeSet<&'a str>,
    unreadable: bool,
}

pub(super) struct Inventory<'a> {
    fields: Fields<'a>,
    scoped: BTreeMap<(&'a str, &'a str), References<'a>>,
}

impl<'a> Fields<'a> {
    fn load(catalog: &'a RuntimeCatalog<'_>) -> Option<Self> {
        let snapshots = catalog.lookup("ec2", "DescribeSnapshots")?;
        let emission = snapshots.resource_emissions().primary();
        let item = item_shape(snapshots, emission)?;
        let service = snapshots.service();
        let volumes = catalog.lookup("ec2", "DescribeVolumes")?;
        let volume = item_shape(volumes, volumes.resource_emissions().primary())?;
        let images = catalog.lookup("ec2", "DescribeImages")?;
        let image = item_shape(images, images.resource_emissions().primary())?;
        let mappings = member(&service, image, "BlockDeviceMappings")?;
        let Target::Shape(list) = mappings.target else {
            return None;
        };
        let mapping = service.shape(list).ok()??.element().ok()??;
        let ebs = member(&service, mapping, "Ebs")?;
        Some(Self {
            snapshot_id: member(&service, item, "SnapshotId")?.id,
            snapshot_created: member(&service, item, "StartTime")?.id,
            snapshot_tags: emission.tags()?,
            volume_snapshot: member(&service, volume, "SnapshotId")?.id,
            image: ImageFields {
                mappings: mappings.id,
                ebs: ebs.id,
                snapshot: member(&service, ebs.target, "SnapshotId")?.id,
            },
        })
    }
}

fn reference(map: MapRef<'_>, id: FieldId) -> Result<Option<&str>, ()> {
    match map.get_field(id).map_err(|_| ())? {
        None | Some(ValueRef::Text("")) => Ok(None),
        Some(ValueRef::Text(text_id)) if text_id.starts_with("snap-") => Ok(Some(text_id)),
        _ => Err(()),
    }
}

fn image_references<'a>(
    map: MapRef<'a>,
    fields: ImageFields,
    out: &mut BTreeSet<&'a str>,
) -> Result<(), ()> {
    let ValueRef::List(mappings) = field(map, fields.mappings).ok_or(())? else {
        return Err(());
    };
    for mapping in mappings.try_iter().map_err(|_| ())? {
        let ValueRef::Map(map_mapping) = mapping.map_err(|_| ())? else {
            return Err(());
        };
        match map_mapping.get_field(fields.ebs).map_err(|_| ())? {
            None => (),
            Some(ValueRef::Map(ebs)) => {
                out.extend(reference(ebs, fields.snapshot)?);
            }
            _ => return Err(()),
        }
    }
    Ok(())
}

impl<'a> Inventory<'a> {
    pub(super) fn build(
        catalog: &'a RuntimeCatalog<'_>,
        records: &'a [(ResourceKey, Record)],
        complete: impl Fn(&ResourceKey, &str) -> bool,
    ) -> Option<Self> {
        let fields = Fields::load(catalog)?;
        let mut candidates = BTreeMap::new();
        for (resource, _) in records
            .iter()
            .filter(|(key, _)| key.kind.as_str() == kinds::EC2_SNAPSHOT)
        {
            candidates.entry(scope(resource)).or_insert_with(|| {
                REQUIRED_SCOPES
                    .into_iter()
                    .all(|operation| complete(resource, operation))
            });
        }
        let mut scoped: BTreeMap<_, References<'_>> = candidates
            .into_iter()
            .filter(|(_, item_complete)| *item_complete)
            .map(|(scope, _)| (scope, References::default()))
            .collect();
        for (resource, record) in records {
            let Some(references) = scoped.get_mut(&scope(resource)) else {
                continue;
            };
            apply_record(resource, record, &fields, references);
        }
        Some(Self { fields, scoped })
    }
}

fn apply_record<'a>(
    resource: &'a ResourceKey,
    record: &'a Record,
    fields: &Fields<'_>,
    references: &mut References<'a>,
) {
    match resource.kind.as_str() {
        kinds::EC2_VOLUME => match reference(record.root(), fields.volume_snapshot) {
            Ok(id) => references.volume.extend(id),
            Err(()) => references.unreadable = true,
        },
        kinds::API_ONLY_EC2_IMAGE => {
            if image_references(record.root(), fields.image, &mut references.ami).is_err() {
                references.unreadable = true;
            }
        }
        kinds::API_ONLY_EC2_SNAPSHOT_LOCK => {
            references.locked.insert(resource.id.as_str());
        }
        _ => (),
    }
}

fn scope(resource: &ResourceKey) -> (&str, &str) {
    (resource.account.as_str(), resource.region.as_str())
}

pub(super) fn unreferenced(
    context: &Context<'_>,
    resource: &ResourceKey,
    record: &Record,
) -> Disposition {
    let Some(inventory) = &context.ebs else {
        return Disposition::NotAssessed("reviewed EC2 snapshot, AMI and volume field mappings");
    };
    let root = record.root();
    let id = resource.id.as_str();
    let fields = &inventory.fields;
    if !matches!(field(root, fields.snapshot_id), Some(ValueRef::Text(snapshot)) if snapshot == id)
    {
        return Disposition::NotAssessed("SnapshotId matching the inventory resource ID");
    }
    let references = inventory.scoped.get(&scope(resource));
    let complete = Observed::Known(references.is_some_and(|refs| !refs.unreadable));
    let ami = references.map_or(Observed::Missing, |refs| {
        Observed::Known(refs.ami.contains(id))
    });
    let volume = references.map_or(Observed::Missing, |refs| {
        Observed::Known(refs.volume.contains(id))
    });
    let outcome = classify_unreferenced_ebs(
        super::snapshots::created_day(root, fields.snapshot_created),
        super::snapshots::day_at(context.observed_at_ms),
        complete,
        ami,
        volume,
        protection(root, fields.snapshot_tags),
    );
    match outcome {
        CoreOutcome::Waste { age_days }
            if references.is_some_and(|refs| !refs.locked.contains(id)) =>
        {
            Disposition::Finding {
                reason: "Old EBS snapshot explicitly marked unprotected, with no references in complete AMI and volume inventory; review with the owner",
                age_days: Some(age_days),
                savings: None,
            }
        }
        CoreOutcome::Waste { .. }
        | CoreOutcome::BelowAgeThreshold { .. }
        | CoreOutcome::ExclusionProtected { .. }
        | CoreOutcome::AmIReferenced
        | CoreOutcome::VolumeReferenced => Disposition::NoFinding,
        CoreOutcome::MissingProtectionState => Disposition::NotAssessed(PROTECTION_REQUIRED),
        CoreOutcome::IncompleteScopeCoverage { .. } if references.is_none() => {
            Disposition::NotAssessed(SCOPES_MISSING)
        }
        CoreOutcome::IncompleteScopeCoverage { .. } => Disposition::NotAssessed(REFERENCES_MISSING),
        CoreOutcome::NotManual
        | CoreOutcome::MissingCreationTime
        | CoreOutcome::MissingWindowEnd
        | CoreOutcome::MissingManualFlag
        | CoreOutcome::MissingScope
        | CoreOutcome::PartialScope
        | CoreOutcome::MissingAmIReference
        | CoreOutcome::MissingVolumeReference
        | CoreOutcome::InvalidObservation { .. } => {
            Disposition::NotAssessed("valid StartTime at or before the snapshot observation")
        }
    }
}

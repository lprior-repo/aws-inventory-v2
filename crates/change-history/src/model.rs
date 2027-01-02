use inventory_core::inventory::ResourceKey;
use inventory_core::record::ContentHash;
use inventory_read::model::{ResourceRow, StoredResource};
use std::collections::BTreeMap;
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ResourceTag {
    pub key: String,
    pub value: String,
}

impl ResourceTag {
    #[must_use]
    pub fn new(key: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            value: value.into(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Observation {
    pub key: ResourceKey,
    pub name: Option<String>,
    pub content_hash: ContentHash,
    pub first_seen_ms: i64,
    pub last_changed_ms: i64,
    pub tags: Vec<ResourceTag>,
}

impl Observation {
    #[must_use]
    pub fn from_row(row: &ResourceRow) -> Self {
        Self {
            key: row.key.clone(),
            name: row.name.clone(),
            content_hash: row.content_hash,
            first_seen_ms: row.first_seen_ms,
            last_changed_ms: row.last_changed_ms,
            tags: row
                .tags
                .iter()
                .map(|tag| ResourceTag {
                    key: tag.key.clone(),
                    value: tag.value.clone(),
                })
                .collect(),
        }
    }

    #[must_use]
    pub fn from_stored(resource: &StoredResource) -> Self {
        Self {
            key: resource.key.clone(),
            name: resource.name.clone(),
            content_hash: resource.content_hash,
            first_seen_ms: resource.first_seen_ms,
            last_changed_ms: resource.last_changed_ms,
            tags: resource
                .tags
                .iter()
                .map(|tag| ResourceTag {
                    key: tag.key.clone(),
                    value: tag.value.clone(),
                })
                .collect(),
        }
    }

    #[must_use]
    pub fn sorted_tags(&self) -> Vec<ResourceTag> {
        let mut tags = self.tags.clone();
        tags.sort();
        tags
    }

    #[must_use]
    pub fn display_key(&self) -> String {
        format!(
            "{}/{}::{}",
            self.key.account.as_str(),
            self.key.region.as_str(),
            self.key.id.as_str()
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SnapshotSet {
    pub revision: u64,
    pub captured_ms: i64,
    pub observations: Vec<Observation>,
}

impl SnapshotSet {
    #[must_use]
    pub fn new(revision: u64, captured_ms: i64, observations: Vec<Observation>) -> Self {
        let mut by_key: BTreeMap<ResourceKey, Observation> = BTreeMap::new();
        for observation in observations {
            by_key.insert(observation.key.clone(), observation);
        }
        Self {
            revision,
            captured_ms,
            observations: by_key.into_values().collect(),
        }
    }

    #[must_use]
    pub fn from_rows(revision: u64, captured_ms: i64, rows: &[ResourceRow]) -> Self {
        Self::new(
            revision,
            captured_ms,
            rows.iter().map(Observation::from_row).collect(),
        )
    }

    #[must_use]
    pub fn from_stored(revision: u64, captured_ms: i64, resources: &[StoredResource]) -> Self {
        Self::new(
            revision,
            captured_ms,
            resources.iter().map(Observation::from_stored).collect(),
        )
    }

    #[must_use]
    pub fn by_key(&self) -> BTreeMap<ResourceKey, &Observation> {
        self.observations
            .iter()
            .map(|observation| (observation.key.clone(), observation))
            .collect()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChangeKind {
    Added,
    Removed,
    Modified,
    Unchanged,
}

impl ChangeKind {
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Added => "ADDED",
            Self::Removed => "REMOVED",
            Self::Modified => "MODIFIED",
            Self::Unchanged => "UNCHANGED",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldChange {
    pub field: &'static str,
    pub previous: String,
    pub current: String,
}

impl FieldChange {
    #[must_use]
    pub fn new(field: &'static str, previous: String, current: String) -> Self {
        Self {
            field,
            previous,
            current,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResourceChange {
    pub kind: ChangeKind,
    pub key: ResourceKey,
    pub previous: Option<Observation>,
    pub current: Option<Observation>,
    pub changed_fields: Vec<FieldChange>,
}

impl ResourceChange {
    #[must_use]
    pub fn added(current: Observation) -> Self {
        Self {
            kind: ChangeKind::Added,
            key: current.key.clone(),
            previous: None,
            current: Some(current),
            changed_fields: Vec::new(),
        }
    }

    #[must_use]
    pub fn removed(previous: Observation) -> Self {
        Self {
            kind: ChangeKind::Removed,
            key: previous.key.clone(),
            previous: Some(previous),
            current: None,
            changed_fields: Vec::new(),
        }
    }

    #[must_use]
    pub fn modified(previous: Observation, current: Observation) -> Self {
        let changed_fields = changed_fields(&previous, &current);
        Self {
            kind: ChangeKind::Modified,
            key: previous.key.clone(),
            previous: Some(previous),
            current: Some(current),
            changed_fields,
        }
    }

    #[must_use]
    pub fn unchanged(current: Observation) -> Self {
        Self {
            kind: ChangeKind::Unchanged,
            key: current.key.clone(),
            previous: Some(current.clone()),
            current: Some(current),
            changed_fields: Vec::new(),
        }
    }

    #[must_use]
    pub fn is_change(&self) -> bool {
        matches!(
            self.kind,
            ChangeKind::Added | ChangeKind::Removed | ChangeKind::Modified
        )
    }
}

#[must_use]
pub fn changed_fields(previous: &Observation, current: &Observation) -> Vec<FieldChange> {
    let mut fields = Vec::new();
    if previous.content_hash != current.content_hash {
        fields.push(FieldChange::new(
            "content_hash",
            hex_hash(previous.content_hash),
            hex_hash(current.content_hash),
        ));
    }
    if previous.name != current.name {
        fields.push(FieldChange::new(
            "name",
            previous.name.clone().unwrap_or_default(),
            current.name.clone().unwrap_or_default(),
        ));
    }
    if previous.sorted_tags() != current.sorted_tags() {
        fields.push(FieldChange::new(
            "tags",
            tag_summary(&previous.sorted_tags()),
            tag_summary(&current.sorted_tags()),
        ));
    }
    fields
}

#[must_use]
pub fn hex_hash(hash: ContentHash) -> String {
    let mut text = String::with_capacity(64);
    for byte in hash.as_bytes() {
        text.push_str(&format!("{byte:02x}"));
    }
    text
}

#[must_use]
pub fn tag_summary(tags: &[ResourceTag]) -> String {
    tags.iter()
        .map(|tag| format!("{}={}", tag.key, tag.value))
        .collect::<Vec<_>>()
        .join(",")
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChangeFilter {
    pub account: Option<String>,
    pub region: Option<String>,
    pub kind: Option<String>,
    pub text: Option<String>,
    pub kinds: BTreeSet<ChangeKind>,
}

impl ChangeFilter {
    #[must_use]
    pub fn matches(&self, change: &ResourceChange) -> bool {
        if let Some(account) = &self.account
            && change.key.account.as_str() != account
        {
            return false;
        }
        if let Some(region) = &self.region
            && change.key.region.as_str() != region
        {
            return false;
        }
        if let Some(kind) = &self.kind
            && change.key.kind.as_str() != kind
        {
            return false;
        }
        if !self.kinds.is_empty() && !self.kinds.contains(&change.kind) {
            return false;
        }
        if let Some(text) = &self.text {
            let haystack = format!(
                "{} {} {}",
                change.key.id.as_str(),
                change
                    .previous
                    .as_ref()
                    .and_then(|item| item.name.clone())
                    .unwrap_or_default(),
                change
                    .current
                    .as_ref()
                    .and_then(|item| item.name.clone())
                    .unwrap_or_default(),
            );
            if !haystack.to_lowercase().contains(&text.to_lowercase()) {
                return false;
            }
        }
        true
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChangeCursor(pub ResourceKey);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChangeReport {
    pub from_revision: u64,
    pub to_revision: u64,
    pub from_captured_ms: i64,
    pub to_captured_ms: i64,
    pub changes: Vec<ResourceChange>,
    pub unchanged: usize,
}

impl ChangeReport {
    #[must_use]
    pub fn new(from: &SnapshotSet, to: &SnapshotSet, changes: Vec<ResourceChange>) -> Self {
        let unchanged = changes
            .iter()
            .filter(|change| change.kind == ChangeKind::Unchanged)
            .count();
        Self {
            from_revision: from.revision,
            to_revision: to.revision,
            from_captured_ms: from.captured_ms,
            to_captured_ms: to.captured_ms,
            changes,
            unchanged,
        }
    }

    #[must_use]
    pub fn added_count(&self) -> usize {
        self.changes
            .iter()
            .filter(|change| change.kind == ChangeKind::Added)
            .count()
    }

    #[must_use]
    pub fn removed_count(&self) -> usize {
        self.changes
            .iter()
            .filter(|change| change.kind == ChangeKind::Removed)
            .count()
    }

    #[must_use]
    pub fn modified_count(&self) -> usize {
        self.changes
            .iter()
            .filter(|change| change.kind == ChangeKind::Modified)
            .count()
    }

    #[must_use]
    pub fn change_count(&self) -> usize {
        self.changes
            .iter()
            .filter(|change| change.is_change())
            .count()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.change_count() == 0
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChangePage {
    pub report: ChangeReport,
    pub next: Option<ChangeCursor>,
}

impl ChangePage {
    #[must_use]
    pub fn new(report: ChangeReport, next: Option<ChangeCursor>) -> Self {
        Self { report, next }
    }
}

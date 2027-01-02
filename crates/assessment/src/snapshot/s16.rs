mod decision;
#[cfg(kani)]
mod proofs;

use inventory_core::{
    inventory::{InventoryError, Observation},
    record::{
        Exclusions, FieldId, Key, KeyRef, ListRef, MAX_DEPTH, MAX_RECORD_BYTES, MapKeyExclusion,
        MapRef, Record, RecordError, Value, ValueRef,
    },
};
use std::{cmp::Ordering, collections::BTreeMap, sync::Arc};

pub const MAX_FACETS: usize = 256;
pub const MAX_SOURCE_KEY_BYTES: usize = 4096;
pub const MAX_AUTHORIZED_PATHS: usize = 4096;
pub const MAX_MERGE_INPUT_BYTES: usize = MAX_RECORD_BYTES;
pub const MAX_MERGE_EXCLUSIONS: usize = 4096;
pub const MAX_MERGE_MAP_KEY_EXCLUSIONS: usize = 64;
pub const MAX_MERGED_VALUES: usize = 65_536;
const MAX_MERGE_PATH_COMPONENTS: usize = MAX_MERGED_VALUES;
const MAX_MERGE_NAME_BYTES: usize = 4096;

type Path = Vec<Key>;

record! {
    #[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
    pub struct FacetProvenance {
        source_key: Arc<[u8]> => borrow &[u8],
        authority: [u8; 32] => borrow &[u8; 32],
    }
}

#[derive(Clone, Debug)]
pub struct FacetGrant<'a> {
    observation: &'a Observation,
    source_key: Box<[u8]>,
    authority: [u8; 32],
    fields: Box<[Path]>,
    complete: bool,
}

impl<'a> FacetGrant<'a> {
    pub fn new(
        observation: &'a Observation,
        source_key: &[u8],
        authority: [u8; 32],
        fields: Vec<Vec<Key>>,
    ) -> Result<Self, MergeError> {
        Self::build(observation, source_key, &authority, fields, false)
    }

    pub fn new_complete(
        observation: &'a Observation,
        source_key: &[u8],
        authority: [u8; 32],
        fields: Vec<Vec<Key>>,
    ) -> Result<Self, MergeError> {
        Self::build(observation, source_key, &authority, fields, true)
    }

    fn build(
        observation: &'a Observation,
        source_key: &[u8],
        authority: &[u8; 32],
        fields: Vec<Vec<Key>>,
        complete: bool,
    ) -> Result<Self, MergeError> {
        if source_key.is_empty() || !decision::within_limit(source_key.len(), MAX_SOURCE_KEY_BYTES)
        {
            return Err(MergeError::SourceKey);
        }
        if !decision::within_limit(fields.len(), MAX_AUTHORIZED_PATHS) {
            return Err(MergeError::AuthorizedPaths);
        }
        let mut inner_fields = fields;
        if inner_fields
            .iter()
            .any(|path| path.is_empty() || !decision::within_limit(path.len(), MAX_DEPTH))
        {
            return Err(MergeError::FieldPath);
        }
        let _ = path_bytes(&inner_fields)?;
        inner_fields.sort_unstable();
        inner_fields.dedup();
        if complete
            && (inner_fields.is_empty()
                || !exclusions_admitted(observation.hash_exclusions(), &inner_fields))
        {
            return Err(MergeError::Unauthorized);
        }
        Ok(Self {
            observation,
            source_key: source_key.into(),
            authority: *authority,
            fields: inner_fields.into_boxed_slice(),
            complete,
        })
    }
}

#[derive(Clone, Copy)]
pub struct RecordFacet<'a> {
    observation: &'a Observation,
    source_key: &'a [u8],
    authority: Option<&'a [u8; 32]>,
    grant: &'a FacetGrant<'a>,
}

impl<'a> RecordFacet<'a> {
    #[must_use]
    pub const fn new(
        observation: &'a Observation,
        source_key: &'a [u8],
        authority: Option<&'a [u8; 32]>,
        grant: &'a FacetGrant,
    ) -> Self {
        Self {
            observation,
            source_key,
            authority,
            grant,
        }
    }
}

record! {
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct FacetFieldOwner {
        path: Box<[Key]> => borrow &[Key],
        provenance: FacetProvenance => borrow &FacetProvenance,
    }
}

record! {
    #[derive(Debug)]
    pub struct MergedRecord {
        observation: Observation => borrow &Observation,
        provenance: Vec<FacetProvenance> => borrow &[FacetProvenance],
        field_owners: Vec<FacetFieldOwner> => borrow &[FacetFieldOwner],
    }
}

#[derive(Debug, thiserror::Error)]
pub enum MergeError {
    #[error("cannot merge an empty facet set")]
    Empty,
    #[error("facet count exceeds the merge bound")]
    FacetLimit,
    #[error("facet records do not identify the same resource")]
    ResourceMismatch,
    #[error("facet authority does not authorize the source and record")]
    Unauthorized,
    #[error("facet source key is empty or exceeds its bound")]
    SourceKey,
    #[error("facet authorization path count exceeds its bound")]
    AuthorizedPaths,
    #[error("facet authorization path is empty or too deep")]
    FieldPath,
    #[error("aggregate exclusions exceed their bound")]
    ExclusionLimit,
    #[error("aggregate record values exceed their bound")]
    ValueLimit,
    #[error("aggregate source path components exceed their bound")]
    PathComponentLimit,
    #[error("same source has conflicting facets at equal precedence")]
    DuplicateSource,
    #[error("merged observation name exceeds its byte bound")]
    NameLimit,
    #[error(transparent)]
    Record(#[from] RecordError),
    #[error(transparent)]
    Inventory(#[from] InventoryError),
}

fn remove_complete_prefixes(
    merged: &mut BTreeMap<Path, Value>,
    owners: &mut BTreeMap<Path, FacetProvenance>,
    field_precedence: &mut BTreeMap<Path, u16>,
    facet: &RecordFacet<'_>,
) -> Result<(), MergeError> {
    for path in facet.grant.fields.iter() {
        remove_owned_prefix(
            merged,
            owners,
            field_precedence,
            path,
            facet.source_key,
            facet.observation.facet_precedence(),
        )?;
        prune_empty_scaffolds(merged, owners, path);
    }
    Ok(())
}

fn merge_source_name<'a>(
    name: Option<(u16, &'a [u8], &'a Arc<str>)>,
    source: &'a SourceFacet<'_>,
) -> Option<(u16, &'a [u8], &'a Arc<str>)> {
    let (Some(source_name), Some(precedence)) = (&source.name, source.name_precedence) else {
        return name;
    };
    let key_ref = source.provenance.source_key.as_ref();
    if name.is_none_or(|(rank, previous, _)| (precedence, key_ref) > (rank, previous)) {
        return Some((precedence, key_ref, source_name));
    }
    name
}

fn merge_name_bytes(total: usize, name: Option<&str>) -> Result<usize, MergeError> {
    let Some(name) = name else {
        return Ok(total);
    };
    if !decision::checked_total_within(total, name.len(), MAX_MERGE_NAME_BYTES) {
        return Err(MergeError::NameLimit);
    }
    total.checked_add(name.len()).ok_or(MergeError::NameLimit)
}

struct AggregateTotals {
    input_bytes: usize,
    path_components: usize,
    name_bytes: usize,
    exclusions: usize,
    values: usize,
    map_key_exclusions: usize,
}

impl AggregateTotals {
    fn new() -> Self {
        Self {
            input_bytes: 0,
            path_components: 0,
            name_bytes: 0,
            exclusions: 0,
            values: 0,
            map_key_exclusions: 0,
        }
    }
}

fn aggregate_facet(
    facet: &RecordFacet<'_>,
    totals: &mut AggregateTotals,
) -> Result<(), MergeError> {
    let aggregate_input_bytes = &mut totals.input_bytes;
    let aggregate_path_components = &mut totals.path_components;
    let aggregate_name_bytes = &mut totals.name_bytes;
    let aggregate_exclusions = &mut totals.exclusions;
    let aggregate_values = &mut totals.values;
    let aggregate_map_key_exclusions = &mut totals.map_key_exclusions;
    *aggregate_input_bytes = add_input_bytes(
        *aggregate_input_bytes,
        path_bytes(&facet.grant.fields)?,
        MergeError::AuthorizedPaths,
    )?;
    *aggregate_path_components = add_path_components(
        *aggregate_path_components,
        path_component_count(&facet.grant.fields)?,
    )?;
    *aggregate_input_bytes = add_input_bytes(
        *aggregate_input_bytes,
        facet.observation.record().as_bytes().len(),
        MergeError::Record(RecordError::SizeLimit),
    )?;
    let (record_values, record_path_components, expanded_path_bytes) =
        record_resource_counts(facet.observation.record())?;
    *aggregate_path_components =
        add_path_components(*aggregate_path_components, record_path_components)?;
    *aggregate_input_bytes = add_input_bytes(
        *aggregate_input_bytes,
        expanded_path_bytes,
        MergeError::Record(RecordError::SizeLimit),
    )?;
    *aggregate_values = aggregate_values
        .checked_add(record_values)
        .filter(|count| decision::within_limit(*count, MAX_MERGED_VALUES))
        .ok_or(MergeError::ValueLimit)?;
    *aggregate_input_bytes = add_input_bytes(
        *aggregate_input_bytes,
        facet.source_key.len(),
        MergeError::SourceKey,
    )?;
    *aggregate_input_bytes = add_input_bytes(
        *aggregate_input_bytes,
        std::mem::size_of::<[u8; 32]>(),
        MergeError::SourceKey,
    )?;
    *aggregate_name_bytes = merge_name_bytes(*aggregate_name_bytes, facet.observation.name())?;
    let exclusions = facet.observation.hash_exclusions();
    *aggregate_exclusions = aggregate_exclusions
        .checked_add(exclusions.paths().len())
        .filter(|count| decision::within_limit(*count, MAX_MERGE_EXCLUSIONS))
        .ok_or(MergeError::ExclusionLimit)?;
    *aggregate_map_key_exclusions = aggregate_map_key_exclusions
        .checked_add(exclusions.map_keys().len())
        .filter(|count| decision::within_limit(*count, MAX_MERGE_MAP_KEY_EXCLUSIONS))
        .ok_or(MergeError::ExclusionLimit)?;
    for path in exclusions.paths() {
        *aggregate_path_components = add_path_components(*aggregate_path_components, path.len())?;
        *aggregate_input_bytes = add_input_bytes(
            *aggregate_input_bytes,
            path.len()
                .checked_mul(std::mem::size_of::<u32>())
                .ok_or(MergeError::ExclusionLimit)?,
            MergeError::ExclusionLimit,
        )?;
    }
    for exclusion in exclusions.map_keys() {
        let components = exclusion
            .path()
            .len()
            .checked_add(1)
            .ok_or(MergeError::ExclusionLimit)?;
        *aggregate_path_components = add_path_components(*aggregate_path_components, components)?;
        let bytes = exclusion
            .path()
            .len()
            .checked_mul(std::mem::size_of::<u32>())
            .and_then(|bytes| bytes.checked_add(exclusion.key().len()))
            .ok_or(MergeError::ExclusionLimit)?;
        *aggregate_input_bytes =
            add_input_bytes(*aggregate_input_bytes, bytes, MergeError::ExclusionLimit)?;
    }
    Ok(())
}

pub fn merge_facets(facets: &[RecordFacet<'_>]) -> Result<MergedRecord, MergeError> {
    if facets.is_empty() {
        return Err(MergeError::Empty);
    }
    if !decision::within_limit(facets.len(), MAX_FACETS) {
        return Err(MergeError::FacetLimit);
    }
    let key = facets.first().ok_or(MergeError::Empty)?.observation.key();
    let mut totals = AggregateTotals::new();
    let mut ordered = crate::try_vec_exact(facets.len(), MergeError::FacetLimit)?;
    ordered.extend_from_slice(facets);

    for facet in &ordered {
        if facet.observation.key() != key {
            return Err(MergeError::ResourceMismatch);
        }
        if facet.source_key.is_empty()
            || !decision::within_limit(facet.source_key.len(), MAX_SOURCE_KEY_BYTES)
        {
            return Err(MergeError::SourceKey);
        }
        if facet.source_key != facet.grant.source_key.as_ref() {
            return Err(MergeError::SourceKey);
        }
        if !std::ptr::eq(facet.observation, facet.grant.observation)
            || facet.grant.observation.key() != key
        {
            return Err(MergeError::Unauthorized);
        }
        aggregate_facet(facet, &mut totals)?;
    }

    if totals.exclusions
        .checked_add(totals.map_key_exclusions)
        .is_none_or(|count| !decision::within_limit(count, MAX_MERGE_EXCLUSIONS))
    {
        return Err(MergeError::ExclusionLimit);
    }

    for facet in &ordered {
        let authority_matches = facet
            .authority
            .is_some_and(|authority| authority == &facet.grant.authority);
        let record_verified = facet
            .observation
            .record()
            .content_hash(facet.observation.hash_exclusions())?
            == facet.observation.content_hash();
        let paths_authorized =
            record_paths_admitted(facet.observation.record(), &facet.grant.fields)?;
        let exclusions_authorized =
            exclusions_admitted(facet.observation.hash_exclusions(), &facet.grant.fields);
        if !decision::admit_facet(
            authority_matches,
            record_verified,
            paths_authorized && exclusions_authorized,
        ) {
            return Err(MergeError::Unauthorized);
        }
    }

    ordered.sort_unstable_by(|left, right| facet_order(left, right));
    for [left, right] in ordered.array_windows::<2>() {
        if left.source_key == right.source_key
            && left.observation.facet_precedence() == right.observation.facet_precedence()
            && (!observations_equivalent(left.observation, right.observation)
                || left.authority != right.authority
                || left.grant.fields != right.grant.fields
                || left.grant.complete != right.grant.complete)
        {
            return Err(MergeError::DuplicateSource);
        }
    }

    let mut merged = BTreeMap::<Path, Value>::new();
    let mut owners = BTreeMap::<Path, FacetProvenance>::new();
    let mut field_precedence = BTreeMap::<Path, u16>::new();
    let mut sources = Vec::<SourceFacet<'_>>::new();
    sources
        .try_reserve_exact(ordered.len())
        .map_err(|_| MergeError::FacetLimit)?;
    for facet in &ordered {
        let provenance = sources
            .iter()
            .find(|source| source.provenance.source_key.as_ref() == facet.source_key)
            .map_or_else(
                || FacetProvenance {
                    source_key: Arc::from(facet.source_key),
                    authority: facet.grant.authority,
                },
                |source| FacetProvenance {
                    source_key: Arc::clone(&source.provenance.source_key),
                    authority: facet.grant.authority,
                },
            );
        for source in &mut sources {
            retain_unoverruled(&mut source.exclusions, facet, |item_facet, path| {
                field_exclusion_overruled(item_facet, path)
            })?;
            retain_unoverruled(
                &mut source.map_key_exclusions,
                facet,
                map_key_exclusion_overruled,
            )?;
        }
        if facet.grant.complete {
            remove_complete_prefixes(&mut merged, &mut owners, &mut field_precedence, facet)?;
        }
        for (path, value) in record_fields(facet.observation.record())? {
            apply_field_event(
                &mut merged,
                &mut owners,
                &mut field_precedence,
                path,
                value,
                facet,
                &provenance,
            )?;
        }
        if let Some(source) = sources
            .iter_mut()
            .find(|source| source.provenance.source_key.as_ref() == facet.source_key)
        {
            update_source_metadata(source, facet, provenance)?;
        } else {
            let mut source = SourceFacet {
                latest: *facet,
                provenance: provenance.clone(),
                name: None,
                name_precedence: None,
                exclusions: BTreeMap::new(),
                map_key_exclusions: BTreeMap::new(),
            };
            update_source_metadata(&mut source, facet, provenance)?;
            sources.push(source);
        }
    }
    sources.sort_unstable_by(|left, right| facet_order(&left.latest, &right.latest));

    let mut excluded_fields = Vec::<Vec<FieldId>>::new();
    excluded_fields
        .try_reserve_exact(totals.exclusions)
        .map_err(|_| MergeError::ExclusionLimit)?;
    let mut excluded_map_keys = Vec::<MapKeyExclusion>::new();
    excluded_map_keys
        .try_reserve_exact(totals.map_key_exclusions)
        .map_err(|_| MergeError::ExclusionLimit)?;
    let mut provenance = Vec::<FacetProvenance>::new();
    provenance
        .try_reserve_exact(sources.len())
        .map_err(|_| MergeError::FacetLimit)?;
    let mut name: Option<(u16, &[u8], &Arc<str>)> = None;
    for source in &sources {
        excluded_fields.extend(source.exclusions.keys().cloned());
        excluded_map_keys.extend(source.map_key_exclusions.keys().cloned());
        name = merge_source_name(name, source);
        provenance.push(source.provenance.clone());
    }
    let name_copy = name.map(|(_, _, name_copy_2)| Arc::clone(name_copy_2));
    excluded_map_keys.sort_unstable();
    excluded_map_keys.dedup();
    let exclusions = Exclusions::new(excluded_fields)?.with_map_keys(excluded_map_keys)?;
    let mut field_owners = crate::try_vec_exact(owners.len(), MergeError::ValueLimit)?;
    field_owners.extend(
        owners
            .into_iter()
            .map(|(path, item_provenance)| FacetFieldOwner {
                path: path.into_boxed_slice(),
                provenance: item_provenance,
            }),
    );
    provenance.sort_unstable();
    provenance.dedup();
    let observation = Observation::new(
        key.clone(),
        record_from_fields(merged)?,
        &exclusions,
        name_copy,
    )?;
    Ok(MergedRecord {
        observation,
        provenance,
        field_owners,
    })
}

#[derive(Clone)]
struct ExclusionRank {
    precedence: u16,
    source_key: Arc<[u8]>,
}

impl ExclusionRank {
    fn is_before(&self, facet: &RecordFacet<'_>) -> bool {
        let precedence = facet.observation.facet_precedence();
        self.precedence < precedence
            || (self.precedence == precedence && self.source_key.as_ref() < facet.source_key)
    }
}

struct SourceFacet<'a> {
    latest: RecordFacet<'a>,
    provenance: FacetProvenance,
    name: Option<Arc<str>>,
    name_precedence: Option<u16>,
    exclusions: BTreeMap<Vec<FieldId>, ExclusionRank>,
    map_key_exclusions: BTreeMap<MapKeyExclusion, ExclusionRank>,
}

fn retain_unoverruled<K: Ord>(
    exclusions: &mut BTreeMap<K, ExclusionRank>,
    facet: &RecordFacet<'_>,
    mut overruled: impl FnMut(&RecordFacet<'_>, &K) -> Result<bool, RecordError>,
) -> Result<(), MergeError> {
    let mut error = None;
    exclusions.retain(|exclusion, rank| {
        if error.is_some() || !rank.is_before(facet) {
            return true;
        }
        match overruled(facet, exclusion) {
            Ok(resolved_overruled) => !resolved_overruled,
            Err(cause) => {
                error = Some(cause);
                true
            }
        }
    });
    error.map_or(Ok(()), |cause| Err(cause.into()))
}

fn field_exclusion_overruled(
    facet: &RecordFacet<'_>,
    path: &[FieldId],
) -> Result<bool, RecordError> {
    if !field_exclusion_admitted(path, &facet.grant.fields)
        || !fully_observes_field_path(facet, path)
    {
        return Ok(false);
    }
    match record_field_value(facet.observation.record(), path)? {
        Some(ValueRef::Map(_)) => Ok(decision::exclusion_overridable(
            facet.grant.complete,
            complete_grant_covers_field(facet, path),
        )),
        Some(_) => Ok(true),
        None => Ok(facet.grant.complete && complete_grant_covers_field(facet, path)),
    }
}

fn map_key_exclusion_overruled(
    facet: &RecordFacet<'_>,
    exclusion: &MapKeyExclusion,
) -> Result<bool, RecordError> {
    if !map_key_exclusion_admitted(exclusion, &facet.grant.fields)
        || !fully_observes_map_key(facet, exclusion)
    {
        return Ok(false);
    }
    match record_map_key_value(
        facet.observation.record(),
        exclusion.path(),
        exclusion.key(),
    )? {
        Some(ValueRef::Map(_)) => Ok(decision::exclusion_overridable(
            facet.grant.complete,
            complete_grant_covers_map_key(facet, exclusion),
        )),
        Some(_) => Ok(true),
        None => Ok(facet.grant.complete && complete_grant_covers_map_key(facet, exclusion)),
    }
}

fn complete_grant_covers_field(facet: &RecordFacet<'_>, path: &[FieldId]) -> bool {
    facet.grant.fields.iter().any(|grant| {
        grant.len() <= path.len()
            && grant
                .iter()
                .zip(path)
                .all(|(key, field)| matches!(key, Key::Field(grant_field) if grant_field == field))
    })
}

fn complete_grant_covers_map_key(facet: &RecordFacet<'_>, exclusion: &MapKeyExclusion) -> bool {
    facet.grant.fields.iter().any(|grant| {
        grant.len() <= exclusion.path().len().saturating_add(1)
            && grant.iter().enumerate().all(|(index, key)| {
                if let Some(field) = exclusion.path().get(index) {
                    matches!(key, Key::Field(grant_field) if grant_field == field)
                } else {
                    matches!(key, Key::Name(name) if name == exclusion.key())
                }
            })
    })
}

fn fully_observes_field_path(facet: &RecordFacet<'_>, path: &[FieldId]) -> bool {
    let exclusions = facet.observation.hash_exclusions();
    exclusions
        .paths()
        .iter()
        .all(|excluded| !path.starts_with(excluded.as_ref()) && !excluded.starts_with(path))
        && exclusions
            .map_keys()
            .iter()
            .all(|excluded| !excluded.path().starts_with(path))
}

fn fully_observes_map_key(facet: &RecordFacet<'_>, exclusion: &MapKeyExclusion) -> bool {
    let path = exclusion.path();
    let exclusions = facet.observation.hash_exclusions();
    exclusions
        .paths()
        .iter()
        .all(|excluded| !path.starts_with(excluded.as_ref()) && !excluded.starts_with(path))
        && exclusions.map_keys().iter().all(|excluded| {
            !excluded.path().starts_with(path)
                || (excluded.path() == path && excluded.key() != exclusion.key())
        })
}

fn record_field_value<'a>(
    record: &'a Record,
    path: &[FieldId],
) -> Result<Option<ValueRef<'a>>, RecordError> {
    let mut value = ValueRef::Map(record.root());
    for field in path {
        let ValueRef::Map(map) = value else {
            return Ok(None);
        };
        let Some(next) = map.get_field(*field)? else {
            return Ok(None);
        };
        value = next;
    }
    Ok(Some(value))
}

fn record_map_key_value<'a>(
    record: &'a Record,
    path: &[FieldId],
    key: &str,
) -> Result<Option<ValueRef<'a>>, RecordError> {
    let Some(ValueRef::Map(map)) = record_field_value(record, path)? else {
        return Ok(None);
    };
    map.get_name(key)
}

fn update_source_metadata<'a>(
    source: &mut SourceFacet<'a>,
    facet: &RecordFacet<'a>,
    provenance: FacetProvenance,
) -> Result<(), MergeError> {
    let rank = ExclusionRank {
        precedence: facet.observation.facet_precedence(),
        source_key: Arc::clone(&provenance.source_key),
    };
    for path in facet.observation.hash_exclusions().paths() {
        source.exclusions.insert(path.to_vec(), rank.clone());
    }
    for exclusion in facet.observation.hash_exclusions().map_keys() {
        source
            .map_key_exclusions
            .insert(exclusion.clone(), rank.clone());
    }
    source.provenance = provenance;
    if let Some(name) = facet.observation.name() {
        source.name = Some(Arc::from(name));
        source.name_precedence = Some(facet.observation.facet_precedence());
    } else if facet.grant.complete {
        source.name = None;
        source.name_precedence = None;
    }
    source.latest = *facet;
    Ok(())
}

fn apply_field_event(
    merged: &mut BTreeMap<Path, Value>,
    owners: &mut BTreeMap<Path, FacetProvenance>,
    field_precedence: &mut BTreeMap<Path, u16>,
    path: Path,
    value: Value,
    facet: &RecordFacet<'_>,
    provenance: &FacetProvenance,
) -> Result<(), MergeError> {
    let grant = &facet.grant.fields;
    let authorized = path_is_authorized(&path, grant);
    let incoming_precedence = facet.observation.facet_precedence();
    if merged.contains_key(&path)
        && field_precedence
            .get(&path)
            .is_some_and(|precedence| *precedence > incoming_precedence)
    {
        return Ok(());
    }
    let scaffold = matches!(value, Value::Map(_))
        && grant
            .iter()
            .any(|authorized_path| authorized_path.starts_with(&path));
    let ancestors_admitted = prefixes(&path).skip(1).all(|ancestor| {
        !merged
            .get(ancestor)
            .is_some_and(|existing| !matches!(existing, Value::Map(_)))
            || path_is_authorized(ancestor, grant)
    });
    let existing_map = merged
        .get(&path)
        .is_some_and(|existing| matches!(existing, Value::Map(_)));
    let incoming_map = matches!(value, Value::Map(_));
    let action = decision::field_update(
        authorized,
        scaffold,
        ancestors_admitted,
        merged.contains_key(&path),
        existing_map,
        incoming_map,
    );
    match action {
        decision::FieldUpdate::Reject => return Err(MergeError::Unauthorized),
        decision::FieldUpdate::PreserveMap => {
            if authorized {
                owners.insert(path.clone(), provenance.clone());
                field_precedence.insert(path, incoming_precedence);
            }
            return Ok(());
        }
        decision::FieldUpdate::ReplaceSubtree => {
            remove_prefix(merged, &path)?;
            remove_prefix(owners, &path)?;
            remove_prefix(field_precedence, &path)?;
        }
        decision::FieldUpdate::Replace => {}
    }
    merged.insert(path.clone(), value);
    if authorized {
        owners.insert(path.clone(), provenance.clone());
        field_precedence.insert(path, incoming_precedence);
    }
    Ok(())
}

fn remove_owned_prefix(
    fields: &mut BTreeMap<Path, Value>,
    owners: &mut BTreeMap<Path, FacetProvenance>,
    field_precedence: &mut BTreeMap<Path, u16>,
    prefix: &[Key],
    source_key: &[u8],
    precedence: u16,
) -> Result<(), MergeError> {
    let subtree_len = owners
        .range::<[Key], _>((
            std::ops::Bound::Included(prefix),
            std::ops::Bound::Unbounded,
        ))
        .take_while(|(path, _)| path.starts_with(prefix))
        .count();
    let mut removals = crate::try_vec_exact(subtree_len, MergeError::ValueLimit)?;
    for (path, _) in owners
        .range::<[Key], _>((
            std::ops::Bound::Included(prefix),
            std::ops::Bound::Unbounded,
        ))
        .take_while(|(path, _)| path.starts_with(prefix))
        .filter(|(_, owner)| owner.source_key.as_ref() == source_key)
        .filter(|(path, _)| {
            field_precedence
                .get(*path)
                .is_none_or(|existing| *existing <= precedence)
        })
    {
        removals.push(clone_path(path)?);
    }
    for path in removals {
        drop(fields.remove(&path));
        drop(owners.remove(&path));
        field_precedence.remove(&path);
        prune_empty_scaffolds(fields, owners, &path);
    }
    Ok(())
}

fn prune_empty_scaffolds(
    fields: &mut BTreeMap<Path, Value>,
    owners: &BTreeMap<Path, FacetProvenance>,
    path: &[Key],
) {
    for prefix in prefixes(path).skip(1) {
        let is_unowned_map = fields
            .get(prefix)
            .is_some_and(|value| matches!(value, Value::Map(_)))
            && !owners.contains_key(prefix);
        if !is_unowned_map {
            continue;
        }
        let has_descendant = fields
            .range::<[Key], _>((
                std::ops::Bound::Excluded(prefix),
                std::ops::Bound::Unbounded,
            ))
            .take_while(|(candidate, _)| candidate.starts_with(prefix))
            .next()
            .is_some();
        if !has_descendant {
            drop(fields.remove(prefix));
        } else {
            break;
        }
    }
}

fn remove_prefix<V>(fields: &mut BTreeMap<Path, V>, prefix: &[Key]) -> Result<(), MergeError> {
    let subtree_len = fields
        .range::<[Key], _>((
            std::ops::Bound::Included(prefix),
            std::ops::Bound::Unbounded,
        ))
        .take_while(|(path, _)| path.starts_with(prefix))
        .count();
    let mut removals = crate::try_vec_exact(subtree_len, MergeError::ValueLimit)?;
    for (path, _) in fields
        .range::<[Key], _>((
            std::ops::Bound::Included(prefix),
            std::ops::Bound::Unbounded,
        ))
        .take_while(|(path, _)| path.starts_with(prefix))
    {
        removals.push(clone_path(path)?);
    }
    for path in removals {
        drop(fields.remove(&path));
    }
    Ok(())
}

fn exclusions_equivalent(left: &Exclusions, right: &Exclusions) -> bool {
    left.paths().len() == right.paths().len()
        && left
            .paths()
            .iter()
            .zip(right.paths())
            .all(|(item_left, item_right)| item_left == item_right)
        && left.map_keys() == right.map_keys()
}

fn observations_equivalent(left: &Observation, right: &Observation) -> bool {
    left.key() == right.key()
        && left.record().as_bytes() == right.record().as_bytes()
        && left.content_hash() == right.content_hash()
        && left.name() == right.name()
        && exclusions_equivalent(left.hash_exclusions(), right.hash_exclusions())
}

fn clone_path(path: &[Key]) -> Result<Path, MergeError> {
    let mut cloned = crate::try_vec_exact(path.len(), MergeError::ValueLimit)?;
    cloned.extend(path.iter().cloned());
    Ok(cloned)
}

fn push_map_children<'a>(
    pending: &mut Vec<(Path, ValueRef<'a>)>,
    map: MapRef<'a>,
    path: &Path,
) -> Result<(), MergeError> {
    pending
        .try_reserve(map.count()?)
        .map_err(|_| MergeError::ValueLimit)?;
    for entry in map.try_iter()? {
        let (key, resolved_value) = entry?;
        let mut child = Vec::new();
        let child_capacity = path.len().checked_add(1).ok_or(MergeError::ValueLimit)?;
        child
            .try_reserve_exact(child_capacity)
            .map_err(|_| MergeError::ValueLimit)?;
        child.extend(path.iter().cloned());
        child.push(key.to_key());
        pending.push((child, resolved_value));
    }
    Ok(())
}

fn record_fields(record: &Record) -> Result<BTreeMap<Path, Value>, MergeError> {
    let mut fields = BTreeMap::new();
    let mut pending = Vec::<(Path, ValueRef<'_>)>::new();
    pending
        .try_reserve(record.root().count()?)
        .map_err(|_| MergeError::ValueLimit)?;
    for entry in record.root().try_iter()? {
        let (key, value) = entry?;
        let mut path = crate::try_vec_exact(1, MergeError::ValueLimit)?;
        path.push(key.to_key());
        pending.push((path, value));
    }
    while let Some((path, value)) = pending.pop() {
        match value {
            ValueRef::Map(map) => {
                let map_path = clone_path(&path)?;
                fields.insert(map_path, Value::Map(BTreeMap::new()));
                push_map_children(&mut pending, map, &path)?;
            }
            matched_value @ (ValueRef::Null
            | ValueRef::Bool(_)
            | ValueRef::Int(_)
            | ValueRef::Float(_)
            | ValueRef::Text(_)
            | ValueRef::Bytes(_)
            | ValueRef::Time(_)
            | ValueRef::List(_)) => {
                fields.insert(path, matched_value.to_value()?);
            }
        }
    }
    Ok(fields)
}

fn record_from_fields(fields: BTreeMap<Path, Value>) -> Result<Record, MergeError> {
    let mut entries = crate::try_vec_exact(fields.len(), MergeError::ValueLimit)?;
    entries.extend(fields);
    entries.sort_unstable_by(|(left, _), (right, _)| {
        right.len().cmp(&left.len()).then(left.cmp(right))
    });
    let mut nodes = BTreeMap::<Path, Value>::new();
    for (mut path, value) in entries {
        let inner_value = match nodes.remove(&path) {
            Some(children) => children,
            None => value,
        };
        let key = path.pop().ok_or(MergeError::Unauthorized)?;
        match nodes
            .entry(path)
            .or_insert_with(|| Value::Map(BTreeMap::new()))
        {
            Value::Map(parent) => {
                parent.insert(key, inner_value);
            }
            Value::Null
            | Value::Bool(_)
            | Value::Int(_)
            | Value::Float(_)
            | Value::Text(_)
            | Value::Bytes(_)
            | Value::Time(_)
            | Value::List(_) => return Err(MergeError::Unauthorized),
        }
    }
    match nodes.remove(&Vec::new()) {
        Some(root) => Ok(Record::encode(&root)?),
        None => Ok(Record::encode(&Value::Map(BTreeMap::new()))?),
    }
}

fn add_input_bytes(
    current: usize,
    additional: usize,
    error: MergeError,
) -> Result<usize, MergeError> {
    if !decision::checked_total_within(current, additional, MAX_MERGE_INPUT_BYTES) {
        return Err(error);
    }
    current.checked_add(additional).ok_or(error)
}

fn path_bytes(fields: &[Path]) -> Result<usize, MergeError> {
    fields.iter().try_fold(0usize, |total, path| {
        let bytes = path.iter().try_fold(0usize, |total_iter, key| {
            let bytes = match key {
                Key::Field(_) => std::mem::size_of::<u32>(),
                Key::Name(name) => name.len(),
            };
            total_iter
                .checked_add(bytes)
                .filter(|sum| decision::within_limit(*sum, MAX_MERGE_INPUT_BYTES))
                .ok_or(MergeError::AuthorizedPaths)
        })?;
        total
            .checked_add(bytes)
            .filter(|sum| decision::within_limit(*sum, MAX_MERGE_INPUT_BYTES))
            .ok_or(MergeError::AuthorizedPaths)
    })
}

fn path_component_count(fields: &[Path]) -> Result<usize, MergeError> {
    fields.iter().try_fold(0usize, |total, path| {
        total
            .checked_add(path.len())
            .filter(|count| decision::within_limit(*count, MAX_MERGE_PATH_COMPONENTS))
            .ok_or(MergeError::PathComponentLimit)
    })
}

fn add_path_components(current: usize, additional: usize) -> Result<usize, MergeError> {
    current
        .checked_add(additional)
        .filter(|count| decision::within_limit(*count, MAX_MERGE_PATH_COMPONENTS))
        .ok_or(MergeError::PathComponentLimit)
}

fn charge_child_path(
    key: KeyRef<'_>,
    active: bool,
    parent_bytes: usize,
    expanded: &mut usize,
) -> Result<usize, MergeError> {
    if !active {
        return Ok(0);
    }
    let key_bytes = match key {
        KeyRef::Field(_) => std::mem::size_of::<FieldId>(),
        KeyRef::Name(name) => name.len(),
    };
    let child_bytes = parent_bytes
        .checked_add(key_bytes)
        .filter(|count| decision::within_limit(*count, MAX_MERGE_INPUT_BYTES))
        .ok_or(MergeError::Record(RecordError::SizeLimit))?;
    *expanded = expanded
        .checked_add(child_bytes)
        .filter(|count| decision::within_limit(*count, MAX_MERGE_INPUT_BYTES))
        .ok_or(MergeError::Record(RecordError::SizeLimit))?;
    Ok(child_bytes)
}

fn reserve_children<T>(pending: &mut Vec<T>, child_count: usize) -> Result<(), MergeError> {
    if pending
        .len()
        .checked_add(child_count)
        .filter(|count| decision::within_limit(*count, MAX_MERGED_VALUES))
        .is_none()
    {
        return Err(MergeError::ValueLimit);
    }
    pending
        .try_reserve(child_count)
        .map_err(|_| MergeError::ValueLimit)
}

type PendingCount<'a> = (ValueRef<'a>, usize, usize, bool);

struct MapPath {
    depth: usize,
    active: bool,
    bytes: usize,
    components: usize,
}

fn charge_map_children<'a>(
    pending: &mut Vec<PendingCount<'a>>,
    map: MapRef<'a>,
    path: MapPath,
    expanded_path_bytes: &mut usize,
) -> Result<usize, MergeError> {
    let child_count = map.count()?;
    reserve_children(pending, child_count)?;
    let child_depth = path
        .depth
        .checked_add(1)
        .ok_or(MergeError::PathComponentLimit)?;
    if child_depth > MAX_DEPTH {
        return Err(MergeError::PathComponentLimit);
    }
    let component_charge = child_depth
        .checked_mul(child_count)
        .ok_or(MergeError::PathComponentLimit)?;
    let path_components = path
        .components
        .checked_add(component_charge)
        .filter(|count| decision::within_limit(*count, MAX_MERGE_PATH_COMPONENTS))
        .ok_or(MergeError::PathComponentLimit)?;
    for entry in map.try_iter()? {
        let (key, child) = entry?;
        let child_path_bytes =
            charge_child_path(key, path.active, path.bytes, expanded_path_bytes)?;
        pending.push((child, child_depth, child_path_bytes, path.active));
    }
    Ok(path_components)
}

fn reserve_list_children<'a>(
    pending: &mut Vec<PendingCount<'a>>,
    list: ListRef<'a>,
    depth: usize,
) -> Result<(), MergeError> {
    let child_count = list.count()?;
    reserve_children(pending, child_count)?;
    for child in list.try_iter()? {
        pending.push((child?, depth, 0, false));
    }
    Ok(())
}

fn record_resource_counts(record: &Record) -> Result<(usize, usize, usize), MergeError> {
    let mut pending = crate::try_vec(1, MergeError::ValueLimit)?;
    pending.push((ValueRef::Map(record.root()), 0usize, 0usize, true));
    let mut values = 0usize;
    let mut path_components = 0usize;
    let mut expanded_path_bytes = 0usize;
    while let Some((value, depth, path_bytes, path_active)) = pending.pop() {
        values = values
            .checked_add(1)
            .filter(|count| decision::within_limit(*count, MAX_MERGED_VALUES))
            .ok_or(MergeError::ValueLimit)?;
        match value {
            ValueRef::Map(map) => {
                path_components = charge_map_children(
                    &mut pending,
                    map,
                    MapPath {
                        depth,
                        active: path_active,
                        bytes: path_bytes,
                        components: path_components,
                    },
                    &mut expanded_path_bytes,
                )?;
            }
            ValueRef::List(list) => {
                reserve_list_children(&mut pending, list, depth)?;
            }
            ValueRef::Null
            | ValueRef::Bool(_)
            | ValueRef::Int(_)
            | ValueRef::Float(_)
            | ValueRef::Text(_)
            | ValueRef::Bytes(_)
            | ValueRef::Time(_) => {}
        }
    }
    Ok((values, path_components, expanded_path_bytes))
}

fn prefixes<T>(path: &[T]) -> impl Iterator<Item = &[T]> {
    let initial = (!path.is_empty()).then_some(path);
    path.iter().scan(initial, |current, _| {
        let slice = current.take()?;
        let rest = slice.split_last().map(|(_, rest)| rest);
        *current = rest.filter(|rest| !rest.is_empty());
        Some(slice)
    })
}

fn exclusions_admitted(exclusions: &Exclusions, fields: &[Path]) -> bool {
    exclusions
        .paths()
        .iter()
        .all(|path| field_exclusion_admitted(path, fields))
        && exclusions
            .map_keys()
            .iter()
            .all(|exclusion| map_key_exclusion_admitted(exclusion, fields))
}

fn field_exclusion_admitted(path: &[FieldId], fields: &[Path]) -> bool {
    prefixes(path).any(|prefix| {
        fields
            .binary_search_by(|grant| compare_grant_to_field_exclusion(grant, prefix))
            .is_ok()
    })
}

fn map_key_exclusion_admitted(exclusion: &MapKeyExclusion, fields: &[Path]) -> bool {
    (1..=exclusion.path().len().saturating_add(1)).any(|length| {
        fields
            .binary_search_by(|grant| compare_grant_to_map_exclusion(grant, exclusion, length))
            .is_ok()
    })
}

fn compare_grant_to_field_exclusion(grant: &[Key], observed: &[FieldId]) -> Ordering {
    let length = grant.len().min(observed.len());
    for index in 0..length {
        let ordering = match (grant.get(index), observed.get(index)) {
            (Some(Key::Field(field)), Some(present_observed)) => field.cmp(present_observed),
            (Some(Key::Name(_)), Some(_)) => Ordering::Greater,
            (Some(Key::Field(_)), None) | (None, Some(_)) | (None, None) => Ordering::Equal,
            (Some(Key::Name(_)), None) => Ordering::Greater,
        };
        if ordering != Ordering::Equal {
            return ordering;
        }
    }
    grant.len().cmp(&observed.len())
}

fn compare_grant_to_map_exclusion(
    grant: &[Key],
    exclusion: &MapKeyExclusion,
    prefix_len: usize,
) -> Ordering {
    let compared = grant.len().min(prefix_len);
    for index in 0..compared {
        let authorized = match grant.get(index) {
            Some(authorized) => authorized,
            None => return Ordering::Less,
        };
        let ordering = match (index < exclusion.path().len(), authorized) {
            (true, Key::Field(field)) => exclusion
                .path()
                .get(index)
                .map_or(Ordering::Greater, |observed| field.cmp(observed)),
            (false, Key::Name(name)) => name.as_str().cmp(exclusion.key()),
            (true, Key::Name(_)) => Ordering::Greater,
            (false, Key::Field(_)) => Ordering::Less,
        };
        if ordering != Ordering::Equal {
            return ordering;
        }
    }
    grant.len().cmp(&prefix_len)
}

fn facet_order(left: &RecordFacet<'_>, right: &RecordFacet<'_>) -> Ordering {
    let a = left.observation.facet_precedence();
    let b = right.observation.facet_precedence();
    let source_order = if a == b {
        left.source_key.cmp(right.source_key)
    } else {
        Ordering::Equal
    };
    let sign = match source_order {
        Ordering::Less => -1,
        Ordering::Equal => 0,
        Ordering::Greater => 1,
    };
    if decision::left_first(a, b, sign) {
        Ordering::Less
    } else if a == b && source_order == Ordering::Equal {
        Ordering::Equal
    } else {
        Ordering::Greater
    }
}

struct AdmissionFrame<I> {
    entries: I,
    parent_depth: usize,
}

enum AdmissionStep<'a> {
    Next,
    Descend(MapRef<'a>),
    Reject,
}

fn record_paths_admitted(record: &Record, fields: &[Path]) -> Result<bool, RecordError> {
    let mut path = crate::try_vec_exact(MAX_DEPTH + 1, RecordError::SizeLimit)?;
    value_admitted(record.root(), &mut path, fields)
}

fn value_admitted<'a>(
    root: MapRef<'a>,
    path: &mut Vec<KeyRef<'a>>,
    fields: &[Path],
) -> Result<bool, RecordError> {
    let mut frame = AdmissionFrame {
        entries: root.try_iter()?,
        parent_depth: 0,
    };
    let mut stack = crate::try_vec_exact(MAX_DEPTH + 1, RecordError::Allocation)?;
    let mut pending = frame.entries.next();
    while let Some(entry) = pending {
        match admit_entry(entry, path, fields)? {
            AdmissionStep::Next => {}
            AdmissionStep::Reject => return Ok(false),
            AdmissionStep::Descend(map) => {
                stack.push(frame);
                frame = AdmissionFrame {
                    entries: map.try_iter()?,
                    parent_depth: path.len().saturating_sub(1),
                };
            }
        }
        pending = frame.entries.next();
        while pending.is_none() {
            path.truncate(frame.parent_depth);
            let Some(parent) = stack.pop() else {
                return Ok(true);
            };
            frame = parent;
            pending = frame.entries.next();
        }
    }
    Ok(true)
}

fn admit_entry<'a>(
    entry: Result<(KeyRef<'a>, ValueRef<'a>), RecordError>,
    path: &mut Vec<KeyRef<'a>>,
    fields: &[Path],
) -> Result<AdmissionStep<'a>, RecordError> {
    let (key, value) = entry?;
    path.push(key);
    match value {
        ValueRef::Map(map) => {
            if map.count()? == 0 {
                return Ok(admit_leaf(path, fields));
            }
            Ok(AdmissionStep::Descend(map))
        }
        ValueRef::Null
        | ValueRef::Bool(_)
        | ValueRef::Int(_)
        | ValueRef::Float(_)
        | ValueRef::Text(_)
        | ValueRef::Bytes(_)
        | ValueRef::Time(_)
        | ValueRef::List(_) => Ok(admit_leaf(path, fields)),
    }
}

fn admit_leaf<'a>(path: &mut Vec<KeyRef<'a>>, fields: &[Path]) -> AdmissionStep<'a> {
    let admitted = path_is_admitted(path, fields);
    let _ = path.pop();
    if admitted {
        AdmissionStep::Next
    } else {
        AdmissionStep::Reject
    }
}

fn path_is_admitted(path: &[KeyRef<'_>], fields: &[Path]) -> bool {
    prefixes(path).any(|prefix| {
        fields
            .binary_search_by(|field| compare_field_to_observed(field, prefix))
            .is_ok()
    })
}

fn compare_field_to_observed(field: &[Key], path: &[KeyRef<'_>]) -> Ordering {
    for (authorized, observed) in field.iter().zip(path) {
        let ordering = match (authorized, observed) {
            (Key::Field(left), KeyRef::Field(right)) => left.cmp(right),
            (Key::Name(left), KeyRef::Name(right)) => left.as_str().cmp(right),
            (Key::Field(_), KeyRef::Name(_)) => Ordering::Less,
            (Key::Name(_), KeyRef::Field(_)) => Ordering::Greater,
        };
        if ordering != Ordering::Equal {
            return ordering;
        }
    }
    field.len().cmp(&path.len())
}

fn path_is_authorized(path: &[Key], fields: &[Path]) -> bool {
    prefixes(path).any(|prefix| {
        fields
            .binary_search_by(|field| field.as_slice().cmp(prefix))
            .is_ok()
    })
}

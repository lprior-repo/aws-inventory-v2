use super::{CallablePlan, KindNamePath, RelationshipPlan, RuntimeCatalogError};
use crate::inventory::Kind;

const EMPTY: u32 = u32::MAX;
const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Clone, Debug)]
pub(super) struct Index {
    plan_buckets: Box<[u32]>,
    name_buckets: Box<[u32]>,
    relations: Box<[usize]>,
    relation_buckets: Box<[(u32, u32)]>,
}

impl Index {
    pub(super) fn new(
        plans: &[CallablePlan<'_>],
        name_paths: &[KindNamePath],
        relations: &[RelationshipPlan],
    ) -> Result<Self, RuntimeCatalogError> {
        let sorted_relations = sorted(relations, source_kind)?;
        let relation_buckets = build_relation_buckets(&sorted_relations, relations)?;
        Ok(Self {
            plan_buckets: build_plan_buckets(plans)?,
            name_buckets: build_name_buckets(name_paths)?,
            relations: sorted_relations,
            relation_buckets,
        })
    }

    pub(super) fn with_plans(
        mut self,
        plans: &[CallablePlan<'_>],
    ) -> Result<Self, RuntimeCatalogError> {
        self.plan_buckets = build_plan_buckets(plans)?;
        Ok(self)
    }

    pub(super) fn lookup<'p, 'a>(
        &self,
        plans: &'p [CallablePlan<'a>],
        service: &str,
        operation: &str,
    ) -> Option<&'p CallablePlan<'a>> {
        plans.get(self.lookup_index(plans, service, operation)?)
    }

    pub(super) fn lookup_index(
        &self,
        plans: &[CallablePlan<'_>],
        service: &str,
        operation: &str,
    ) -> Option<usize> {
        let len = self.plan_buckets.len();
        if len == 0 {
            return None;
        }
        let mask = len.saturating_sub(1);
        let mut slot = hash_pair(service, operation) & mask;
        for _ in 0..len {
            let raw = *self.plan_buckets.get(slot)?;
            if raw == EMPTY {
                return None;
            }
            let Ok(position) = usize::try_from(raw) else {
                return None;
            };
            let plan = plans.get(position)?;
            if plan.service_name() == service && plan.operation_name() == operation {
                return Some(position);
            }
            slot = slot.wrapping_add(1) & mask;
        }
        None
    }

    pub(super) fn name_path<'p>(
        &self,
        name_paths: &'p [KindNamePath],
        kind: &Kind,
    ) -> Option<&'p KindNamePath> {
        let len = self.name_buckets.len();
        if len == 0 {
            return None;
        }
        let mask = len.saturating_sub(1);
        let mut slot = hash_str(kind.as_str()) & mask;
        for _ in 0..len {
            let raw = *self.name_buckets.get(slot)?;
            if raw == EMPTY {
                return None;
            }
            let Ok(position) = usize::try_from(raw) else {
                return None;
            };
            let entry = name_paths.get(position)?;
            if &entry.kind == kind {
                return Some(entry);
            }
            slot = slot.wrapping_add(1) & mask;
        }
        None
    }

    pub(super) fn relationships_from<'p>(
        &'p self,
        relations: &'p [RelationshipPlan],
        kind: &Kind,
    ) -> impl Iterator<Item = &'p RelationshipPlan> + 'p {
        let range = self.relation_range(relations, kind);
        self.relations
            .get(range)
            .into_iter()
            .flatten()
            .filter_map(move |position| relations.get(*position))
    }

    fn relation_range(
        &self,
        relations: &[RelationshipPlan],
        kind: &Kind,
    ) -> std::ops::Range<usize> {
        let len = self.relation_buckets.len();
        if len == 0 {
            return 0..0;
        }
        let mask = len.saturating_sub(1);
        let mut slot = hash_str(kind.as_str()) & mask;
        for _ in 0..len {
            let Some(&(start_raw, end_raw)) = self.relation_buckets.get(slot) else {
                return 0..0;
            };
            if start_raw == EMPTY {
                return 0..0;
            }
            let (Ok(start), Ok(end)) = (usize::try_from(start_raw), usize::try_from(end_raw))
            else {
                return 0..0;
            };
            if self
                .relations
                .get(start)
                .and_then(|position| relations.get(*position))
                .is_some_and(|relation| &relation.source_kind == kind)
            {
                return start..end;
            }
            slot = slot.wrapping_add(1) & mask;
        }
        0..0
    }
}

fn table_capacity(items: usize) -> Result<usize, RuntimeCatalogError> {
    if items == 0 {
        return Ok(0);
    }
    let doubled = items.checked_mul(2).ok_or(RuntimeCatalogError::Bounds)?;
    doubled
        .checked_next_power_of_two()
        .map(|cap| cap.max(8))
        .ok_or(RuntimeCatalogError::Bounds)
}

fn bucket_position(position: usize) -> Result<u32, RuntimeCatalogError> {
    let encoded = u32::try_from(position).map_err(|_| RuntimeCatalogError::Bounds)?;
    if encoded == EMPTY {
        return Err(RuntimeCatalogError::Bounds);
    }
    Ok(encoded)
}

fn build_plan_buckets(plans: &[CallablePlan<'_>]) -> Result<Box<[u32]>, RuntimeCatalogError> {
    let cap = table_capacity(plans.len())?;
    if cap == 0 {
        return Ok(Box::default());
    }
    let mut buckets = Vec::new();
    buckets
        .try_reserve_exact(cap)
        .map_err(|_| RuntimeCatalogError::Bounds)?;
    buckets.resize(cap, EMPTY);
    for (position, plan) in plans.iter().enumerate() {
        insert_plan_bucket(&mut buckets, plans, position, plan)?;
    }
    Ok(buckets.into_boxed_slice())
}

fn insert_plan_bucket(
    buckets: &mut [u32],
    plans: &[CallablePlan<'_>],
    position: usize,
    plan: &CallablePlan<'_>,
) -> Result<(), RuntimeCatalogError> {
    let encoded = bucket_position(position)?;
    let mask = buckets.len().saturating_sub(1);
    let mut slot = hash_pair(plan.service_name(), plan.operation_name()) & mask;
    for _ in 0..buckets.len() {
        let cell = buckets.get_mut(slot).ok_or(RuntimeCatalogError::Bounds)?;
        if *cell == EMPTY {
            *cell = encoded;
            return Ok(());
        }
        let existing = usize::try_from(*cell).map_err(|_| RuntimeCatalogError::Bounds)?;
        if plans.get(existing).is_some_and(|other| {
            other.service_name() == plan.service_name()
                && other.operation_name() == plan.operation_name()
        }) {
            return Ok(());
        }
        slot = slot.wrapping_add(1) & mask;
    }
    Ok(())
}

fn build_name_buckets(name_paths: &[KindNamePath]) -> Result<Box<[u32]>, RuntimeCatalogError> {
    let cap = table_capacity(name_paths.len())?;
    if cap == 0 {
        return Ok(Box::default());
    }
    let mut buckets = Vec::new();
    buckets
        .try_reserve_exact(cap)
        .map_err(|_| RuntimeCatalogError::Bounds)?;
    buckets.resize(cap, EMPTY);
    for (position, entry) in name_paths.iter().enumerate() {
        insert_name_bucket(&mut buckets, name_paths, position, entry)?;
    }
    Ok(buckets.into_boxed_slice())
}

fn insert_name_bucket(
    buckets: &mut [u32],
    name_paths: &[KindNamePath],
    position: usize,
    entry: &KindNamePath,
) -> Result<(), RuntimeCatalogError> {
    let encoded = bucket_position(position)?;
    let mask = buckets.len().saturating_sub(1);
    let mut slot = hash_str(entry.kind.as_str()) & mask;
    for _ in 0..buckets.len() {
        let cell = buckets.get_mut(slot).ok_or(RuntimeCatalogError::Bounds)?;
        if *cell == EMPTY {
            *cell = encoded;
            return Ok(());
        }
        let existing = usize::try_from(*cell).map_err(|_| RuntimeCatalogError::Bounds)?;
        if name_paths
            .get(existing)
            .is_some_and(|other| other.kind == entry.kind)
        {
            return Ok(());
        }
        slot = slot.wrapping_add(1) & mask;
    }
    Ok(())
}

fn build_relation_buckets(
    sorted_relations: &[usize],
    relations: &[RelationshipPlan],
) -> Result<Box<[(u32, u32)]>, RuntimeCatalogError> {
    if sorted_relations.is_empty() {
        return Ok(Box::default());
    }
    let mut ranges: Vec<(&Kind, u32, u32)> = Vec::new();
    for (offset, &pos) in sorted_relations.iter().enumerate() {
        let kind = &relations
            .get(pos)
            .ok_or(RuntimeCatalogError::Bounds)?
            .source_kind;
        let start = bucket_position(offset)?;
        let end = start.checked_add(1).ok_or(RuntimeCatalogError::Bounds)?;
        if let Some((_, _, previous_end)) = ranges.last_mut().filter(|range| range.0 == kind) {
            *previous_end = end;
        } else {
            ranges.push((kind, start, end));
        }
    }
    let cap = table_capacity(ranges.len())?;
    let mut buckets = Vec::new();
    buckets
        .try_reserve_exact(cap)
        .map_err(|_| RuntimeCatalogError::Bounds)?;
    buckets.resize(cap, (EMPTY, 0));
    for (kind, s, e) in ranges {
        insert_relation_bucket(&mut buckets, kind, s, e)?;
    }
    Ok(buckets.into_boxed_slice())
}

fn insert_relation_bucket(
    buckets: &mut [(u32, u32)],
    kind: &Kind,
    start: u32,
    end: u32,
) -> Result<(), RuntimeCatalogError> {
    let mask = buckets.len().saturating_sub(1);
    let mut slot = hash_str(kind.as_str()) & mask;
    for _ in 0..buckets.len() {
        let cell = buckets.get_mut(slot).ok_or(RuntimeCatalogError::Bounds)?;
        if cell.0 == EMPTY {
            *cell = (start, end);
            return Ok(());
        }
        slot = slot.wrapping_add(1) & mask;
    }
    Ok(())
}

#[inline]
fn hash_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

#[inline]
fn finalize(mut hash: u64) -> usize {
    hash ^= hash >> 33;
    hash = hash.wrapping_mul(0xff51_afd7_ed55_8ccd);
    hash ^= hash >> 33;
    bucket_hash(hash)
}

#[inline]
fn bucket_hash(hash: u64) -> usize {
    let Ok(slot) = usize::try_from(hash).or_else(|_| usize::try_from(hash & u64::from(u32::MAX)))
    else {
        return 0;
    };
    slot
}

#[inline]
fn hash_str(text: &str) -> usize {
    finalize(hash_bytes(FNV_OFFSET, text.as_bytes()))
}

#[inline]
fn hash_pair(left: &str, right: &str) -> usize {
    let h = hash_bytes(FNV_OFFSET, left.as_bytes());
    let inner_h = hash_bytes(h, &[0xff]);
    finalize(hash_bytes(inner_h, right.as_bytes()))
}

const fn source_kind(relation: &RelationshipPlan) -> &Kind {
    &relation.source_kind
}

fn sorted<'t, T, K: Ord>(
    items: &'t [T],
    key: impl Fn(&'t T) -> K,
) -> Result<Box<[usize]>, RuntimeCatalogError> {
    let mut positions = Vec::new();
    positions
        .try_reserve_exact(items.len())
        .map_err(|_| RuntimeCatalogError::Bounds)?;
    positions.extend(0..items.len());
    positions.sort_by(|left, right| {
        let left_key = items.get(*left).map(&key);
        let right_key = items.get(*right).map(&key);
        left_key.cmp(&right_key).then_with(|| left.cmp(right))
    });
    Ok(positions.into_boxed_slice())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_index_returns_none_and_empty_relationships() -> Result<(), RuntimeCatalogError> {
        let index = Index::new(&[], &[], &[])?;
        let kind = Kind::parse("AWS::S3::Bucket")?;
        assert!(index.lookup_index(&[], "s3", "ListBuckets").is_none());
        assert!(index.name_path(&[], &kind).is_none());
        assert_eq!(index.relationships_from(&[], &kind).count(), 0);
        Ok(())
    }

    #[test]
    fn bucket_capacity_is_power_of_two_with_headroom() -> Result<(), RuntimeCatalogError> {
        assert_eq!(table_capacity(0)?, 0);
        assert_eq!(table_capacity(1)?, 8);
        assert_eq!(table_capacity(4)?, 8);
        assert_eq!(table_capacity(8)?, 16);
        assert_eq!(table_capacity(16)?, 32);
        assert_eq!(table_capacity(17)?, 64);
        assert!(matches!(
            table_capacity(usize::MAX),
            Err(RuntimeCatalogError::Bounds)
        ));
        assert!(matches!(
            table_capacity((usize::MAX / 2) + 1),
            Err(RuntimeCatalogError::Bounds)
        ));
        for n in [1_usize, 3, 4, 5, 16, 17, 1000] {
            let cap = table_capacity(n)?;
            assert!(cap.is_power_of_two());
            assert!(cap >= n.saturating_mul(2));
            assert!(cap >= 8);
        }
        Ok(())
    }

    #[test]
    fn name_paths_preserve_first_duplicate_and_find_all_entries_and_misses()
    -> Result<(), RuntimeCatalogError> {
        let mut entries = Vec::new();
        for i in 0..64_u32 {
            let kind = Kind::parse(&format!("AWS::Test::Kind{i}"))?;
            let path = vec![crate::record::FieldId::new(i + 1)?].into_boxed_slice();
            entries.push(KindNamePath { kind, path });
        }
        // Duplicate of Kind0 with a different path — first entry must win.
        entries.push(KindNamePath {
            kind: Kind::parse("AWS::Test::Kind0")?,
            path: vec![crate::record::FieldId::new(999)?].into_boxed_slice(),
        });
        let index = Index::new(&[], &entries, &[])?;
        for i in 0..64_u32 {
            let kind = Kind::parse(&format!("AWS::Test::Kind{i}"))?;
            let found = index.name_path(&entries, &kind);
            assert!(found.is_some());
            assert_eq!(
                found.map(|entry| entry
                    .path
                    .iter()
                    .map(crate::record::FieldId::value)
                    .collect::<Vec<_>>()),
                Some(vec![i + 1])
            );
        }
        let missing = Kind::parse("AWS::Test::DoesNotExist")?;
        assert!(index.name_path(&entries, &missing).is_none());
        Ok(())
    }
}

#[cfg(test)]
mod invariant_tests;

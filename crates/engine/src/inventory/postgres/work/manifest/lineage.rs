use super::RawPlanDimensions;
use crate::inventory::{self, StoreError, SweepPartition, SweepSelectionMode};
use inventory_core::inventory::{AccountId, OperationId, Region, ServiceId};

pub(super) fn scope_parameters(scopes: &[Vec<u8>]) -> Result<Vec<&[u8]>, StoreError> {
    let mut keys = Vec::new();
    keys.try_reserve_exact(scopes.len())
        .map_err(|_| StoreError::Invalid("sweep plan exceeds bounds"))?;
    keys.extend(scopes.iter().map(Vec::as_slice));
    Ok(keys)
}

pub(super) fn catalog_authority(
    fingerprint: &[u8; 32],
    expected: &[u8],
    current: Option<&[u8]>,
) -> Option<[u8; 32]> {
    (current == Some(expected)).then_some(*fingerprint)
}

pub(super) fn root(fingerprint: &[u8; 32], root: Option<&[u8]>) -> Option<([u8; 32], Vec<u8>)> {
    root.map(|key| (*fingerprint, key.to_vec()))
}

pub(super) struct Header {
    pub(super) fingerprint: Vec<u8>,
    pub(super) mode: String,
    pub(super) digest: Vec<u8>,
    pub(super) partition_text: String,
    pub(super) account_text: String,
    pub(super) version: i16,
    pub(super) complete: bool,
    pub(super) planned_count: i64,
}

pub(super) struct ValidHeader {
    fingerprint: [u8; 32],
    mode: SweepSelectionMode,
    catalog_digest: [u8; 32],
    partition: SweepPartition,
    account_text: String,
    planned_count: usize,
}

impl Header {
    pub(super) fn validate(self) -> Option<ValidHeader> {
        let planned_count = usize::try_from(self.planned_count).ok()?;
        if !self.complete
            || self.version != inventory::SWEEP_PLAN_VERSION
            || planned_count > inventory::MAX_SWEEP_PLAN_SCOPES
        {
            return None;
        }
        Some(ValidHeader {
            fingerprint: self.fingerprint.try_into().ok()?,
            mode: parse_selection_mode(&self.mode).ok()?,
            catalog_digest: self.digest.try_into().ok()?,
            partition: parse_partition(&self.partition_text).ok()?,
            account_text: self.account_text,
            planned_count,
        })
    }
}

impl ValidHeader {
    pub(super) fn with_dimensions(self, arrays: RawPlanDimensions) -> Option<PersistedPlan> {
        let (account, selection) =
            decode_plan_dimensions(self.mode, self.partition, &self.account_text, arrays)?;
        Some(PersistedPlan {
            fingerprint: self.fingerprint,
            selection,
            catalog_digest: self.catalog_digest,
            account,
            planned_count: self.planned_count,
        })
    }
}

pub(super) struct PersistedPlan {
    fingerprint: [u8; 32],
    selection: crate::inventory::SweepSelection,
    catalog_digest: [u8; 32],
    account: AccountId,
    planned_count: usize,
}

impl PersistedPlan {
    pub(super) fn authority(&self, scopes: &[Vec<u8>]) -> Option<[u8; 32]> {
        let fingerprint = inventory::sweep_plan_fingerprint(inventory::SweepPlanFingerprintInput {
            selection: &self.selection,
            catalog_digest: &self.catalog_digest,
            encoded_scopes: scopes,
        })
        .ok()?;
        (fingerprint == self.fingerprint && self.selection.mode() == SweepSelectionMode::Full)
            .then_some(fingerprint)
    }
}

pub(super) struct ScopeKeys<'a> {
    plan: &'a PersistedPlan,
    keys: Vec<Vec<u8>>,
    total: usize,
}

impl<'a> ScopeKeys<'a> {
    pub(super) fn new(plan: &'a PersistedPlan) -> Result<Self, StoreError> {
        let mut keys = Vec::new();
        keys.try_reserve_exact(plan.planned_count)
            .map_err(|_| StoreError::Invalid("sweep plan exceeds bounds"))?;
        Ok(Self {
            plan,
            keys,
            total: 0,
        })
    }

    pub(super) fn limit(&self) -> Result<i64, StoreError> {
        self.plan
            .planned_count
            .checked_add(1)
            .and_then(|n| i64::try_from(n).ok())
            .ok_or(StoreError::Invalid("sweep plan exceeds bounds"))
    }

    pub(super) fn push(&mut self, key: Vec<u8>) -> Result<bool, StoreError> {
        if self.keys.len() >= self.plan.planned_count || key.len() > 16_384 {
            return Ok(false);
        }
        let total = self
            .total
            .checked_add(key.len())
            .filter(|bytes| *bytes <= inventory::MAX_SWEEP_PLAN_BYTES)
            .ok_or(StoreError::Invalid("sweep plan exceeds byte bound"))?;
        let Ok(decoded) = inventory::decode_scope_key(&key) else {
            return Ok(false);
        };
        if inventory::work::transitions::encode_scope(&decoded)? != key
            || decoded.account() != &self.plan.account
            || matches!(decoded.region(), Region::Regional(region) if !self.plan.selection.partition().accepts_region(region.as_str()))
        {
            return Ok(false);
        }
        self.total = total;
        self.keys.push(key);
        Ok(true)
    }

    pub(super) fn finish(self) -> Option<Vec<Vec<u8>>> {
        (self.keys.len() == self.plan.planned_count).then_some(self.keys)
    }
}

fn strictly_increasing<T: Ord>(values: &[T]) -> bool {
    values
        .windows(2)
        .all(|pair| matches!(pair, [left, right] if left < right))
}

fn decode_plan_dimensions(
    mode: crate::inventory::SweepSelectionMode,
    partition: crate::inventory::SweepPartition,
    account_text: &str,
    arrays: RawPlanDimensions,
) -> Option<(AccountId, crate::inventory::SweepSelection)> {
    let account = parse_id(AccountId::parse, account_text).ok()?;
    let selected_accounts = parse_ids(arrays.0, AccountId::parse).ok()?;
    let selected_regions = parse_ids(arrays.1, Region::parse).ok()?;
    let selected_services = parse_ids(arrays.2, ServiceId::parse).ok()?;
    let selected_operations = parse_ids(arrays.3, OperationId::parse).ok()?;
    if selected_accounts.len() != 1
        || selected_accounts.first() != Some(&account)
        || !strictly_increasing(&selected_regions)
        || !strictly_increasing(&selected_services)
        || !strictly_increasing(&selected_operations)
    {
        return None;
    }
    let selection = crate::inventory::SweepSelection::from_canonical_dimensions(
        mode,
        partition,
        selected_accounts,
        selected_regions,
        selected_services,
        selected_operations,
    )
    .ok()?;
    Some((account, selection))
}

fn parse_selection_mode(value: &str) -> Result<crate::inventory::SweepSelectionMode, StoreError> {
    if value == "full" {
        Ok(crate::inventory::SweepSelectionMode::Full)
    } else if value == "selected" {
        Ok(crate::inventory::SweepSelectionMode::Selected)
    } else {
        Err(StoreError::Invalid("invalid sweep plan mode"))
    }
}

fn parse_partition(value: &str) -> Result<crate::inventory::SweepPartition, StoreError> {
    if value == "aws" {
        Ok(crate::inventory::SweepPartition::Aws)
    } else if value == "aws-cn" {
        Ok(crate::inventory::SweepPartition::AwsCn)
    } else if value == "aws-us-gov" {
        Ok(crate::inventory::SweepPartition::AwsUsGov)
    } else {
        Err(StoreError::Invalid("invalid sweep partition"))
    }
}

fn parse_id<T>(
    parse: impl Fn(&str) -> Result<T, inventory_core::inventory::InventoryError>,
    value: &str,
) -> Result<T, StoreError> {
    parse(value).map_err(StoreError::from)
}

fn parse_ids<T>(
    values: Vec<String>,
    parse: impl Fn(&str) -> Result<T, inventory_core::inventory::InventoryError>,
) -> Result<Vec<T>, StoreError> {
    values.iter().map(|value| parse_id(&parse, value)).collect()
}

#[cfg(test)]
mod tests {
    use super::super::tests::full_plan;
    use super::*;

    fn header() -> Header {
        Header {
            fingerprint: vec![1; 32],
            mode: "full".into(),
            digest: vec![2; 32],
            partition_text: "aws".into(),
            account_text: "123456789012".into(),
            version: inventory::SWEEP_PLAN_VERSION,
            complete: true,
            planned_count: 1,
        }
    }

    #[test]
    fn only_complete_bounded_headers_enter_the_stream() {
        assert!(header().validate().is_some());
        for invalid in [
            Header {
                complete: false,
                ..header()
            },
            Header {
                planned_count: -1,
                ..header()
            },
            Header {
                planned_count: i64::MAX,
                ..header()
            },
            Header {
                version: -1,
                ..header()
            },
            Header {
                fingerprint: vec![0; 31],
                ..header()
            },
            Header {
                digest: vec![0; 33],
                ..header()
            },
            Header {
                mode: "unknown".into(),
                ..header()
            },
            Header {
                partition_text: "bad".into(),
                ..header()
            },
        ] {
            assert!(invalid.validate().is_none());
        }
    }

    #[test]
    fn exact_canonical_keys_are_required_for_authority() {
        let account = AccountId::parse("123456789012").unwrap_or_else(|_| unreachable!());
        let plan = full_plan(&account, [2; 32]).unwrap_or_else(|_| unreachable!());
        let persisted = PersistedPlan {
            fingerprint: plan.authority_fingerprint(),
            selection: plan.selection().clone(),
            catalog_digest: [2; 32],
            account,
            planned_count: 1,
        };
        let mut keys = ScopeKeys::new(&persisted).unwrap_or_else(|_| unreachable!());
        assert!(matches!(keys.limit(), Ok(2)));
        assert!(matches!(keys.push(vec![0; 16_385]), Ok(false)));
        assert!(matches!(keys.push(vec![]), Ok(false)));
        assert!(keys.finish().is_none());
        let mut next_keys = ScopeKeys::new(&persisted).unwrap_or_else(|_| unreachable!());
        let key = plan.encoded_scopes().first().cloned().unwrap_or_default();
        assert!(matches!(next_keys.push(key.clone()), Ok(true)));
        assert!(matches!(next_keys.push(key), Ok(false)));
        assert!(persisted.authority(&[]).is_none());
        assert!(
            next_keys
                .finish()
                .and_then(|item_keys| persisted.authority(&item_keys))
                .is_some()
        );
    }

    #[test]
    fn missing_catalog_or_unproven_root_cannot_supply_lineage() {
        assert_eq!(catalog_authority(&[1; 32], b"a", None), None);
        assert_eq!(catalog_authority(&[1; 32], b"a", Some(b"b")), None);
        assert_eq!(catalog_authority(&[1; 32], b"a", Some(b"a")), Some([1; 32]));
        assert!(root(&[1; 32], None).is_none());
        assert_eq!(root(&[1; 32], Some(&[9])), Some(([1; 32], vec![9])));
    }
}

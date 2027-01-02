use inventory_core::inventory::{AccountId, OperationId, Region, ScopeKey, ServiceId};
use sha2::{Digest, Sha256};

use super::{decode_scope_key, encode_scope_key};

#[derive(Debug, thiserror::Error)]
pub enum SweepPlanError {
    #[error("schema or stored data is invalid: {0}")]
    Invalid(&'static str),
    #[error(transparent)]
    Domain(#[from] inventory_core::inventory::InventoryError),
    #[error(transparent)]
    ScopeKey(#[from] crate::inventory::work::transitions::ScopeKeyError),
}

pub const MAX_SWEEP_PLAN_SCOPES: usize = 100_000;
pub const MAX_SWEEP_PLAN_BYTES: usize = 16_777_216;
pub const SWEEP_PLAN_VERSION: i16 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SweepSelectionMode {
    Full,
    Selected,
}

impl SweepSelectionMode {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Full => "full",
            Self::Selected => "selected",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SweepPartition {
    Aws,
    AwsCn,
    AwsUsGov,
}

impl SweepPartition {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Aws => "aws",
            Self::AwsCn => "aws-cn",
            Self::AwsUsGov => "aws-us-gov",
        }
    }

    pub(crate) fn accepts_region(self, region: &str) -> bool {
        match self {
            Self::Aws => {
                !region.starts_with("cn-")
                    && !region.starts_with("us-gov-")
                    && !region.starts_with("us-iso")
                    && !region.starts_with("eu-isoe-")
                    && !region.starts_with("eusc-")
            }
            Self::AwsCn => region.starts_with("cn-"),
            Self::AwsUsGov => region.starts_with("us-gov-"),
        }
    }

    pub fn from_home_region(region: &str) -> Result<Self, SweepPlanError> {
        Region::parse(region)
            .map_err(|_| SweepPlanError::Invalid("invalid partition home region"))?;
        Self::home_partition(region).ok_or(SweepPlanError::Invalid("unsupported AWS partition"))
    }

    fn home_partition(region: &str) -> Option<Self> {
        if region.starts_with("cn-") {
            return Some(Self::AwsCn);
        }
        if region.starts_with("us-gov-") {
            return Some(Self::AwsUsGov);
        }
        Self::Aws.accepts_region(region).then_some(Self::Aws)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SweepSelection {
    mode: SweepSelectionMode,
    partition: SweepPartition,
    selected_accounts: Vec<AccountId>,
    selected_regions: Vec<Region>,
    selected_services: Vec<ServiceId>,
    selected_operations: Vec<OperationId>,
}

impl SweepSelection {
    pub(crate) fn from_canonical_dimensions(
        mode: SweepSelectionMode,
        partition: SweepPartition,
        selected_accounts: Vec<AccountId>,
        selected_regions: Vec<Region>,
        selected_services: Vec<ServiceId>,
        selected_operations: Vec<OperationId>,
    ) -> Result<Self, SweepPlanError> {
        let selection = Self {
            mode,
            partition,
            selected_accounts,
            selected_regions,
            selected_services,
            selected_operations,
        };
        validate_selection(&selection)?;
        Ok(selection)
    }

    pub fn from_dimensions(
        mode: SweepSelectionMode,
        account: AccountId,
        partition: SweepPartition,
        mut selected_regions: Vec<Region>,
        service_selectors: &[String],
    ) -> Result<Self, SweepPlanError> {
        if service_selectors.len() > 4_096 {
            return Err(SweepPlanError::Invalid("sweep selection exceeds bounds"));
        }
        if selected_regions
            .iter()
            .any(|region| !partition.accepts_region(region.as_str()))
        {
            return Err(SweepPlanError::Invalid(
                "selected region partition mismatch",
            ));
        }
        let mut selected_services = Vec::new();
        let mut selected_operations = Vec::new();
        selected_services
            .try_reserve(service_selectors.len())
            .map_err(|_| SweepPlanError::Invalid("sweep selection exceeds bounds"))?;
        selected_operations
            .try_reserve(service_selectors.len())
            .map_err(|_| SweepPlanError::Invalid("sweep selection exceeds bounds"))?;
        for selector in service_selectors {
            let (service, operation) = selector
                .split_once(':')
                .map_or((selector.as_str(), None), |(service, operation)| {
                    (service, Some(operation))
                });
            if operation.is_some_and(|item_operation| item_operation.is_empty()) {
                return Err(SweepPlanError::Invalid("invalid selected operation"));
            }
            selected_services.push(
                ServiceId::parse(service)
                    .map_err(|_| SweepPlanError::Invalid("invalid selected service"))?,
            );
            if let Some(present_operation) = operation {
                selected_operations.push(
                    OperationId::parse(present_operation)
                        .map_err(|_| SweepPlanError::Invalid("invalid selected operation"))?,
                );
            }
        }
        let mut selected_accounts = Vec::new();
        selected_accounts
            .try_reserve_exact(1)
            .map_err(|_| SweepPlanError::Invalid("sweep selection exceeds bounds"))?;
        selected_accounts.push(account);
        canonicalize(&mut selected_regions, 128)?;
        canonicalize(&mut selected_services, 256)?;
        canonicalize(&mut selected_operations, 4_096)?;
        let selection = Self {
            mode,
            partition,
            selected_accounts,
            selected_regions,
            selected_services,
            selected_operations,
        };
        validate_selection(&selection)?;
        Ok(selection)
    }

    #[must_use]
    pub fn mode(&self) -> SweepSelectionMode {
        self.mode
    }

    #[must_use]
    pub fn partition(&self) -> SweepPartition {
        self.partition
    }

    #[must_use]
    pub fn selected_accounts(&self) -> &[AccountId] {
        &self.selected_accounts
    }

    #[must_use]
    pub fn selected_regions(&self) -> &[Region] {
        &self.selected_regions
    }

    #[must_use]
    pub fn selected_services(&self) -> &[ServiceId] {
        &self.selected_services
    }

    #[must_use]
    pub fn selected_operations(&self) -> &[OperationId] {
        &self.selected_operations
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SweepPlan {
    selection: SweepSelection,
    catalog_digest: [u8; 32],
    scopes: Vec<Vec<u8>>,
    authority_fingerprint: [u8; 32],
}

impl SweepPlan {
    pub fn new<'a>(
        selection: SweepSelection,
        catalog_digest: [u8; 32],
        scopes: impl IntoIterator<Item = &'a ScopeKey>,
    ) -> Result<Self, SweepPlanError> {
        validate_selection(&selection)?;
        let expected_account = selection
            .selected_accounts
            .first()
            .ok_or(SweepPlanError::Invalid("sweep plan account is missing"))?;
        let mut encoded = Vec::new();
        encoded
            .try_reserve(MAX_SWEEP_PLAN_SCOPES.min(1_024))
            .map_err(|_| SweepPlanError::Invalid("sweep plan exceeds bounds"))?;
        let mut total_bytes = 0_usize;
        for scope in scopes {
            if encoded.len() == MAX_SWEEP_PLAN_SCOPES {
                return Err(SweepPlanError::Invalid("sweep plan exceeds bounds"));
            }
            if encoded.len() == encoded.capacity() {
                encoded
                    .try_reserve(1)
                    .map_err(|_| SweepPlanError::Invalid("sweep plan exceeds bounds"))?;
            }
            if scope.account() != expected_account {
                return Err(SweepPlanError::Invalid("planned scope account mismatch"));
            }
            if let Region::Regional(region) = scope.region()
                && !selection.partition.accepts_region(region.as_str())
            {
                return Err(SweepPlanError::Invalid("planned scope partition mismatch"));
            }
            let key = encode_scope_key(scope).map_err(SweepPlanError::from)?;
            total_bytes = total_bytes
                .checked_add(key.len())
                .filter(|bytes| *bytes <= MAX_SWEEP_PLAN_BYTES)
                .ok_or(SweepPlanError::Invalid("sweep plan exceeds byte bound"))?;
            encoded.push(key);
        }
        if encoded.len() > MAX_SWEEP_PLAN_SCOPES
            || (selection.mode == SweepSelectionMode::Full && encoded.is_empty())
        {
            return Err(SweepPlanError::Invalid("sweep plan exceeds bounds"));
        }
        encoded.sort_unstable();
        if encoded
            .windows(2)
            .any(|pair| matches!(pair, [left, right] if left == right))
        {
            return Err(SweepPlanError::Invalid("duplicate planned sweep scope"));
        }
        let authority_fingerprint = sweep_plan_fingerprint(SweepPlanFingerprintInput {
            selection: &selection,
            catalog_digest: &catalog_digest,
            encoded_scopes: &encoded,
        })?;
        Ok(Self {
            selection,
            catalog_digest,
            scopes: encoded,
            authority_fingerprint,
        })
    }

    #[must_use]
    pub fn selection(&self) -> &SweepSelection {
        &self.selection
    }

    #[must_use]
    pub fn catalog_digest(&self) -> &[u8; 32] {
        &self.catalog_digest
    }

    #[must_use]
    pub fn planned_count(&self) -> usize {
        self.scopes.len()
    }

    #[must_use]
    pub fn authority_fingerprint(&self) -> [u8; 32] {
        self.authority_fingerprint
    }

    #[must_use]
    pub fn encoded_scopes(&self) -> &[Vec<u8>] {
        &self.scopes
    }

    pub(crate) fn selected_accounts(&self) -> Vec<&str> {
        self.selection
            .selected_accounts
            .iter()
            .map(AccountId::as_str)
            .collect()
    }

    pub(crate) fn selected_regions(&self) -> Vec<&str> {
        self.selection
            .selected_regions
            .iter()
            .map(Region::as_str)
            .collect()
    }

    pub(crate) fn selected_services(&self) -> Vec<&str> {
        self.selection
            .selected_services
            .iter()
            .map(ServiceId::as_str)
            .collect()
    }

    pub(crate) fn selected_operations(&self) -> Vec<&str> {
        self.selection
            .selected_operations
            .iter()
            .map(OperationId::as_str)
            .collect()
    }
}

pub struct SweepPlanFingerprintInput<'a> {
    pub selection: &'a SweepSelection,
    pub catalog_digest: &'a [u8; 32],
    pub encoded_scopes: &'a [Vec<u8>],
}

pub fn sweep_plan_fingerprint(
    input: SweepPlanFingerprintInput<'_>,
) -> Result<[u8; 32], SweepPlanError> {
    let SweepPlanFingerprintInput {
        selection,
        catalog_digest,
        encoded_scopes,
    } = input;
    validate_selection(selection)?;
    if encoded_scopes.len() > MAX_SWEEP_PLAN_SCOPES
        || (selection.mode == SweepSelectionMode::Full && encoded_scopes.is_empty())
        || encoded_scopes
            .windows(2)
            .any(|pair| matches!(pair, [left, right] if left >= right))
    {
        return Err(SweepPlanError::Invalid("sweep plan exceeds bounds"));
    }
    let mut total_bytes = 0_usize;
    for key in encoded_scopes {
        if key.len() > 16_384 {
            return Err(SweepPlanError::Invalid("planned scope key exceeds bounds"));
        }
        total_bytes = total_bytes
            .checked_add(key.len())
            .filter(|bytes| *bytes <= MAX_SWEEP_PLAN_BYTES)
            .ok_or(SweepPlanError::Invalid("sweep plan exceeds byte bound"))?;
        let decoded = super::decode_scope_key(key).map_err(SweepPlanError::from)?;
        if encode_scope_key(&decoded).map_err(SweepPlanError::from)? != *key
            || selection
                .selected_accounts
                .binary_search(decoded.account())
                .is_err()
            || matches!(decoded.region(), Region::Regional(region) if !selection.partition.accepts_region(region.as_str()))
        {
            return Err(SweepPlanError::Invalid(
                "planned scope key is not canonical",
            ));
        }
    }
    let mut hash = Sha256::new();
    hash.update(b"aws-inventory/sweep-plan-authority/v1\0");
    hash_selection(
        &mut hash,
        selection.mode,
        selection.partition,
        (
            &selection.selected_accounts,
            &selection.selected_regions,
            &selection.selected_services,
        ),
        &selection.selected_operations,
    )?;
    hash.update(catalog_digest);
    hash_count(&mut hash, encoded_scopes.len())?;
    for scope in encoded_scopes {
        hash_count(&mut hash, scope.len())?;
        hash.update(scope);
    }
    Ok(hash.finalize().into())
}

fn validate_selection(selection: &SweepSelection) -> Result<(), SweepPlanError> {
    if selection.mode == SweepSelectionMode::Full
        && (!selection.selected_regions.is_empty()
            || !selection.selected_services.is_empty()
            || !selection.selected_operations.is_empty())
    {
        return Err(SweepPlanError::Invalid(
            "full sweep cannot include selected dimensions",
        ));
    }
    validate_dimensions(
        selection.partition,
        &selection.selected_accounts,
        &selection.selected_regions,
        &selection.selected_services,
        &selection.selected_operations,
    )
}

fn validate_dimensions(
    partition: SweepPartition,
    accounts: &[AccountId],
    regions: &[Region],
    services: &[ServiceId],
    operations: &[OperationId],
) -> Result<(), SweepPlanError> {
    if accounts.len() != 1
        || accounts.len() > 256
        || regions.len() > 128
        || services.len() > 256
        || operations.len() > 4_096
        || !strictly_sorted(accounts)
        || !strictly_sorted(regions)
        || !strictly_sorted(services)
        || !strictly_sorted(operations)
        || regions
            .iter()
            .any(|region| !partition.accepts_region(region.as_str()))
    {
        return Err(SweepPlanError::Invalid("sweep selection exceeds bounds"));
    }
    Ok(())
}

fn strictly_sorted<T: Ord>(values: &[T]) -> bool {
    values
        .windows(2)
        .all(|pair| matches!(pair, [left, right] if left < right))
}

fn hash_selection(
    hash: &mut Sha256,
    mode: SweepSelectionMode,
    partition: SweepPartition,
    (accounts, regions, services): (&[AccountId], &[Region], &[ServiceId]),
    operations: &[OperationId],
) -> Result<(), SweepPlanError> {
    hash.update(mode.as_str().as_bytes());
    hash.update([0]);
    hash.update(partition.as_str().as_bytes());
    hash.update([0]);
    hash_strings(hash, accounts.iter().map(AccountId::as_str))?;
    hash_strings(hash, regions.iter().map(Region::as_str))?;
    hash_strings(hash, services.iter().map(ServiceId::as_str))?;
    hash_strings(hash, operations.iter().map(OperationId::as_str))?;
    Ok(())
}

fn hash_strings<'a>(
    hash: &mut Sha256,
    mut values: impl ExactSizeIterator<Item = &'a str>,
) -> Result<(), SweepPlanError> {
    hash_count(hash, values.len())?;
    for value in &mut values {
        hash_count(hash, value.len())?;
        hash.update(value.as_bytes());
    }
    Ok(())
}

fn hash_count(hash: &mut Sha256, count: usize) -> Result<(), SweepPlanError> {
    let inner_count =
        u64::try_from(count).map_err(|_| SweepPlanError::Invalid("sweep plan exceeds bounds"))?;
    hash.update(inner_count.to_be_bytes());
    Ok(())
}
fn canonicalize<T: Ord>(values: &mut Vec<T>, maximum: usize) -> Result<(), SweepPlanError> {
    values.sort_unstable();
    values.dedup();
    if values.len() > maximum {
        return Err(SweepPlanError::Invalid("sweep selection exceeds bounds"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn selection(
        account: &AccountId,
        partition: SweepPartition,
    ) -> Result<SweepSelection, SweepPlanError> {
        SweepSelection::from_dimensions(
            SweepSelectionMode::Full,
            account.clone(),
            partition,
            Vec::new(),
            &[],
        )
    }

    fn scope(account: &AccountId, region: &str) -> Result<ScopeKey, SweepPlanError> {
        Ok(ScopeKey::new(
            account.clone(),
            Region::parse(region)?,
            ServiceId::parse("ec2")?,
            OperationId::parse("DescribeInstances")?,
            None,
        )?)
    }

    #[test]
    fn repeated_selectors_and_regions_are_deduplicated_before_bounds() -> Result<(), SweepPlanError>
    {
        let account = AccountId::parse("123456789012")?;
        let selectors = (0..300)
            .map(|index| format!("ec2:DescribeThing{index}"))
            .collect::<Vec<_>>();
        let selection = SweepSelection::from_dimensions(
            SweepSelectionMode::Selected,
            account.clone(),
            SweepPartition::Aws,
            Vec::new(),
            &selectors,
        )?;
        assert_eq!(selection.selected_services().len(), 1);
        assert_eq!(selection.selected_operations().len(), 300);
        let regions = (0..200)
            .map(|_| Region::parse("us-east-1"))
            .collect::<Result<Vec<_>, _>>()?;
        let next_selection = SweepSelection::from_dimensions(
            SweepSelectionMode::Selected,
            account,
            SweepPartition::Aws,
            regions,
            &[],
        )?;
        assert_eq!(next_selection.selected_regions().len(), 1);
        Ok(())
    }

    #[test]
    fn plans_reject_cross_partition_roots_and_accept_global_roots() -> Result<(), SweepPlanError> {
        let account = AccountId::parse("123456789012")?;
        let gov_scope = scope(&account, "us-gov-west-1")?;
        let gov_plan = SweepPlan::new(
            selection(&account, SweepPartition::AwsUsGov)?,
            [7; 32],
            [&gov_scope],
        )?;
        assert_eq!(gov_plan.planned_count(), 1);
        assert!(
            SweepPlan::new(
                selection(&account, SweepPartition::Aws)?,
                [7; 32],
                [&gov_scope],
            )
            .is_err()
        );
        let cn_scope = scope(&account, "cn-north-1")?;
        assert!(
            SweepPlan::new(
                selection(&account, SweepPartition::AwsUsGov)?,
                [7; 32],
                [&cn_scope],
            )
            .is_err()
        );
        let global_scope = scope(&account, "global")?;
        let global_plan = SweepPlan::new(
            selection(&account, SweepPartition::Aws)?,
            [7; 32],
            [&global_scope],
        )?;
        assert_eq!(global_plan.planned_count(), 1);
        let encoded = vec![encode_scope_key(&gov_scope)?];
        let invalid_selection = selection(&account, SweepPartition::Aws)?;
        assert!(
            sweep_plan_fingerprint(SweepPlanFingerprintInput {
                selection: &invalid_selection,
                catalog_digest: &[7; 32],
                encoded_scopes: &encoded,
            })
            .is_err()
        );
        Ok(())
    }
}

#[cfg(test)]
mod error_tests {
    use super::*;

    #[test]
    fn sweep_plan_error_invalid_is_static() {
        let error = SweepPlanError::Invalid("sweep plan exceeds bounds");
        assert!(matches!(
            error,
            SweepPlanError::Invalid("sweep plan exceeds bounds")
        ));
        assert_eq!(
            error.to_string(),
            "schema or stored data is invalid: sweep plan exceeds bounds"
        );
    }

    #[test]
    fn sweep_plan_error_domain_wraps_inventory_error() {
        let error: SweepPlanError = inventory_core::inventory::InventoryError::Account.into();
        assert!(matches!(error, SweepPlanError::Domain(_)));
    }

    #[test]
    fn sweep_plan_error_scope_key_wraps_scope_key_error() {
        let error: SweepPlanError =
            crate::inventory::work::transitions::ScopeKeyError::Invalid("scope key exceeds bounds")
                .into();
        assert!(matches!(error, SweepPlanError::ScopeKey(_)));
    }
}

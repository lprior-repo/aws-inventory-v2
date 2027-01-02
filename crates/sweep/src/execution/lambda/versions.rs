use super::{FieldId, MapRef, ValueRef};
use crate::execution::page::cursor::Cursor;
use inventory_core::inventory::{Region, ResourceKey, ScopeKey};
use inventory_engine::{
    inventory::{PageCommit, WorkLease},
    limiter::ApiExecutor,
};
use std::{
    collections::{BTreeMap, HashSet},
    sync::Mutex,
    time::Duration,
};
use tokio_util::sync::CancellationToken;

const MAX_PUBLISHED_FUNCTIONS: usize = 100_000;

#[derive(Default)]
pub(in crate::execution) struct Versions {
    regions: Mutex<BTreeMap<Region, Listing>>,
}

#[derive(Default)]
struct Listing {
    pages: u32,
    published: HashSet<Box<str>>,
    ready: CancellationToken,
    complete: bool,
}

impl Listing {
    fn include<'a>(
        &mut self,
        bindings: &[u8],
        token: Option<&[u8]>,
        observations: impl IntoIterator<Item = &'a ResourceKey>,
        field: FieldId,
    ) -> Option<()> {
        let resolved_bindings = MapRef::from_bytes(bindings).ok()?;
        if !matches!(
            resolved_bindings.get_field(field).ok()?,
            Some(ValueRef::Text("ALL"))
        ) || Cursor::decode(token).ok()?.pages != self.pages
        {
            return None;
        }
        for key in observations {
            match key.kind.as_str() {
                "AWS::Lambda::Function" => continue,
                "AWS::Lambda::Version" => {
                    if super::latest_function_base(key.id.as_str()).is_some() {
                        return None;
                    }
                }
                _ => return None,
            }
            let function = super::published_function(key.id.as_str())?;
            if self.published.contains(function) {
                continue;
            }
            if self.published.len() >= MAX_PUBLISHED_FUNCTIONS {
                return None;
            }
            self.published.try_reserve(1).ok()?;
            self.published.insert(function.into());
        }
        self.pages = self.pages.checked_add(1)?;
        Some(())
    }
}

impl Versions {
    pub(in crate::execution) fn record(&self, commit: &PageCommit, field: FieldId) {
        let Ok(mut regions) = self.regions.lock() else {
            return;
        };
        let region = commit.lease.scope().region();
        let listing = regions.entry(region.clone()).or_default();
        if !listing.ready.is_cancelled()
            && listing
                .include(
                    commit.lease.bindings(),
                    commit.lease.token(),
                    commit
                        .observations
                        .iter()
                        .map(|observation| observation.key()),
                    field,
                )
                .is_none()
        {
            listing.ready.cancel();
        }
    }

    pub(in crate::execution) fn finish(&self, region: &Region, complete: bool) {
        let Ok(mut regions) = self.regions.lock() else {
            return;
        };
        let Some(listing) = regions.get_mut(region) else {
            return;
        };
        if listing.ready.is_cancelled() {
            return;
        }
        listing.complete = complete;
        let ready = listing.ready.clone();
        drop(regions);
        ready.cancel();
    }

    pub(in crate::execution) async fn excludes_provisioned(
        &self,
        lease: &WorkLease,
        executor: &ApiExecutor,
    ) -> bool {
        self.excludes_provisioned_for(lease.scope(), lease.token().is_some(), executor)
            .await
    }

    async fn excludes_provisioned_for(
        &self,
        scope: &ScopeKey,
        paged: bool,
        executor: &ApiExecutor,
    ) -> bool {
        let Some(parent) = scope.parent() else {
            return false;
        };
        if parent.kind.as_str() != "AWS::Lambda::Function"
            || paged
            || scope.operation().as_str() != "ListProvisionedConcurrencyConfigs"
        {
            return false;
        }
        let Some(ready) = self.signal(scope) else {
            return false;
        };
        if !ready.is_cancelled() {
            tokio::select! {
                biased;
                () = executor.cancelled() => return false,
                () = ready.cancelled() => {},
                () = tokio::time::sleep(Duration::from_secs(30)) => return false,
            }
        }
        self.regions.lock().is_ok_and(|regions| {
            regions.get(scope.region()).is_some_and(|listing| {
                listing.complete && !listing.published.contains(parent.id.as_str())
            })
        })
    }

    fn signal(&self, scope: &ScopeKey) -> Option<CancellationToken> {
        let regions = self.regions.lock().ok()?;
        Some(regions.get(scope.region())?.ready.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use inventory_core::{
        inventory::{AccountId, Kind, OperationId, RegionId, ResourceId, ServiceId},
        record::{Key, Record, Value},
    };
    use inventory_engine::limiter::{ApiExecutor, ExecutorConfig};
    use std::collections::BTreeMap;

    type TestResult = Result<(), Box<dyn std::error::Error>>;
    const FUNCTION: &str = "arn:aws:lambda:us-east-1:123456789012:function:example";

    fn key(kind: &str, id: &str) -> Result<ResourceKey, inventory_core::inventory::InventoryError> {
        Ok(ResourceKey {
            account: AccountId::parse("123456789012")?,
            region: Region::parse("us-east-1")?,
            kind: Kind::parse(kind)?,
            id: ResourceId::parse(id)?,
        })
    }

    fn selector(
        field: FieldId,
        value: &str,
    ) -> Result<Vec<u8>, inventory_core::record::RecordError> {
        Ok(Record::encode(&Value::Map(BTreeMap::from([(
            Key::Field(field),
            Value::Text(value.to_owned()),
        )])))?
        .into_bytes())
    }

    fn scoped_operation(
        parent: Option<ResourceKey>,
        operation: &str,
    ) -> Result<ScopeKey, inventory_core::inventory::InventoryError> {
        scoped_operation_in_region(parent, operation, RegionId::parse("us-east-1")?)
    }

    fn scoped_operation_in_region(
        parent: Option<ResourceKey>,
        operation: &str,
        region: RegionId,
    ) -> Result<ScopeKey, inventory_core::inventory::InventoryError> {
        ScopeKey::new(
            AccountId::parse("123456789012")?,
            Region::Regional(region),
            ServiceId::parse("lambda")?,
            OperationId::parse(operation)?,
            parent,
        )
    }

    fn listed_versions(function: &str) -> Result<(Versions, Region), Box<dyn std::error::Error>> {
        let compiled = crate::consumer_fixture::compile(
            "lambda",
            "2015-03-31",
            &["ListFunctions", "ListVersionsByFunction"],
        )?;
        let catalog =
            inventory_core::catalog::runtime::RuntimeCatalog::from_bytes(&compiled.bytes)?;
        let field = crate::execution::lambda::version_field(
            catalog
                .lookup("lambda", "ListFunctions")
                .ok_or("ListFunctions plan absent")?,
        )?;
        let keys = [
            key("AWS::Lambda::Function", function)?,
            key("AWS::Lambda::Version", &format!("{function}:7"))?,
        ];
        let mut listing = Listing::default();
        let bindings = selector(field, "ALL")?;
        listing
            .include(&bindings, None, keys.iter(), field)
            .ok_or("valid complete bulk listing was rejected")?;
        listing.complete = true;
        let versions = Versions::default();
        let region = Region::Regional(RegionId::parse("us-east-1")?);
        versions
            .regions
            .lock()
            .map_err(|_| "Lambda listing lock poisoned")?
            .insert(region.clone(), listing);
        versions.finish(&region, true);
        Ok((versions, region))
    }

    #[tokio::test]
    async fn complete_bulk_listing_excludes_only_functions_without_published_versions() -> TestResult
    {
        let (versions, _) = listed_versions(FUNCTION)?;
        let executor = ApiExecutor::new(ExecutorConfig::default())?;
        let absent = key(
            "AWS::Lambda::Function",
            "arn:aws:lambda:us-east-1:123456789012:function:absent",
        )?;
        let present = key("AWS::Lambda::Function", FUNCTION)?;
        assert!(
            versions
                .excludes_provisioned_for(
                    &scoped_operation(Some(absent), "ListProvisionedConcurrencyConfigs")?,
                    false,
                    &executor,
                )
                .await
        );
        assert!(
            !versions
                .excludes_provisioned_for(
                    &scoped_operation(Some(present), "ListProvisionedConcurrencyConfigs")?,
                    false,
                    &executor,
                )
                .await
        );
        Ok(())
    }

    #[tokio::test]
    async fn malformed_bulk_observations_fail_open_for_provisioned_children() -> TestResult {
        let compiled = crate::consumer_fixture::compile(
            "lambda",
            "2015-03-31",
            &["ListFunctions", "ListVersionsByFunction"],
        )?;
        let catalog =
            inventory_core::catalog::runtime::RuntimeCatalog::from_bytes(&compiled.bytes)?;
        let parent = catalog
            .lookup("lambda", "ListFunctions")
            .ok_or("ListFunctions plan absent")?;
        let field = crate::execution::lambda::version_field(parent)?;
        let function = key("AWS::Lambda::Function", FUNCTION)?;
        let latest = key("AWS::Lambda::Version", &format!("{FUNCTION}:$LATEST"))?;
        let malformed = key("AWS::Lambda::Version", &format!("{FUNCTION}:alias"))?;
        let listed = [function, latest];
        let bindings = selector(field, "ALL")?;
        let mut listing = Listing::default();
        assert!(
            listing
                .include(&bindings, None, listed.iter(), field)
                .is_none()
        );
        let mut listing = Listing::default();
        assert!(
            listing
                .include(&bindings, None, std::iter::once(&malformed), field)
                .is_none()
        );
        listing.ready.cancel();
        let region = Region::Regional(RegionId::parse("us-east-1")?);
        let versions = Versions::default();
        versions
            .regions
            .lock()
            .map_err(|_| "Lambda listing lock poisoned")?
            .insert(region, listing);
        let absent = key(
            "AWS::Lambda::Function",
            "arn:aws:lambda:us-east-1:123456789012:function:absent",
        )?;
        let provisioned = scoped_operation(Some(absent), "ListProvisionedConcurrencyConfigs")?;
        let executor = ApiExecutor::new(ExecutorConfig::default())?;
        assert_fails_open(&versions, &provisioned, false, &executor).await
    }

    #[tokio::test]
    async fn incomplete_or_unrelated_bulk_evidence_fails_open_for_provisioned_children()
    -> TestResult {
        let (versions, _) = listed_versions(FUNCTION)?;
        let executor = ApiExecutor::new(ExecutorConfig::default())?;
        let absent = key(
            "AWS::Lambda::Function",
            "arn:aws:lambda:us-east-1:123456789012:function:absent",
        )?;
        let provisioned =
            scoped_operation(Some(absent.clone()), "ListProvisionedConcurrencyConfigs")?;
        for (scope, paged) in [
            (provisioned.clone(), true),
            (
                scoped_operation(Some(absent.clone()), "ListAliases")?,
                false,
            ),
            (
                scoped_operation(None, "ListProvisionedConcurrencyConfigs")?,
                false,
            ),
            (
                scoped_operation(
                    Some(key("AWS::Lambda::LayerVersion", "layer:3")?),
                    "ListProvisionedConcurrencyConfigs",
                )?,
                false,
            ),
            (
                scoped_operation_in_region(
                    Some(absent),
                    "ListProvisionedConcurrencyConfigs",
                    RegionId::parse("us-west-2")?,
                )?,
                false,
            ),
        ] {
            assert_fails_open(&versions, &scope, paged, &executor).await?;
        }

        let missing = Versions::default();
        assert_fails_open(&missing, &provisioned, false, &executor).await?;
        let incomplete = incomplete_listing(FUNCTION)?;
        assert_fails_open(&incomplete, &provisioned, false, &executor).await?;
        let cancelled = Versions::default();
        cancelled
            .regions
            .lock()
            .map_err(|_| "Lambda listing lock poisoned")?
            .insert(provisioned.region().clone(), Listing::default());
        let cancelled_executor = ApiExecutor::new(ExecutorConfig::default())?;
        cancelled_executor.cancel();
        assert_fails_open(&cancelled, &provisioned, false, &cancelled_executor).await
    }

    async fn assert_fails_open(
        versions: &Versions,
        scope: &ScopeKey,
        paged: bool,
        executor: &ApiExecutor,
    ) -> TestResult {
        assert!(
            !versions
                .excludes_provisioned_for(scope, paged, executor)
                .await,
            "unproven version absence must retain its provisioned-concurrency request"
        );
        Ok(())
    }

    fn incomplete_listing(function: &str) -> Result<Versions, Box<dyn std::error::Error>> {
        let (complete, region) = listed_versions(function)?;
        let mut listing = complete
            .regions
            .lock()
            .map_err(|_| "Lambda listing lock poisoned")?
            .remove(&region)
            .ok_or("complete listing absent")?;
        listing.ready.cancel();
        listing.complete = false;
        let incomplete = Versions::default();
        incomplete
            .regions
            .lock()
            .map_err(|_| "Lambda listing lock poisoned")?
            .insert(region.clone(), listing);
        Ok(incomplete)
    }
}

use super::{FieldId, MapRef, ValueRef};
use crate::execution::page::cursor::Cursor;
use inventory_core::inventory::{Region, ScopeKey};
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
    fn include(&mut self, commit: &PageCommit, field: FieldId) -> Option<()> {
        let bindings = MapRef::from_bytes(commit.lease.bindings()).ok()?;
        if !matches!(bindings.get_field(field).ok()?, Some(ValueRef::Text("ALL")))
            || Cursor::decode(commit.lease.token()).ok()?.pages != self.pages
        {
            return None;
        }
        let mut functions = 0_usize;
        let mut latest = 0_usize;
        for row in &commit.observations {
            let key = row.key();
            match key.kind.as_str() {
                "AWS::Lambda::Function" => {
                    functions = functions.checked_add(1)?;
                    continue;
                }
                "AWS::Lambda::Version" => {}
                _ => return None,
            }
            let (function, qualifier) = key.id.as_str().rsplit_once(':')?;
            if qualifier == "$LATEST" {
                latest = latest.checked_add(1)?;
                continue;
            }
            if self.published.contains(function) {
                continue;
            }
            if self.published.len() >= MAX_PUBLISHED_FUNCTIONS {
                return None;
            }
            self.published.try_reserve(1).ok()?;
            self.published.insert(function.into());
        }
        if latest != functions {
            return None;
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
        if !listing.ready.is_cancelled() && listing.include(commit, field).is_none() {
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
        let scope = lease.scope();
        let Some(parent) = scope.parent() else {
            return false;
        };
        if parent.kind.as_str() != "AWS::Lambda::Function"
            || lease.token().is_some()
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

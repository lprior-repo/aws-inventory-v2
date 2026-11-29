#[path = "accounts/concurrency.rs"]
mod concurrency;
#[path = "accounts/identity.rs"]
mod identity;
#[path = "accounts/index.rs"]
mod index;
#[path = "accounts/locks.rs"]
mod locks;
#[path = "accounts/recovery.rs"]
mod recovery;

use super::{PgPool, PgStore, TestResult, claim, run, support};
use inventory_core::inventory::{AccountId, Observation, ScopeKey};
use inventory_core::record::{Exclusions, FieldId, Key, Record, Value};
use inventory_engine::inventory::{InventoryStore, StoreError, SweepId, WorkSpec};
use std::collections::BTreeMap;

const ACCOUNT_A: &str = "111111111111";
const ACCOUNT_B: &str = "222222222222";

fn work(sweep: &str, account: &str) -> TestResult<WorkSpec> {
    let template = super::work(sweep, None)?;
    let scope = ScopeKey::new(
        AccountId::parse(account)?,
        template.scope().region().clone(),
        template.scope().service().clone(),
        template.scope().operation().clone(),
        None,
    )?;
    let bindings = Record::encode(&Value::Map(BTreeMap::from([(
        Key::Field(FieldId::new(2)?),
        Value::Text("target-name".to_owned()),
    )])))?;
    Ok(WorkSpec::new(
        SweepId::new(sweep.to_owned())?,
        scope,
        None,
        bindings.into_bytes(),
    )?)
}

fn observation(account: &str, id: &str, value: &str) -> TestResult<Observation> {
    let mut key = support::resource(id)?;
    key.account = AccountId::parse(account)?;
    let record = Record::encode(&Value::Map(BTreeMap::from([(
        Key::Field(FieldId::new(1)?),
        Value::Text(value.to_owned()),
    )])))?;
    Ok(Observation::new(key, record, &Exclusions::none(), None)?)
}

async fn manifest(store: &PgStore, sweep: &str, account: &str) -> TestResult<SweepId> {
    let sweep = SweepId::new(sweep.to_owned())?;
    store.create_sweep_manifest(&sweep, account).await?;
    Ok(sweep)
}

async fn discover(store: &PgStore, account: &str) -> TestResult<Option<SweepId>> {
    Ok(InventoryStore::discover_active_sweep_for(store, &AccountId::parse(account)?).await?)
}

async fn collect(
    store: &PgStore,
    sweep: &str,
    account: &str,
    observations: Vec<Observation>,
) -> TestResult {
    manifest(store, sweep, account).await?;
    store.seed_works(&[work(sweep, account)?]).await?;
    store
        .commit_page(support::page(
            claim(store, sweep, 100).await?,
            observations,
            true,
            None,
            101,
        ))
        .await?;
    Ok(())
}

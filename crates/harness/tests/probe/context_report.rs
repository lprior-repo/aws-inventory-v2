use super::{context::Context, server::TestResult};
use inventory_core::catalog::runtime::RuntimeCatalog;

impl Context {
    pub async fn report(&self, catalog: &RuntimeCatalog<'_>) -> TestResult<String> {
        inventory_sweep::validate_sdk_catalog(catalog)?;
        let context = self.sdk_context().await?;
        Ok(inventory_harness::probe::run(
            catalog,
            &context,
            self.executor(),
            self.region(),
            self.endpoint(),
            &[],
        )
        .await?)
    }
}

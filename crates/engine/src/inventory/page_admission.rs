use super::{PageCommit, SchemaRegistry, StoreError};

#[derive(Debug, thiserror::Error)]
pub enum PageAdmissionError {
    #[error("schema or stored data is invalid: {0}")]
    Invalid(&'static str),
    #[error(transparent)]
    Charge(#[from] inventory_core::inventory::page_charge::PageChargeError),
    #[error(transparent)]
    WorkContext(#[from] crate::inventory::work::WorkContextError),
    #[error(transparent)]
    Permissions(#[from] crate::inventory::relation_permissions::PermissionError),
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inventory::{CompleteCatalog, SweepId, WorkLease, WorkSpec, work::LeasePayload};
    use inventory_core::inventory::page_charge::matches_encoded_scope;
    use inventory_core::inventory::{AccountId, OperationId, Region, ScopeKey, ServiceId};

    type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

    fn registry() -> TestResult<SchemaRegistry> {
        let path =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/aws-api.catalog");
        let bytes = std::fs::read(path)?;
        let catalog = CompleteCatalog::from_bytes(&bytes)?;
        Ok(SchemaRegistry::from_complete(&catalog)?)
    }

    fn scope(operation: &str) -> TestResult<ScopeKey> {
        scope_for("123456789012", operation)
    }

    fn scope_for(account: &str, operation: &str) -> TestResult<ScopeKey> {
        Ok(ScopeKey::new(
            AccountId::parse(account)?,
            Region::parse("us-east-1")?,
            ServiceId::parse("ec2")?,
            OperationId::parse(operation)?,
            None,
        )?)
    }

    fn page(lease: WorkLease, children: Vec<WorkSpec>) -> PageCommit {
        PageCommit {
            lease,
            observations: Vec::new(),
            edges: Vec::new(),
            unresolved: Vec::new(),
            tags: Vec::new(),
            next_token: None,
            continuation_digest: None,
            children,
            done: true,
            observed_at_ms: 1,
        }
    }

    #[test]
    fn admitted_page_scope_does_not_match_foreign_account_queue_projection() -> TestResult {
        let registry = registry()?;
        let sweep = SweepId::new("page-admission-fixture".into())?;
        let lease = WorkLease {
            sweep,
            payload: LeasePayload::shared(scope("DescribeVpcs")?, vec![0xa0], Vec::new()),
            generation: 7,
            token: Some(b"lease-token".to_vec().into()),
            lease_until_ms: 100,
            pending_work: Some(1),
            coordinator: None,
        };
        let accepted = page(lease.clone(), Vec::new());
        let admitted = registry.admit_page(&accepted)?;
        let foreign_lease = WorkLease {
            payload: LeasePayload::shared(
                scope_for("210987654321", "DescribeVpcs")?,
                lease.bindings().to_vec(),
                lease.context().to_vec(),
            ),
            ..lease.clone()
        };
        let foreign_page = page(foreign_lease, Vec::new());
        let foreign_admitted = registry.admit_page(&foreign_page)?;

        let charge = admitted.page().page_charge();
        let foreign_charge = foreign_admitted.page().page_charge();
        assert_ne!(
            charge.lease.scope.account(),
            foreign_charge.lease.scope.account()
        );
        assert_eq!(
            charge.lease.scope.operation(),
            foreign_charge.lease.scope.operation()
        );
        assert_eq!(charge.lease.sweep, foreign_charge.lease.sweep);
        assert_eq!(charge.lease.generation, foreign_charge.lease.generation);
        assert_eq!(charge.lease.token, foreign_charge.lease.token);
        assert_eq!(charge.lease.bindings, foreign_charge.lease.bindings);
        assert_eq!(charge.lease.context, foreign_charge.lease.context);
        assert_eq!(admitted.catalog_digest(), foreign_admitted.catalog_digest());

        let admitted_scope = crate::inventory::work::ownership_scope_bytes(
            charge.lease.scope,
            charge.lease.bindings,
        )?;
        let foreign_scope = crate::inventory::work::ownership_scope_bytes(
            foreign_charge.lease.scope,
            foreign_charge.lease.bindings,
        )?;
        assert!(matches_encoded_scope(charge.lease.scope, &admitted_scope));
        assert!(matches_encoded_scope(
            foreign_charge.lease.scope,
            &foreign_scope
        ));
        assert!(!matches_encoded_scope(charge.lease.scope, &foreign_scope));
        Ok(())
    }

    #[test]
    fn rejects_same_account_unregistered_child_after_accepted_page_and_on_retry() -> TestResult {
        let registry = registry()?;
        let sweep = SweepId::new("page-admission-fixture".into())?;
        let lease = WorkLease {
            sweep: sweep.clone(),
            payload: LeasePayload::shared(scope("DescribeVpcs")?, vec![0xa0], Vec::new()),
            generation: 1,
            token: None,
            lease_until_ms: 100,
            pending_work: Some(1),
            coordinator: None,
        };
        let accepted = page(lease.clone(), Vec::new());
        let admitted = registry.admit_page(&accepted)?;
        assert!(std::ptr::eq(admitted.page(), &accepted));
        assert_eq!(admitted.catalog_digest(), registry.digest());

        let child = WorkSpec::new(sweep, scope("DefinitelyUnregistered")?, None, Vec::new())?;
        assert_eq!(child.scope().account(), lease.scope().account());
        let unregistered = page(lease, vec![child]);
        assert!(matches!(
            registry.admit_page(&unregistered),
            Err(StoreError::PageAdmission(PageAdmissionError::Invalid(_)))
        ));
        assert!(matches!(
            registry.admit_page(&unregistered),
            Err(StoreError::PageAdmission(PageAdmissionError::Invalid(_)))
        ));
        Ok(())
    }
}

pub struct AdmittedPage<'a> {
    page: &'a PageCommit,
    catalog_digest: &'a [u8; 32],
}

impl<'a> AdmittedPage<'a> {
    #[must_use]
    pub fn page(&self) -> &'a PageCommit {
        self.page
    }

    #[must_use]
    pub fn catalog_digest(&self) -> &'a [u8; 32] {
        self.catalog_digest
    }
}

impl SchemaRegistry {
    pub fn admit_page<'a>(&'a self, page: &'a PageCommit) -> Result<AdmittedPage<'a>, StoreError> {
        validate_page(self, page).map_err(StoreError::from)?;
        super::commit::edges::references(self, page)?;
        Ok(AdmittedPage {
            page,
            catalog_digest: self.digest(),
        })
    }
}

pub(super) fn validate_page(
    registry: &SchemaRegistry,
    page: &PageCommit,
) -> Result<(), PageAdmissionError> {
    let charge = page.page_charge();
    charge
        .validate_bounds()
        .and_then(|()| charge.validate_continuation())
        .and_then(|()| charge.validate_identity())?;
    for child in &page.children {
        child.validate_context()?;
        if child.sweep() != page.lease.sweep()
            || child.scope().account() != page.lease.scope().account()
            || !registry.allows(child.scope())
        {
            return Err(PageAdmissionError::Invalid(
                "child work is not in this sweep, account, or bound catalog",
            ));
        }
    }
    registry
        .permissions
        .validate_page(page)
        .map_err(PageAdmissionError::from)
}

#[cfg(test)]
mod error_tests {
    use super::*;

    #[test]
    fn page_admission_error_invalid_is_static() {
        let error = PageAdmissionError::Invalid(
            "child work is not in this sweep, account, or bound catalog",
        );
        assert!(matches!(
            error,
            PageAdmissionError::Invalid(
                "child work is not in this sweep, account, or bound catalog"
            )
        ));
    }

    #[test]
    fn page_admission_error_charge_wraps_page_charge_error() {
        let error: PageAdmissionError =
            inventory_core::inventory::page_charge::PageChargeError::Bounds.into();
        assert!(matches!(error, PageAdmissionError::Charge(_)));
    }

    #[test]
    fn page_admission_error_work_context_wraps_work_context_error() {
        let error: PageAdmissionError =
            crate::inventory::work::WorkContextError::Invalid("invalid work discovery context")
                .into();
        assert!(matches!(error, PageAdmissionError::WorkContext(_)));
    }

    #[test]
    fn page_admission_error_permissions_wraps_permission_error() {
        let error: PageAdmissionError =
            crate::inventory::relation_permissions::PermissionError::Invalid(
                "relationship evidence is not permitted by the checked catalog",
            )
            .into();
        assert!(matches!(error, PageAdmissionError::Permissions(_)));
    }
}

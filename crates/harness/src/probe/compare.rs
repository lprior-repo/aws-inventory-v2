mod shapes;
#[cfg(test)]
mod tests;
mod values;

use super::{
    AccountId, CallablePlan, Probe, ProbeError, RuntimeCatalog, StreamExt, SweepError,
    identity_account, stream,
};
use catalog_tool::overlay::{OperationName, OperationOverlay, ServiceOverlay, SkipEvidence};
use futures_util::TryStreamExt;
use inventory_core::{catalog::runtime::ExecutionBranch, record::Record};
use inventory_sweep::{ProbePage, ProbeScope, ProbeSession, probe_pair};
use std::collections::{BTreeMap, BTreeSet};

struct Evidence {
    service: String,
    parent: String,
    child: String,
    inputs_sha256: String,
    compared: String,
    resources: u32,
}

enum Comparison {
    Equal(u32),
    Different(String),
    Unverified(u32, UnverifiedReason),
}

enum UnverifiedReason {
    Empty,
    Unbound,
}

impl<'catalog> Probe<'_, 'catalog> {
    pub(super) async fn compare(
        &self,
        pairs: &[String],
        when: &str,
    ) -> Result<(String, String), ProbeError> {
        if when.trim().is_empty() || when.len() > 4096 || when.chars().any(char::is_control) {
            return Err(ProbeError::Invalid(
                "comparison date must be bounded nonempty text",
            ));
        }
        let mut distinct = BTreeSet::new();
        if let Some(duplicate) = pairs.iter().find(|pair| !distinct.insert(pair.as_str())) {
            return Err(ProbeError::DuplicatePair(duplicate.clone()));
        }
        let identity = self.bootstrap().await;
        let account = identity_account(identity.as_ref()).ok_or(ProbeError::Invalid(
            "comparison requires successful account identity probe",
        ))?;
        let (report, evidence) = stream::iter(pairs)
            .then(|pair| self.compare_pair(pair, account))
            .try_fold(
                (String::new(), Vec::new()),
                |(mut report, mut evidence), (row, result)| async move {
                    report.push_str(&row);
                    if let Some(present_result) = result {
                        evidence.push(present_result);
                    }
                    Ok::<_, ProbeError>((report, evidence))
                },
            )
            .await?;
        Ok((report, overlays(evidence, when)?))
    }

    async fn compare_pair(
        &self,
        pair: &str,
        account: &AccountId,
    ) -> Result<(String, Option<Evidence>), ProbeError> {
        let parts: Vec<_> = pair.split('/').collect();
        let [service, parent, child] = parts.as_slice() else {
            return Err(ProbeError::Invalid(
                "compare-pair requires service/Parent/Child",
            ));
        };
        let inner_parent = self
            .catalog
            .lookup(service, parent)
            .ok_or(ProbeError::Invalid("comparison parent is not callable"))?;
        let inner_child = self
            .catalog
            .lookup(service, child)
            .ok_or(ProbeError::Invalid("comparison child is not callable"))?;
        let scope = ProbeScope {
            region: self.region,
            account: Some(account),
            endpoint_override: Some(self.endpoint),
        };
        compare_plans(
            self.catalog,
            pair,
            inner_parent,
            inner_child,
            |parent_branch, child_branch| {
                Ok(ProbeSession::new(
                    self.catalog,
                    self.context,
                    self.executor,
                    inner_parent,
                    scope,
                )?
                .for_branches(parent_branch, child_branch))
            },
        )
        .await
    }
}

async fn compare_plans<'p, 'catalog, S, F>(
    catalog: &RuntimeCatalog<'catalog>,
    pair: &str,
    parent: &'p CallablePlan<'catalog>,
    child: &'p CallablePlan<'catalog>,
    make_source: F,
) -> Result<(String, Option<Evidence>), ProbeError>
where
    S: ResourceSource<'catalog>,
    F: Fn(Option<&'p ExecutionBranch>, Option<&'p ExecutionBranch>) -> Result<S, ProbeError>,
{
    if let Some(path) = shapes::missing(parent, child)? {
        return Ok((format!("{pair}\tdifferent\t{path}\n"), None));
    }
    let result = compare_branches(parent, child, make_source).await?;
    result_row(catalog, parent, child, result)
}

fn branches<'a>(
    plan: &'a CallablePlan<'_>,
) -> impl Iterator<Item = Option<&'a inventory_core::catalog::runtime::ExecutionBranch>> {
    std::iter::once(None)
        .filter(move |_| plan.branches().is_empty())
        .chain(plan.branches().iter().map(Some))
}

trait ResourceSource<'catalog> {
    type Page;

    fn is_bound_child(&self, child: &CallablePlan<'catalog>) -> bool;
    async fn root_page(&self) -> Result<Self::Page, SweepError>;
    async fn next_page(&self, page: &Self::Page) -> Result<Option<Self::Page>, SweepError>;
    fn items(page: &Self::Page) -> &[Record];
    async fn describe(
        &self,
        child: &CallablePlan<'catalog>,
        page: &Self::Page,
        row: &Record,
    ) -> Result<Record, SweepError>;
}

impl<'a, 'catalog> ResourceSource<'catalog> for ProbeSession<'a, 'catalog> {
    type Page = ProbePage;

    fn is_bound_child(&self, child: &CallablePlan<'catalog>) -> bool {
        ProbeSession::is_bound_child(self, child)
    }

    async fn root_page(&self) -> Result<ProbePage, SweepError> {
        ProbeSession::root_page(self).await
    }

    async fn next_page(&self, page: &ProbePage) -> Result<Option<ProbePage>, SweepError> {
        ProbeSession::next_page(self, page).await
    }

    fn items(page: &ProbePage) -> &[Record] {
        &page.items
    }

    async fn describe(
        &self,
        child: &CallablePlan<'catalog>,
        page: &ProbePage,
        row: &Record,
    ) -> Result<Record, SweepError> {
        let (_, described) = probe_pair(self, child, page, row).await?;
        Ok(described)
    }
}

async fn compare_branches<'p, 'catalog, S, F>(
    parent: &'p CallablePlan<'catalog>,
    child: &'p CallablePlan<'catalog>,
    make_source: F,
) -> Result<Comparison, ProbeError>
where
    S: ResourceSource<'catalog>,
    F: Fn(Option<&'p ExecutionBranch>, Option<&'p ExecutionBranch>) -> Result<S, ProbeError>,
{
    let mut count = 0u32;
    for parent_branch in branches(parent) {
        for child_branch in branches(child) {
            let source = make_source(parent_branch, child_branch)?;
            if !source.is_bound_child(child) {
                return Ok(Comparison::Unverified(count, UnverifiedReason::Unbound));
            }
            if let Some(result) = compare_branch_pair(&source, parent, child, &mut count).await? {
                return Ok(result);
            }
        }
    }
    Ok(Comparison::Equal(count))
}

async fn compare_branch_pair<'catalog, S: ResourceSource<'catalog>>(
    source: &S,
    parent: &CallablePlan<'catalog>,
    child: &CallablePlan<'catalog>,
    count: &mut u32,
) -> Result<Option<Comparison>, ProbeError> {
    let (resources, difference) = compare_resources(source, parent, child).await?;
    if resources == 0 {
        return Ok(Some(Comparison::Unverified(
            *count,
            UnverifiedReason::Empty,
        )));
    }
    *count = count
        .checked_add(resources)
        .ok_or(ProbeError::TotalOverflow)?;
    Ok(difference.map(Comparison::Different))
}

async fn compare_resources<'catalog, S: ResourceSource<'catalog>>(
    source: &S,
    parent: &CallablePlan<'catalog>,
    child: &CallablePlan<'catalog>,
) -> Result<(u32, Option<String>), ProbeError> {
    let mut page = Some(source.root_page().await?);
    let mut count = 0u32;
    while let Some(current) = page {
        if let Some(path) = compare_page_rows(source, parent, child, &current, &mut count).await? {
            return Ok((count, Some(path)));
        }
        page = source.next_page(&current).await?;
    }
    Ok((count, None))
}

async fn compare_page_rows<'catalog, S: ResourceSource<'catalog>>(
    source: &S,
    parent: &CallablePlan<'catalog>,
    child: &CallablePlan<'catalog>,
    page: &S::Page,
    count: &mut u32,
) -> Result<Option<String>, ProbeError> {
    for row in S::items(page) {
        let described = source.describe(child, page, row).await?;
        *count = count.checked_add(1).ok_or(ProbeError::TotalOverflow)?;
        if let Some(path) = values::difference(parent.service(), row, &described)? {
            return Ok(Some(path));
        }
    }
    Ok(None)
}

fn result_row(
    catalog: &RuntimeCatalog<'_>,
    parent: &CallablePlan<'_>,
    child: &CallablePlan<'_>,
    comparison: Comparison,
) -> Result<(String, Option<Evidence>), ProbeError> {
    let pair = format!(
        "{}/{}/{}",
        parent.service_name(),
        parent.operation_name(),
        child.operation_name()
    );
    let resources = match comparison {
        Comparison::Equal(resources) => resources,
        Comparison::Different(path) => {
            return Ok((format!("{pair}\tdifferent\t{path}\n"), None));
        }
        Comparison::Unverified(count, reason) => {
            let detail = match (count, reason) {
                (0, UnverifiedReason::Empty) => "no seeded resources".into(),
                (0, UnverifiedReason::Unbound) => {
                    "child binding is not exclusive to the parent branch".into()
                }
                (matched_count, UnverifiedReason::Empty) => {
                    format!("compared {matched_count} before an empty branch variant")
                }
                (matched_count, UnverifiedReason::Unbound) => {
                    format!(
                        "compared {matched_count} before a child branch not bound exclusively to the parent"
                    )
                }
            };
            return Ok((format!("{pair}\tunverified\t{detail}\n"), None));
        }
    };
    let compared = format!(
        "{}.{} == {}.{}; all modeled describe members and raw values",
        parent.operation_name(),
        selector(parent)?,
        child.operation_name(),
        selector(child)?
    );
    let evidence = Evidence {
        service: parent.service_name().into(),
        parent: parent.operation_name().into(),
        child: child.operation_name().into(),
        inputs_sha256: SkipEvidence::fingerprint(
            catalog,
            parent.service_name(),
            parent.operation_name(),
            child.operation_name(),
        )?,
        compared,
        resources,
    };
    Ok((format!("{pair}\tequal\t{resources}\n"), Some(evidence)))
}

fn selector(plan: &CallablePlan<'_>) -> Result<String, ProbeError> {
    use inventory_core::catalog::runtime::ItemPlan;
    match plan.items() {
        ItemPlan::Root => Ok("$".into()),
        ItemPlan::Path(path) | ItemPlan::Select { path, .. } => item_path(plan, path),
        ItemPlan::Nested { parents, items, .. } => {
            let resolved_parents = item_path(plan, parents)?;
            let item = plan.service().field_name(*items)?;
            Ok(format!("{resolved_parents}.{item}"))
        }
    }
}

fn item_path(
    plan: &CallablePlan<'_>,
    path: &[inventory_core::record::FieldId],
) -> Result<String, ProbeError> {
    path.iter()
        .map(|id| Ok(plan.service().field_name(*id)?.to_owned()))
        .collect::<Result<Vec<_>, ProbeError>>()
        .map(|names| names.join("."))
}

fn overlays(evidence: Vec<Evidence>, when: &str) -> Result<String, ProbeError> {
    let groups = evidence
        .iter()
        .fold(BTreeMap::<_, Vec<_>>::new(), |mut groups, proof| {
            groups
                .entry((proof.service.as_str(), proof.parent.as_str()))
                .or_default()
                .push(proof);
            groups
        });
    groups
        .into_iter()
        .try_fold(String::new(), |mut text, ((service, parent), children)| {
            let mut entry = OperationOverlay::default();
            children.into_iter().try_for_each(|proof| {
                let name = OperationName::new(&proof.child)?;
                let receipt = SkipEvidence::new(
                    service,
                    parent,
                    &proof.child,
                    &proof.inputs_sha256,
                    &proof.compared,
                    proof.resources,
                    when,
                )?;
                entry.skip.push(name.clone());
                entry.skip_evidence.insert(name, receipt);
                Ok::<_, ProbeError>(())
            })?;
            entry.skip.sort_unstable();
            let policy = ServiceOverlay::new(service, vec![(parent, entry)])?;
            text.push_str(&catalog_tool::overlay::generate::render_skip_receipts(
                &policy,
            )?);
            Ok(text)
        })
}

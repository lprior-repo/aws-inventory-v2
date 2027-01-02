use super::{
    render,
    select::{self, LibraryRequest, Surface, Target},
};
use inventory_assessment::query::library::{
    capture,
    capture_decision::Reason,
    library::{
        InventoryLibrary, Question,
        projection::Subject,
        query_id_value,
        subject_fields::{SubjectRegistration, subject_registration},
    },
    q03, q07, q08,
};
use inventory_core::{
    catalog::runtime::RuntimeCatalog,
    inventory::{Kind, OperationId, ServiceId},
};
use inventory_read::native::NativeReadError;
use std::process::ExitCode;

pub(super) const OFFLINE_ROW_LIMIT: usize = 1_000;

pub(super) fn offline_budget() -> q03::QueryBudget {
    q03::QueryBudget {
        max_rows: OFFLINE_ROW_LIMIT,
        ..q03::QueryBudget::default()
    }
}

pub(crate) fn library_query<'a>(
    library: &'a InventoryLibrary<'_>,
    schema: &q03::SnapshotSchema,
    subject: Subject,
    question: Question,
) -> anyhow::Result<q07::ValidatedNamedQuery<'a>> {
    let pack = library
        .pack(subject)
        .ok_or_else(|| anyhow::anyhow!("library pack {subject:?} is missing"))?;
    let id = query_id_value(subject, question);
    let definition = pack
        .definitions()
        .iter()
        .find(|definition| definition.id().get() == id)
        .ok_or_else(|| anyhow::anyhow!("library question Q{id} is missing"))?;
    Ok(q07::validate_named_query(
        definition,
        &q07::QueryCatalog::new(pack.definitions(), schema),
    )?)
}

pub(super) fn build_directory<'a>(
    bundled: &'a q07::QueryCatalog<'_>,
    library: &'a InventoryLibrary<'_>,
) -> select::Directory<'a> {
    select::Directory::new(
        bundled
            .definitions()
            .iter()
            .chain(library.packs().iter().flat_map(|pack| pack.definitions())),
    )
}

pub(super) fn resolve_cli_selector(
    selector: &str,
    directory: &select::Directory<'_>,
) -> anyhow::Result<Target> {
    select::resolve(Surface::Cli, selector, directory)
        .map_err(|reason| anyhow::anyhow!(select::selection_message(reason, selector)))
}

pub(super) fn render_show(
    selector: &str,
    local: &q08::LocalQueryCatalog,
    library: &InventoryLibrary<'_>,
    schema: &q03::SnapshotSchema,
    directory: &select::Directory<'_>,
) -> anyhow::Result<(String, ExitCode)> {
    let rendered = match resolve_cli_selector(selector, directory)? {
        Target::Bundled(_) => {
            let query = local
                .resolve_selector(selector)
                .map_err(render::LocalQueryCliError::from)?;
            render::render_query(&query)
        }
        Target::Library(subject, question) => {
            let query = library_query(library, schema, subject, question)?;
            render::render_library_query(&query, subject, question)
        }
    };
    rendered.map_err(anyhow::Error::from)
}

pub(super) fn prepare_library_cli_request(
    subject: Subject,
    question: Question,
    raw_url: Option<String>,
    account: Option<&str>,
    region: Option<&str>,
) -> Result<(LibraryRequest, String), Reason> {
    let url = raw_url.filter(|url| !url.is_empty());
    let request = select::check_request(subject, question, url.is_some(), account, region)?;
    let Some(present_url) = url else {
        return Err(Reason::DatabaseRequired);
    };
    Ok((request, present_url))
}

pub(super) struct LibraryExecutionPlan {
    pub registration: SubjectRegistration,
    pub planned: Vec<capture::PlannedRoot>,
    pub operations: Option<Vec<(ServiceId, OperationId)>>,
    pub kind: Kind,
}

pub(super) fn prepare_library_execution(
    catalog: &RuntimeCatalog<'_>,
    subject: Subject,
) -> anyhow::Result<Result<LibraryExecutionPlan, Reason>> {
    let Ok(registration) = subject_registration(catalog, subject) else {
        return Ok(Err(Reason::UnsupportedSchema));
    };
    let planned = match capture::planned_roots(catalog, subject) {
        Ok(planned) => planned,
        Err(reason) => return Ok(Err(reason)),
    };
    let operations = match capture::root_operations(&planned) {
        Ok(operations) => operations,
        Err(reason) => return Ok(Err(reason)),
    };
    let kind = Kind::parse(subject.catalog_kind())?;
    Ok(Ok(LibraryExecutionPlan {
        registration,
        planned,
        operations,
        kind,
    }))
}

pub(super) fn classify_read_error<T>(error: NativeReadError) -> anyhow::Result<Result<T, Reason>> {
    match capture::read_refusal(&error) {
        Some(reason) => Ok(Err(reason)),
        None => Err(anyhow::Error::from(error)),
    }
}

#[cfg(test)]
mod tests;

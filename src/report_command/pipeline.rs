use super::{
    args::{self, ArgError, Format, QueryTarget, RawRequest, Request, SourceArg},
    decision::{self, Counts, Reason, Refusal, refuse},
    estate::{self, Selected},
    queries,
    render::{self, QueryEntry},
    scopes::{self, Plans, SectionScope},
    source::Source,
    waste,
};
use crate::cli::{ReportArgs, ReportFormat};
use aws_inventory::cost_command;
use inventory_assessment::{
    evidence::view::AssessmentView,
    report::{
        delivery::{
            bounds::{OutputLimits, PreparedReport},
            path::{DeliveryError, PathError},
        },
        json::MAX_ASSESSMENT_JSON_BYTES,
        pdf::{PdfError, PdfPublicationError},
    },
};
use inventory_core::{catalog::runtime::RuntimeCatalog, inventory::AccountId};
use std::{
    path::{Path, PathBuf},
    process::ExitCode,
};

pub(crate) const REFUSED: u8 = 3;

pub(crate) type Run<T> = anyhow::Result<Result<T, Refusal>>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ParsedRequest<'a> {
    pub format: Format,
    pub source: SourceArg<'a>,
    pub request: Request,
    pub target: PathBuf,
}

#[derive(Debug)]
pub(crate) struct Selection<'a> {
    pub selected: Vec<Selected<'a>>,
    pub counts: Counts,
    pub scopes: Vec<SectionScope>,
}

pub(crate) struct AssemblyInputs<'a> {
    pub format: Format,
    pub runtime: &'a RuntimeCatalog<'a>,
    pub source: &'a Source,
    pub selection: &'a Selection<'a>,
    pub account: Option<&'a AccountId>,
    pub export: Option<(&'a cost_command::Export, &'a str)>,
    pub queries: Option<&'a [QueryEntry]>,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum RenderedOutput {
    Json {
        prepared: PreparedReport,
        limits: OutputLimits,
    },
    Pdf {
        bytes: Vec<u8>,
    },
    Csv {
        prepared: PreparedReport,
        limits: OutputLimits,
        names: Vec<&'static str>,
    },
}

pub(crate) fn format_published(path: &Path) -> String {
    format!("published {}\n", path.display())
}

pub(crate) fn refused_exit(refusal: &Refusal) -> (String, String, ExitCode) {
    (
        String::new(),
        format!("aws-inventory: report refused: {refusal}"),
        ExitCode::from(REFUSED),
    )
}

pub(crate) fn parse_request(options: &ReportArgs) -> Run<ParsedRequest<'_>> {
    let format = match options.format {
        ReportFormat::Json => Format::Json,
        ReportFormat::Csv => Format::Csv,
        ReportFormat::Pdf => Format::Pdf,
    };
    let source = match (
        options.database_env.as_deref(),
        options.history_dir.as_deref(),
        options.as_of_local_ms,
    ) {
        (Some(name), None, None) => SourceArg::Database(name),
        (None, Some(dir), Some(ms)) => SourceArg::History(dir, ms),
        _ => anyhow::bail!("give --database-env, or --history-dir with --as-of-local-ms"),
    };
    let raw = RawRequest {
        format,
        output: &options.output,
        source,
        account: options.account.as_deref(),
        queries: &options.queries,
    };
    let request = match args::check_request(&raw) {
        Ok(request) => request,
        Err(ArgError::Usage(message)) => anyhow::bail!(message),
        Err(ArgError::Refused(refusal)) => return Ok(Err(refusal)),
    };
    let target = request.output.parent.join(&request.output.name);
    Ok(Ok(ParsedRequest {
        format,
        source,
        request,
        target,
    }))
}

pub(crate) fn prepare_catalog<'a>(
    catalog_bytes: &'a [u8],
    queries: &[QueryTarget],
) -> Run<RuntimeCatalog<'a>> {
    let runtime = RuntimeCatalog::from_bytes(catalog_bytes)?;
    if let Err(refusal) = queries::check_subjects(&runtime, queries) {
        return Ok(Err(refusal));
    }
    Ok(Ok(runtime))
}

pub(crate) fn check_output_target(
    target: &Path,
    target_exists: bool,
    parent: &Path,
    parent_is_dir: bool,
) -> Run<()> {
    if target_exists {
        return Ok(Err(refuse(
            Reason::OutputExists,
            format!("{} exists; the report never replaces it", target.display()),
        )));
    }
    anyhow::ensure!(
        parent_is_dir,
        "--output's directory {} does not exist",
        parent.display()
    );
    Ok(Ok(()))
}

pub(crate) fn validate_cost_export(export: &cost_command::Export) -> Result<(), Refusal> {
    cost_command::lookup_keys(export).map_err(cost_refusal)?;
    Ok(())
}

pub(crate) fn prepare_scope_plans(runtime: &RuntimeCatalog<'_>) -> Result<Plans, Refusal> {
    scopes::plans(runtime)
}

pub(crate) fn require_database_url(
    env_name: &str,
    value: Option<String>,
) -> Result<String, Refusal> {
    value.filter(|url| !url.is_empty()).ok_or_else(|| {
        refuse(
            Reason::DbUnavailable,
            format!("set {env_name} to a PostgreSQL reader URL"),
        )
    })
}

pub(crate) fn select_estate<'a>(
    source: &'a Source,
    catalog_bytes: &[u8],
    plans: &Plans,
    account: Option<&AccountId>,
) -> Result<Selection<'a>, Refusal> {
    let selected = estate::classify(&source.records, catalog_bytes, account)?;
    let counts = estate::counts(&selected)?;
    let scopes = scopes::section_scopes(&source.rows, selected.iter().map(|item| item.key), plans)?;
    if let Some(reason) = decision::selection_refusal(selected.len(), scopes.len()) {
        return Err(refuse(
            reason,
            format!(
                "the selection holds {} resources and {} scopes; one section holds at most {} of each: split the report with --account",
                selected.len(),
                scopes.len(),
                decision::MAX_SCOPES
            ),
        ));
    }
    Ok(Selection {
        selected,
        counts,
        scopes,
    })
}

pub(crate) fn assemble_report(inputs: &AssemblyInputs<'_>) -> Run<RenderedOutput> {
    let cost = match inputs.export {
        Some((export, period)) => match cost_command::cost_report(
            export,
            period,
            Some(&estate::stored_keys(&inputs.source.records)),
        )
        .map_err(cost_refusal)
        {
            Ok(report) => Some(report),
            Err(refusal) => return Ok(Err(refusal)),
        },
        None => None,
    };
    let observed_at = render::observed_at_ms(&inputs.source.identity);
    let observed_at_u64 = u64::try_from(observed_at)?;
    let waste = match waste::Waste::assess(
        &waste::context(
            inputs.runtime,
            &inputs.source.records,
            &inputs.source.rows,
            observed_at,
        ),
        inputs.account,
        observed_at_u64,
    )? {
        Ok(waste) => waste,
        Err(refusal) => return Ok(Err(refusal)),
    };
    let report = render::Report {
        identity: &inputs.source.identity,
        catalog_digest: &inputs.source.catalog_digest,
        account: inputs.account,
        selected: &inputs.selection.selected,
        counts: inputs.selection.counts,
        scopes: &inputs.selection.scopes,
        waste: &waste,
        cost: cost.as_ref(),
        queries: inputs.queries,
    };
    let view = render::build_view(&report, render::source_link(&inputs.source.identity))?;
    render_output(inputs.format, &view, &report)
}

fn render_output(
    format: Format,
    view: &AssessmentView<'_>,
    report: &render::Report<'_>,
) -> Run<RenderedOutput> {
    match format {
        Format::Json => {
            let bytes = match render::render_json(view, report)? {
                Ok(bytes) => bytes,
                Err(refusal) => return Ok(Err(refusal)),
            };
            let (prepared, limits) =
                match render::prepare(&[bytes.as_slice()], MAX_ASSESSMENT_JSON_BYTES, "JSON")? {
                    Ok(value) => value,
                    Err(refusal) => return Ok(Err(refusal)),
                };
            Ok(Ok(RenderedOutput::Json { prepared, limits }))
        }
        Format::Pdf => {
            let bytes = match render::render_pdf(view, report)? {
                Ok(bytes) => bytes,
                Err(refusal) => return Ok(Err(refusal)),
            };
            Ok(Ok(RenderedOutput::Pdf { bytes }))
        }
        Format::Csv => {
            let files = match render::render_csv(view, report)? {
                Ok(files) => files,
                Err(refusal) => return Ok(Err(refusal)),
            };
            let bytes = files
                .iter()
                .map(|(_, bytes)| bytes.as_slice())
                .collect::<Vec<_>>();
            let names = files.iter().map(|(name, _)| *name).collect::<Vec<_>>();
            let (prepared, limits) = match render::prepare(&bytes, render::MAX_CSV_BYTES, "CSV")? {
                Ok(value) => value,
                Err(refusal) => return Ok(Err(refusal)),
            };
            Ok(Ok(RenderedOutput::Csv {
                prepared,
                limits,
                names,
            }))
        }
    }
}

pub(crate) fn cost_refusal(refusal: cost_command::refusal::Refusal) -> Refusal {
    refuse(
        Reason::CostRefused,
        format!("{}: {}", refusal.reason.code(), refusal.detail),
    )
}

pub(crate) fn pdf_delivery(error: PdfError) -> DeliveryError {
    DeliveryError::Io(std::io::Error::other(error.to_string()))
}

pub(crate) fn pdf_publication_error(error: PdfPublicationError) -> DeliveryError {
    match error {
        PdfPublicationError::Delivery(delivery_error) => delivery_error,
        PdfPublicationError::Bounds(bounds_error) => DeliveryError::Bounds(bounds_error),
        PdfPublicationError::Pdf(pdf_error) => pdf_delivery(pdf_error),
    }
}

pub(crate) fn publication_refusal(error: DeliveryError, target: &Path) -> Run<PathBuf> {
    let detail = format!("{}: {error}", target.display());
    match error {
        DeliveryError::TargetExists
        | DeliveryError::Path(PathError::NonFileTarget | PathError::SymlinkComponent) => {
            Ok(Err(refuse(Reason::OutputExists, detail)))
        }
        DeliveryError::PublicationIndeterminate(_) => Err(anyhow::anyhow!(
            "{detail}; the output may exist but its durability is not confirmed"
        )),
        DeliveryError::Bounds(_) => Ok(Err(refuse(Reason::OutputTooLarge, detail))),
        DeliveryError::Path(_)
        | DeliveryError::ExpectedSingleFile
        | DeliveryError::PlanMismatch
        | DeliveryError::Io(_) => Ok(Err(refuse(Reason::IoFailed, detail))),
    }
}

#[cfg(test)]
mod tests;

//! `Render` of the inventory and waste sections, then the format's
//! encoder into memory, every cap a refusal. Pure and deterministic: the
//! same source and inputs give the same bytes.

use super::args::QueryTarget;
use super::decision::Withheld;
use super::decision::{self, Counts, Coverage, Reason, Refusal, refuse};
use super::estate::{Selected, disposition_name, reason_name};
use super::scopes::{SectionScope, explanation};
use crate::query_command::library_run::LibraryAnswer;
use aws_inventory::cost_command::report as cost;
use inventory_assessment::{
    evidence::{
        fact::Eligibility,
        view::{
            AssessmentView, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator,
            ScopeExplanation, ScopeOutcomeEvidence, SectionInput, SectionStatus, ViewBuilder,
        },
    },
    report::{
        action_plan::ActionPlanReport,
        branding::Branding,
        compose::compose_report,
        csv::{
            field::{FieldError, append_field},
            inventory::encode_inventory_csv,
        },
        delivery::bounds::{BoundedReport, OutputLimits, PreparedReport},
        filter::ReportFilter,
        json::{self, JsonError, MAX_ASSESSMENT_JSON_BYTES},
        pdf::{
            MAX_PDF_BYTES, MAX_PDF_KEY_FINDINGS, MAX_PDF_PAGES, PdfError, PdfLimits,
            ReportAppendix, render_pdf_with_appendix,
        },
        redaction::{RedactionError, RedactionPolicy, share_view},
        template::Template,
    },
};
use inventory_core::inventory::{AccountId, ScopeOutcome};
use serde_json::{Value, json};

/// Each CSV file and the whole bundle.
pub(crate) const MAX_CSV_BYTES: usize = 64 * 1024 * 1024;
/// The section id the library's PDF and CSV paths read.
pub(crate) const SECTION: &str = "inventory";
pub(crate) const COST_SCOPE: &str = "all accounts";

/// Where the report's data came from, as the report names it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Identity {
    /// One `REPEATABLE READ READ ONLY` snapshot; `observed_at_ms` is the
    /// clock when it was opened.
    Database {
        name: String,
        oid: u32,
        observed_at_ms: i64,
    },
    /// The `.snap` file `HistoryIndex` chose as of `--as-of-local-ms`.
    Snapshot {
        sha256: [u8; 32],
        finished_at_ms: i64,
    },
}

/// One `--query` entry of the report.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    Answered(LibraryAnswer),
    Withheld(Withheld),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct QueryEntry {
    pub target: QueryTarget,
    pub name: String,
    pub outcome: Outcome,
}

/// Everything the report shows, already decided.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Report<'a> {
    pub identity: &'a Identity,
    pub catalog_digest: &'a [u8; 32],
    pub account: Option<&'a AccountId>,
    pub selected: &'a [Selected<'a>],
    pub counts: Counts,
    pub scopes: &'a [SectionScope],
    pub waste: &'a super::waste::Waste<'a>,
    pub cost: Option<&'a cost::Report>,
    /// `None` without `--query`.
    pub queries: Option<&'a [QueryEntry]>,
}

fn hex(bytes: &[u8]) -> String {
    base16ct::lower::encode_string(bytes)
}

/// The evidence source of every resource and scope: one byte naming the
/// kind of source (`d`atabase or `s`napshot); `client_report.source` names
/// the source itself. The library encodes each link byte as one JSON number
/// under a 6- or 7-segment path, and `json::decode` admits 262,144 such
/// segments, so a 69-byte `snap:<sha256>` link would make a section of more
/// than about 300 resources undecodable; one byte keeps a full section (4,096
/// resources and 4,096 scopes) within the decoder's budget.
pub(crate) const fn source_link(identity: &Identity) -> &'static [u8] {
    match identity {
        Identity::Database { .. } => b"d",
        Identity::Snapshot { .. } => b"s",
    }
}

pub(crate) const fn observed_at_ms(identity: &Identity) -> i64 {
    match identity {
        Identity::Database { observed_at_ms, .. } => *observed_at_ms,
        Identity::Snapshot { finished_at_ms, .. } => *finished_at_ms,
    }
}

pub(crate) fn complete_scopes(scopes: &[SectionScope]) -> usize {
    scopes
        .iter()
        .filter(|scope| scope.outcome == ScopeOutcome::Complete)
        .count()
}

/// `section_status`.
pub(crate) fn status(counts: Counts, scopes: &[SectionScope]) -> SectionStatus {
    if decision::section_complete(counts, scopes.len(), complete_scopes(scopes)) {
        SectionStatus::Complete
    } else {
        SectionStatus::Partial
    }
}

const fn eligibility(coverage: Coverage) -> (Eligibility, bool) {
    match coverage {
        Coverage::Eligible => (Eligibility::Eligible, true),
        Coverage::Default => (Eligibility::DefaultResource, true),
        Coverage::Unknown => (Eligibility::Unknown, false),
    }
}

/// Both resource denominators: known and equal to the counts when every
/// resource is classified, unknown otherwise.
pub(crate) fn denominators(counts: Counts) -> Option<(ResourceDenominator, ResourceDenominator)> {
    if counts.unclassified()? != 0 {
        return Some((ResourceDenominator::Unknown, ResourceDenominator::Unknown));
    }
    let deployed = u32::try_from(counts.deployed).ok()?;
    let excluded = u32::try_from(counts.excluded).ok()?;
    Some((
        ResourceDenominator::Known {
            eligible: deployed,
            observed: deployed,
        },
        ResourceDenominator::Known {
            eligible: excluded,
            observed: excluded,
        },
    ))
}

/// The one `inventory` section. A `ViewError` is a bug in this mapping,
/// never a refusal: every bound was checked in `Select`. Each incomplete
/// scope's view explanation is its outcome name, because the library
/// encodes explanation bytes as JSON numbers that count against the
/// decoder's budget; the full sentence (`scopes::explanation`) is in
/// `client_report.scopes`, `scopes.csv` and the PDF's "Scopes" page.
pub(crate) fn build_view<'a>(
    report: &Report<'a>,
    link: &'a [u8],
) -> anyhow::Result<AssessmentView<'a>> {
    let coverage = report
        .selected
        .iter()
        .map(|item| {
            let (eligibility, observed) = eligibility(decision::coverage(item.disposition));
            ResourceCoverageEvidence::new(item.key, eligibility, observed, link)
        })
        .collect::<Vec<_>>();
    let links = report
        .selected
        .iter()
        .map(|item| (item.key, link))
        .collect::<Vec<_>>();
    let outcomes = report
        .scopes
        .iter()
        .map(|scope| ScopeOutcomeEvidence::new(&scope.key, scope.outcome, link))
        .collect::<Vec<_>>();
    let explanations = report
        .scopes
        .iter()
        .filter(|scope| scope.outcome != ScopeOutcome::Complete)
        .map(|scope| {
            ScopeExplanation::new(
                scope.outcome,
                &scope.key,
                link,
                scope.outcome.as_str().as_bytes(),
            )
        })
        .collect::<Vec<_>>();
    let (eligible_resources, default_resources) = denominators(report.counts)
        .ok_or_else(|| anyhow::anyhow!("estate counts exceed the view's range"))?;
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: SECTION,
        status: status(report.counts, report.scopes),
        findings: &[],
        eligible_resources,
        default_resources,
        resource_coverage: &coverage,
        expected_scopes: ScopeDenominator::Known {
            expected: u32::try_from(report.scopes.len())?,
        },
        scope_outcomes: &outcomes,
        source_links: &links,
        scope_explanations: &explanations,
        observed_at_ms: u64::try_from(observed_at_ms(report.identity))?,
    })?;
    report.waste.add_section(
        &mut builder,
        u64::try_from(observed_at_ms(report.identity))?,
    )?;
    Ok(builder.finish())
}

fn source_value(report: &Report<'_>) -> Value {
    let mut value = match report.identity {
        Identity::Database {
            name,
            oid,
            observed_at_ms,
        } => json!({
            "kind": "database",
            "database": name,
            "database_oid": oid,
            "snapshot_time_ms": observed_at_ms,
        }),
        Identity::Snapshot {
            sha256,
            finished_at_ms,
        } => json!({
            "kind": "snapshot",
            "sha256": hex(sha256),
            "finished_at_ms": finished_at_ms,
        }),
    };
    if let Some(object) = value.as_object_mut() {
        object.insert(
            "catalog_digest".to_owned(),
            json!(hex(report.catalog_digest)),
        );
    }
    value
}

fn query_value(entry: &QueryEntry) -> Value {
    let id = format!("Q{}", entry.target.id);
    match &entry.outcome {
        Outcome::Withheld(withheld) => json!({
            "id": id,
            "name": entry.name,
            "status": "withheld",
            "reason": withheld.as_str(),
        }),
        Outcome::Answered(answer) => json!({
            "id": id,
            "name": entry.name,
            "status": "answered",
            "columns": answer.columns.iter().map(|column| column.name.as_str()).collect::<Vec<_>>(),
            "scopes": answer.scopes.iter().map(|(account, region)| json!({"account_id": account.as_str(), "region": region.as_str()})).collect::<Vec<_>>(),
            "rows": answer.rows.iter().map(|row| row.0.iter().map(crate::query_command::library_run::scalar_json).collect::<Vec<_>>()).collect::<Vec<_>>(),
        }),
    }
}

/// `client_report`: source, selection, estate (counts and every resource's
/// disposition and reason), section scopes, cost and query entries.
pub(crate) fn client_value(report: &Report<'_>) -> Value {
    let counts = report.counts;
    json!({
        "source": source_value(report),
        "account": report.account.map(AccountId::as_str),
        "estate": {
            "deployed": counts.deployed,
            "excluded": counts.excluded,
            "unknown": counts.unknown,
            "unreadable": counts.unreadable,
            "resources": report.selected.len(),
        },
        "resources": report.selected.iter().map(|item| json!({
            "account": item.key.account.as_str(),
            "region": item.key.region.as_str(),
            "resource_type": item.key.kind.as_str(),
            "resource_id": item.key.id.as_str(),
            "disposition": disposition_name(item.disposition),
            "reason": reason_name(item.reason),
        })).collect::<Vec<_>>(),
        "scopes": report.scopes.iter().map(|scope| json!({
            "account": scope.key.account().as_str(),
            "region": scope.key.region().as_str(),
            "service": scope.key.service().as_str(),
            "operation": scope.key.operation().as_str(),
            "outcome": scope.outcome.as_str(),
            "explanation": (scope.outcome != ScopeOutcome::Complete).then(|| explanation(scope.outcome)),
        })).collect::<Vec<_>>(),
        "waste": report.waste.json(),
        "cost_scope": report.cost.map(|_| COST_SCOPE),
        "cost": report.cost.map(cost::report_value),
        "queries": report.queries.map(|entries| entries.iter().map(query_value).collect::<Vec<_>>()),
    })
}

fn output_too_large(format: &str, detail: impl std::fmt::Display) -> Refusal {
    refuse(
        Reason::OutputTooLarge,
        format!(
            "the {format} report is over its cap ({detail}); narrow it with --account or use another format"
        ),
    )
}

type Rendered<T> = anyhow::Result<Result<T, Refusal>>;

/// JSON: the library view plus the `client_report` root extension, at most
/// 16 MiB (`MAX_ASSESSMENT_JSON_BYTES`).
/// It is written only if `json::decode` reads it back: the decoder's own
/// number budgets (tokens, path bytes, path segments) are part of the cap.
pub(crate) fn render_json(view: &AssessmentView<'_>, report: &Report<'_>) -> Rendered<Vec<u8>> {
    let text =
        match json::encode_with_extension(view, Some(("client_report", client_value(report)))) {
            Ok(text) => text,
            Err(JsonError::InvalidField("json_bytes")) => {
                return Ok(Err(output_too_large(
                    "JSON",
                    format!("{MAX_ASSESSMENT_JSON_BYTES} bytes"),
                )));
            }
            Err(error) => return Err(error.into()),
        };
    match json::decode(&text) {
        Ok(_) => Ok(Ok(text.into_bytes())),
        Err(JsonError::InvalidField(field)) if decoder_budget(field) => Ok(Err(output_too_large(
            "JSON",
            format!("the decoder's {field} budget"),
        ))),
        Err(error) => Err(error.into()),
    }
}

/// The decoder budgets a well-formed report can exceed.
pub(crate) fn decoder_budget(field: &str) -> bool {
    matches!(
        field,
        "json_number_tokens" | "json_number_bytes" | "json_number_paths"
    )
}

/// One bundle file. Fields use `inventory.csv`'s encoder: quoted when
/// needed, and a stored value a spreadsheet would run as a formula gets a
/// leading `'`. A field over the encoder's bound is an error, never cut.
fn csv_text(
    header: &str,
    rows: impl IntoIterator<Item = Vec<String>>,
) -> Result<String, FieldError> {
    let mut text = format!("{header}\n");
    for row in rows {
        for (index, field) in row.iter().enumerate() {
            if index > 0 {
                text.push(',');
            }
            append_field(&mut text, field)?;
        }
        text.push('\n');
    }
    Ok(text)
}

fn report_rows(report: &Report<'_>) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut add = |key: &str, value: String| rows.push(vec![key.to_owned(), value]);
    match report.identity {
        Identity::Database {
            name,
            oid,
            observed_at_ms,
        } => {
            add("source", "database".to_owned());
            add("database", name.clone());
            add("database_oid", oid.to_string());
            add("snapshot_time_ms", observed_at_ms.to_string());
        }
        Identity::Snapshot {
            sha256,
            finished_at_ms,
        } => {
            add("source", "snapshot".to_owned());
            add("sha256", hex(sha256));
            add("finished_at_ms", finished_at_ms.to_string());
        }
    }
    add("catalog_digest", hex(report.catalog_digest));
    add(
        "account",
        report
            .account
            .map_or_else(|| "all".to_owned(), |account| account.as_str().to_owned()),
    );
    let counts = report.counts;
    add(
        "status",
        status_name(status(counts, report.scopes)).to_owned(),
    );
    add("deployed", counts.deployed.to_string());
    add("excluded", counts.excluded.to_string());
    add("unknown", counts.unknown.to_string());
    add("unreadable", counts.unreadable.to_string());
    add("resources", report.selected.len().to_string());
    add("scopes", report.scopes.len().to_string());
    add(
        "complete_scopes",
        complete_scopes(report.scopes).to_string(),
    );
    add(
        "cost",
        report.cost.map_or("absent", |_| COST_SCOPE).to_owned(),
    );
    add(
        "queries",
        report.queries.map_or(0, <[QueryEntry]>::len).to_string(),
    );
    rows
}

const fn status_name(status: SectionStatus) -> &'static str {
    match status {
        SectionStatus::Complete => "complete",
        SectionStatus::Partial => "partial",
        SectionStatus::Unknown => "unknown",
        SectionStatus::Unavailable => "unavailable",
    }
}

fn estate_rows(selected: &[Selected<'_>]) -> impl Iterator<Item = Vec<String>> {
    selected.iter().map(|item| {
        vec![
            item.key.account.as_str().to_owned(),
            item.key.region.as_str().to_owned(),
            item.key.kind.as_str().to_owned(),
            item.key.id.as_str().to_owned(),
            disposition_name(item.disposition).to_owned(),
            reason_name(item.reason).to_owned(),
        ]
    })
}

fn scope_rows(scopes: &[SectionScope]) -> impl Iterator<Item = Vec<String>> {
    scopes.iter().map(|scope| {
        vec![
            scope.key.account().as_str().to_owned(),
            scope.key.region().as_str().to_owned(),
            scope.key.service().as_str().to_owned(),
            scope.key.operation().as_str().to_owned(),
            scope.outcome.as_str().to_owned(),
            if scope.outcome == ScopeOutcome::Complete {
                String::new()
            } else {
                explanation(scope.outcome).to_owned()
            },
        ]
    })
}

fn scalar_text(scalar: &inventory_assessment::query::q03::Scalar) -> String {
    use inventory_assessment::query::q03::Scalar;
    match scalar {
        Scalar::Null => String::new(),
        Scalar::Boolean(value) => value.to_string(),
        Scalar::Integer(value) => value.to_string(),
        Scalar::Text(value) => value.to_string(),
        Scalar::TimestampMillis(value) => value.to_string(),
    }
}

/// The `queries.csv` column a library answer column fills.
pub(crate) fn query_column(name: &str) -> usize {
    match name {
        "account_id" => 4,
        "region" => 5,
        "resource_id" => 6,
        "state" => 7,
        "resource_count" => 8,
        _ => 9,
    }
}

pub(crate) const QUERIES_HEADER: &str =
    "query_id,name,status,reason,account,region,resource_id,state,count,detail";

/// The `detail` of the one row of a query answered with no rows.
const NO_ROWS: &str = "no_rows";

fn query_rows(entries: &[QueryEntry]) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    for entry in entries {
        let head = |status: &str, reason: &str| {
            let mut row = vec![
                format!("Q{}", entry.target.id),
                entry.name.clone(),
                status.to_owned(),
                reason.to_owned(),
            ];
            row.resize(10, String::new());
            row
        };
        match &entry.outcome {
            Outcome::Withheld(withheld) => rows.push(head("withheld", withheld.as_str())),
            Outcome::Answered(answer) => {
                // An honest zero still has its row: the query was answered.
                if answer.rows.is_empty() {
                    let mut row = head("answered", "");
                    if let Some(detail) = row.last_mut() {
                        NO_ROWS.clone_into(detail);
                    }
                    rows.push(row);
                }
                for values in &answer.rows {
                    let mut row = head("answered", "");
                    for (column, value) in answer.columns.iter().zip(&values.0) {
                        if let Some(slot) = row.get_mut(query_column(&column.name)) {
                            if !slot.is_empty() {
                                slot.push(' ');
                            }
                            slot.push_str(&scalar_text(value));
                        }
                    }
                    rows.push(row);
                }
            }
        }
    }
    rows
}

/// The CSV bundle's files, in publication order: `report.csv`,
/// `inventory.csv`, `estate.csv`, `scopes.csv`, then `cost.csv` with
/// `--cur-dir` and `queries.csv` with `--query`, followed by `waste.csv`.
pub(crate) fn render_csv(
    view: &AssessmentView<'_>,
    report: &Report<'_>,
) -> Rendered<Vec<(&'static str, Vec<u8>)>> {
    // share_view encodes the view as JSON first; that cap is a refusal too.
    match json::encode(view) {
        Ok(_) => {}
        Err(JsonError::InvalidField("json_bytes")) => {
            return Ok(Err(output_too_large("CSV", "the view's JSON over 16 MiB")));
        }
        Err(error) => return Err(error.into()),
    }
    let shared = match share_view(view, &RedactionPolicy::new(&[], &[], &[])) {
        Ok(shared) => shared,
        Err(RedactionError::ReportTooLarge) => {
            return Ok(Err(output_too_large("CSV", "the view's JSON over 16 MiB")));
        }
        Err(error) => return Err(error.into()),
    };
    let inventory = match encode_inventory_csv(&shared) {
        Ok(text) => text,
        Err(inventory_assessment::report::csv::inventory::InventoryCsvError::OutputTooLarge) => {
            return Ok(Err(output_too_large("CSV", "inventory.csv over 64 MiB")));
        }
        Err(error) => return Err(error.into()),
    };
    match own_files(report, inventory) {
        Ok(files) => Ok(Ok(files)),
        Err(error) => Ok(Err(output_too_large("CSV", error))),
    }
}

fn own_files(
    report: &Report<'_>,
    inventory: String,
) -> Result<Vec<(&'static str, Vec<u8>)>, FieldError> {
    let mut files = vec![
        (
            "report.csv",
            csv_text("key,value", report_rows(report))?.into_bytes(),
        ),
        ("inventory.csv", inventory.into_bytes()),
        (
            "estate.csv",
            csv_text(
                "account,region,resource_type,resource_id,disposition,reason",
                estate_rows(report.selected),
            )?
            .into_bytes(),
        ),
        (
            "scopes.csv",
            csv_text(
                "account,region,service,operation,outcome,explanation",
                scope_rows(report.scopes),
            )?
            .into_bytes(),
        ),
    ];
    if let Some(cost) = report.cost {
        files.push(("cost.csv", cost::render_csv(cost).into_bytes()));
    }
    if let Some(entries) = report.queries {
        files.push((
            "queries.csv",
            csv_text(QUERIES_HEADER, query_rows(entries))?.into_bytes(),
        ));
    }
    files.push((
        "waste.csv",
        csv_text(
            "check_id,account,region,resource_type,resource_id,disposition,reason,age_days,billing_dimension,billing_month,savings_usd_micros",
            report.waste.csv_rows(),
        )?
        .into_bytes(),
    ));
    Ok(files)
}

fn bounds_limits(max_bytes: usize, files: usize) -> anyhow::Result<OutputLimits> {
    Ok(OutputLimits::new(u128::try_from(max_bytes)?, files).validate()?)
}

/// The files as one bounded report: each file and the whole at most
/// `max_bytes`, or `output_too_large`.
pub(crate) fn prepare(
    files: &[&[u8]],
    max_bytes: usize,
    format: &str,
) -> Rendered<(PreparedReport, OutputLimits)> {
    let limits = bounds_limits(max_bytes, files.len().max(1))?;
    if files.iter().any(|bytes| bytes.len() > max_bytes) {
        return Ok(Err(output_too_large(
            format,
            format!("{max_bytes} bytes per file"),
        )));
    }
    let mut output = BoundedReport::new(limits);
    for bytes in files {
        let written = output
            .reserve_file()
            .and_then(|()| output.write_chunk(bytes))
            .and_then(|()| output.finish_file());
        if let Err(error) = written {
            return Ok(Err(output_too_large(format, error)));
        }
    }
    match output.finish() {
        Ok(prepared) => Ok(Ok((prepared, limits))),
        Err(error) => Ok(Err(output_too_large(format, error))),
    }
}

/// The PDF wraps lines at spaces and so keeps one space of a run; every
/// space it would drop is written as `\u{0020}`, the PDF's own notation for
/// other white space.
fn pdf_value(value: &str) -> String {
    let mut text = String::with_capacity(value.len());
    let mut characters = value.chars().peekable();
    let mut after_space = true;
    while let Some(character) = characters.next() {
        if character == ' ' && (after_space || characters.peek().is_none()) {
            text.push_str("\\u{0020}");
        } else {
            text.push(character);
        }
        after_space = character == ' ';
    }
    text
}

/// The four counts, then every resource with its full identity,
/// disposition and reason: the report body names a resource by id alone.
fn estate_lines(report: &Report<'_>) -> Vec<String> {
    let counts = report.counts;
    let mut lines = vec![
        format!("Deployed: {}", counts.deployed),
        format!("Excluded: {}", counts.excluded),
        format!("Unknown: {}", counts.unknown),
        format!("Unreadable: {}", counts.unreadable),
    ];
    lines.extend(report.selected.iter().map(|item| {
        format!(
            "{} {} {} {}: {} ({})",
            item.key.account.as_str(),
            item.key.region.as_str(),
            item.key.kind.as_str(),
            pdf_value(item.key.id.as_str()),
            disposition_name(item.disposition),
            reason_name(item.reason)
        )
    }));
    lines
}

/// The scope counts, what each incomplete outcome present means, and every
/// incomplete scope with its account and region.
fn scope_lines(scopes: &[SectionScope]) -> Vec<String> {
    let mut lines = vec![format!(
        "{} of {} root scopes complete.",
        complete_scopes(scopes),
        scopes.len()
    )];
    let present = scopes
        .iter()
        .map(|scope| scope.outcome)
        .filter(|outcome| *outcome != ScopeOutcome::Complete)
        .map(|outcome| (outcome.as_str(), outcome))
        .collect::<std::collections::BTreeMap<_, _>>();
    for (name, outcome) in present {
        let count = scopes
            .iter()
            .filter(|scope| scope.outcome == outcome)
            .count();
        lines.push(format!("{name} ({count}): {}", explanation(outcome)));
    }
    lines.extend(
        scopes
            .iter()
            .filter(|scope| scope.outcome != ScopeOutcome::Complete)
            .map(|scope| {
                format!(
                    "{} {} {} {}: {}",
                    scope.key.account().as_str(),
                    scope.key.region().as_str(),
                    scope.key.service().as_str(),
                    scope.key.operation().as_str(),
                    scope.outcome.as_str()
                )
            }),
    );
    lines
}

fn cost_lines(cost: &cost::Report) -> Vec<String> {
    let mut lines = vec![
        format!("Scope: {COST_SCOPE}. Period {}, {} parts, {} lines.", cost.period, cost.parts, cost.lines),
        "Basis: validated CUR 2.0 rows read from the export manifest; the source is not authenticated, totals are per currency with no conversion, and candidate matches are not attested attribution.".to_owned(),
    ];
    for (currency, totals) in &cost.currencies {
        lines.push(String::new());
        lines.push(format!(
            "{currency}: total {} over {} lines ({} rounded)",
            cost::money_text(totals.total.units),
            totals.total.lines,
            totals.rounded_lines
        ));
        for (label, map) in [("account", &totals.accounts), ("region", &totals.regions)] {
            for (key, sum) in map {
                lines.push(format!(
                    "  {label} {key}: {} ({} lines)",
                    cost::money_text(sum.units),
                    sum.lines
                ));
            }
        }
        for (key, sum) in &totals.categories {
            lines.push(format!(
                "  category {key}: {} ({} lines)",
                cost::money_text(sum.units),
                sum.lines
            ));
        }
    }
    lines.push(match cost.candidate {
        Some(counts) => format!(
            "Candidate match against the report's source: {} matched, {} unmatched.",
            counts.matched, counts.unmatched
        ),
        None => "Candidate match: absent.".to_owned(),
    });
    lines
}

fn query_lines(entries: &[QueryEntry]) -> Vec<String> {
    let mut lines = Vec::new();
    for entry in entries {
        match &entry.outcome {
            Outcome::Withheld(withheld) => lines.push(format!(
                "Q{} {}: withheld: {}",
                entry.target.id,
                entry.name,
                withheld.as_str()
            )),
            Outcome::Answered(answer) => {
                lines.push(format!(
                    "Q{} {}: answered, {} rows ({})",
                    entry.target.id,
                    entry.name,
                    answer.rows.len(),
                    answer
                        .columns
                        .iter()
                        .map(|column| column.name.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
                for row in &answer.rows {
                    lines.push(format!(
                        "  {}",
                        row.0
                            .iter()
                            .map(|value| pdf_value(&scalar_text(value)))
                            .collect::<Vec<_>>()
                            .join(", ")
                    ));
                }
            }
        }
    }
    lines
}

/// The PDF appendix: source, estate, cost and query pages.
pub(crate) fn appendix(report: &Report<'_>) -> ReportAppendix {
    let mut appendix = ReportAppendix::default();
    appendix.push_section(
        "Source",
        report_rows(report)
            .into_iter()
            .map(|row| row.join(": "))
            .collect(),
    );
    appendix.push_section("Estate", estate_lines(report));
    appendix.push_section("Scopes", scope_lines(report.scopes));
    if let Some(cost) = report.cost {
        appendix.push_section("Cost", cost_lines(cost));
    }
    if let Some(entries) = report.queries {
        appendix.push_section("Queries", query_lines(entries));
    }
    let waste = report.waste.pdf_lines().collect::<Vec<_>>();
    if !waste.is_empty() {
        appendix.push_section("Waste", waste);
    }
    appendix
}

/// PDF: `render_pdf` of the `inventory` template plus the appendix, at most
/// 64 pages and 2 MiB.
pub(crate) fn render_pdf(view: &AssessmentView<'_>, report: &Report<'_>) -> Rendered<Vec<u8>> {
    let policy = RedactionPolicy::new(&[], &[], &[]);
    let presentation = compose_report(
        view,
        &Template::parse(&[SECTION])?,
        ReportFilter::default(),
        &[],
        &policy,
    )?;
    let actions = ActionPlanReport::from_view(view, &[])?;
    let limits = PdfLimits::new(MAX_PDF_BYTES, MAX_PDF_PAGES, MAX_PDF_KEY_FINDINGS)?;
    match render_pdf_with_appendix(
        view,
        &presentation,
        &actions,
        &Branding::default(),
        limits,
        &appendix(report),
    ) {
        Ok(bytes) => Ok(Ok(bytes)),
        Err(
            error @ (PdfError::TooManyPages
            | PdfError::TooManyBytes
            | PdfError::FieldTooLong { .. }),
        ) => Ok(Err(output_too_large("PDF", error))),
        Err(error) => Err(error.into()),
    }
}

#[cfg(test)]
mod tests;

use crate::cli::QueryCommand;
use inventory_assessment::query::{
    library::{InventoryLibrary, Question, Subject, inventory_snapshot_schema},
    q03::{self, SnapshotSchema},
    q08,
};
use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_read::native::{NativeReadOptions, NativeReader, NativeSnapshot};
use std::{io::Write, process::ExitCode, time::Duration};
use tokio_util::sync::CancellationToken;

mod dispatch;
use inventory_assessment::query::library::capture;
use inventory_assessment::query::library::run as library_run;
mod render;
pub(crate) mod select;

use inventory_assessment::query::library::capture_decision::Reason;
pub(crate) use dispatch::library_query;
use inventory_assessment::query::library::run::LibraryAnswer;
use select::{LibraryRequest, Target};

pub(super) async fn execute(command: QueryCommand) -> anyhow::Result<(String, ExitCode)> {
    let cancel = CancellationToken::new();
    crate::signal_watcher::supervise(&cancel, Box::pin(execute_with_cancel(command, &cancel))).await
}

async fn execute_with_cancel(
    command: QueryCommand,
    cancel: &CancellationToken,
) -> anyhow::Result<(String, ExitCode)> {
    let local = q08::LocalQueryCatalog::bundled()?;
    let schema = inventory_snapshot_schema()?;
    let library = InventoryLibrary::new(&schema)?;
    let bundled = local.query_catalog();
    let directory = dispatch::build_directory(&bundled, &library);
    match command {
        QueryCommand::List => {
            render::render_list(&local, &library, &schema).map_err(anyhow::Error::from)
        }
        QueryCommand::Show { query: selector } => {
            dispatch::render_show(&selector, &local, &library, &schema, &directory)
        }
        QueryCommand::Execute {
            query: selector,
            database_env,
            account,
            region,
        } => match dispatch::resolve_cli_selector(&selector, &directory)? {
            Target::Bundled(_) => {
                let query = local
                    .resolve_selector(&selector)
                    .map_err(render::LocalQueryCliError::from)?;
                let outcome = local
                    .execute(query.id(), dispatch::offline_budget(), cancel)
                    .await
                    .map_err(render::LocalQueryCliError::from)?;
                render::render_outcome(&query, outcome).map_err(anyhow::Error::from)
            }
            Target::Library(subject, question) => {
                execute_library_cli(
                    &library,
                    &schema,
                    LibraryCliInput {
                        subject,
                        question,
                        database_env: database_env.as_deref(),
                        account: account.as_deref(),
                        region: region.as_deref(),
                    },
                    cancel,
                )
                .await
            }
        },
    }
}

struct LibraryCliInput<'a> {
    subject: Subject,
    question: Question,
    database_env: Option<&'a str>,
    account: Option<&'a str>,
    region: Option<&'a str>,
}

async fn execute_library_cli(
    library: &InventoryLibrary<'_>,
    schema: &SnapshotSchema,
    input: LibraryCliInput<'_>,
    cancel: &CancellationToken,
) -> anyhow::Result<(String, ExitCode)> {
    let LibraryCliInput {
        subject,
        question,
        database_env,
        account,
        region,
    } = input;
    let raw_url = database_env.and_then(|name| std::env::var(name).ok());
    let (request, url) =
        match dispatch::prepare_library_cli_request(subject, question, raw_url, account, region) {
            Ok(prepared) => prepared,
            Err(reason) => return Ok(refused(reason)?),
        };
    let catalog = RuntimeCatalog::from_bytes(aws_inventory::catalog::embedded())?;
    let options = LibraryExecutionOptions {
        read: CLI_READ_OPTIONS,
        query: q03::QueryBudget::default(),
    };
    let answer = execute_library(&catalog, &request, &url, options, cancel).await?;
    match answer {
        Ok(resolved_answer) => {
            let query = library_query(library, schema, subject, question)?;
            render::render_library_answer(&query, &resolved_answer, &request)
                .map_err(anyhow::Error::from)
        }
        Err(reason) => Ok(refused(reason)?),
    }
}

fn refused(reason: Reason) -> std::io::Result<(String, ExitCode)> {
    writeln!(
        std::io::stderr().lock(),
        "{}",
        render::refusal_message(reason)
    )?;
    Ok((String::new(), ExitCode::from(render::REFUSED)))
}

const CLI_READ_OPTIONS: NativeReadOptions = NativeReadOptions {
    max_connections: 1,
    acquire_timeout: Duration::from_secs(5),
    statement_timeout: Duration::from_secs(30),
    max_snapshot_age: Duration::from_secs(60),
};

pub(crate) struct LibraryExecutionOptions {
    pub(crate) read: NativeReadOptions,
    pub(crate) query: q03::QueryBudget,
}

pub(crate) async fn execute_library(
    catalog: &RuntimeCatalog<'_>,
    request: &LibraryRequest,
    url: &str,
    options: LibraryExecutionOptions,
    cancel: &CancellationToken,
) -> anyhow::Result<Result<LibraryAnswer, Reason>> {
    let LibraryExecutionOptions { read, query } = options;
    let plan = match dispatch::prepare_library_execution(catalog, request.subject)? {
        Ok(plan) => plan,
        Err(reason) => return Ok(Err(reason)),
    };
    let reader = match NativeReader::open(url, read).await {
        Ok(reader) => reader,
        Err(error) => {
            warn_database("open", &error);
            return Ok(Err(Reason::DbUnavailable));
        }
    };
    let read = read_capture(&reader, catalog, request, &plan, cancel).await;
    reader.close().await;
    let (contract, observed, resources) = match read? {
        Ok(resolved_read) => resolved_read,
        Err(reason) => return Ok(Err(reason)),
    };
    let capture = match capture::complete_capture(
        contract,
        &plan.registration,
        &plan.kind,
        observed,
        resources,
    ) {
        Ok(capture) => capture,
        Err(reason) => return Ok(Err(reason)),
    };
    Ok(library_run::run_library(
        &capture,
        request.subject,
        request.question,
        request.account.as_ref(),
        request.region.as_ref(),
        query,
        cancel,
    )
    .await)
}

type Read = (
    inventory_read::native::NativeReadContract,
    Vec<inventory_assessment::query::library::projection::CapturedScope>,
    Vec<(
        inventory_core::inventory::ResourceKey,
        inventory_core::record::Record,
    )>,
);

fn sql_error_category(sql: &sqlx::Error) -> &'static str {
    match sql {
        sqlx::Error::Tls(_) => "tls",
        sqlx::Error::PoolTimedOut => "timeout",
        sqlx::Error::Io(_) => "io",
        sqlx::Error::Database(db) => database_error_category(db.as_ref()),
        _ => "postgres",
    }
}

fn database_error_category(db: &dyn sqlx::error::DatabaseError) -> &'static str {
    match db.code() {
        Some(code) if code.starts_with("28") => "authentication",
        _ => "postgres",
    }
}

fn warn_database(stage: &str, error: &inventory_read::native::NativeReadError) {
    use inventory_read::native::NativeReadError;
    let category = match error {
        NativeReadError::Sql(sql) | NativeReadError::View(inventory_read::StoreError::Sql(sql)) => {
            sql_error_category(sql)
        }
        NativeReadError::Options
        | NativeReadError::Backend
        | NativeReadError::Filter
        | NativeReadError::PageBudget
        | NativeReadError::ResourceBudget
        | NativeReadError::SnapshotExpired
        | NativeReadError::Contract
        | NativeReadError::View(_) => "reader",
    };
    tracing::warn!(stage, category, "database read failed");
}

async fn read_capture(
    reader: &NativeReader,
    catalog: &RuntimeCatalog<'_>,
    request: &LibraryRequest,
    plan: &dispatch::LibraryExecutionPlan,
    cancel: &CancellationToken,
) -> anyhow::Result<Result<Read, Reason>> {
    let mut snapshot = match reader.snapshot().await {
        Ok(snapshot) => snapshot,
        Err(error) => {
            warn_database("snapshot", &error);
            return Ok(Err(Reason::DbUnavailable));
        }
    };
    let capture_result = cancel
        .run_until_cancelled(capture_snapshot(&mut snapshot, catalog, request, plan))
        .await;
    let finished = snapshot.finish().await;
    let result =
        capture_result.ok_or_else(|| anyhow::anyhow!(crate::signal_watcher::INTERRUPTED))?;
    if let Err(error) = finished {
        if matches!(result, Ok(Ok(_))) {
            return dispatch::classify_read_error(error);
        }
        warn_database("finish", &error);
    }
    result
}

async fn capture_snapshot(
    snapshot: &mut NativeSnapshot,
    catalog: &RuntimeCatalog<'_>,
    request: &LibraryRequest,
    plan: &dispatch::LibraryExecutionPlan,
) -> anyhow::Result<Result<Read, Reason>> {
    if !capture::catalog_matches(snapshot.contract(), catalog) {
        return Ok(Err(Reason::CatalogMismatch));
    }
    let rows = match plan.operations.as_deref() {
        None => Vec::new(),
        Some(operations) => match capture::read_scopes(
            snapshot,
            operations,
            request.account.as_ref(),
            request.region.as_ref(),
        )
        .await
        {
            Ok(Ok(rows)) => rows,
            Ok(Err(reason)) => return Ok(Err(reason)),
            Err(error) => return dispatch::classify_read_error(error),
        },
    };
    let observed = capture::captured_coverage(&rows, &plan.planned, &plan.kind);
    if let Some(reason) = capture::early_gate(&observed) {
        return Ok(Err(reason));
    }
    let resources = match capture::read_resources(
        snapshot,
        &plan.kind,
        request.account.as_ref(),
        request.region.as_ref(),
    )
    .await
    {
        Ok(Ok(resources)) => resources,
        Ok(Err(reason)) => return Ok(Err(reason)),
        Err(error) => return dispatch::classify_read_error(error),
    };
    let contract = snapshot.contract().clone();
    Ok(Ok((contract, observed, resources)))
}

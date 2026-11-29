use inventory_read::{ExportOptions, ExportSummary};
use serde::Serialize;

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Status {
    Running,
    Complete,
    Partial,
    Cancelled,
    Failed,
}

#[derive(Default, Serialize)]
pub(super) struct Phases {
    #[serde(flatten)]
    pub collection: super::super::CollectionTimings,
    pub durable_collection_elapsed_ms: Option<u64>,
    pub analyze_ms: u64,
    pub read_probe_ms: u64,
    pub time_until_sql_ready_ms: Option<u64>,
    pub export_ms: u64,
    /// Command-body time through pool cleanup, before final report publication.
    pub total_ms: u64,
}

#[derive(Serialize)]
pub(super) struct FileReceipt {
    pub file: String,
    pub bytes: u64,
    pub sha256: String,
}

#[derive(Serialize)]
pub(super) struct AccountCheck {
    pub account: String,
    pub readable: bool,
    pub sample_rows: usize,
    pub has_more: bool,
    pub contract: String,
    pub elapsed_ms: u64,
}

#[derive(Serialize)]
pub(super) struct AccountExport {
    pub account: String,
    pub file: String,
    #[serde(flatten)]
    pub summary: ExportSummary,
}

#[derive(Serialize)]
pub(super) struct E2eReport {
    pub version: u32,
    pub run_id: String,
    pub started_at_ms: u64,
    pub status: Status,
    pub failed_phase: Option<&'static str>,
    pub collection_complete: bool,
    pub sql_ready: bool,
    pub export_requested: bool,
    pub export_complete: bool,
    pub selected_accounts: usize,
    pub plan_fingerprint: Option<String>,
    pub catalog_digest: Option<String>,
    pub consistency: &'static str,
    pub timing_origin: &'static str,
    pub phases: Phases,
    pub analyzed_tables: Vec<&'static str>,
    pub export_options: ExportOptions,
    pub fleet_report: Option<FileReceipt>,
    pub account_checks: Vec<AccountCheck>,
    pub exports: Vec<AccountExport>,
}

impl E2eReport {
    pub(super) fn new(
        options: &crate::cli::FleetE2eArgs,
        prepared: &super::Prepared,
    ) -> anyhow::Result<Self> {
        Ok(Self {
            version: 1,
            run_id: uuid::Uuid::new_v4().to_string(),
            started_at_ms: super::unix_ms()?,
            status: Status::Running,
            failed_phase: Some("collection"),
            collection_complete: false,
            sql_ready: false,
            export_requested: !options.skip_export,
            export_complete: false,
            selected_accounts: 0,
            plan_fingerprint: None,
            catalog_digest: None,
            consistency: "Each account export is a separate repeatable-read snapshot of its latest committed inventory; partial scans preserve earlier observations. SQL readiness does not establish AWS coverage. Graph projection delivery is separate.",
            timing_origin: "fleet e2e command entry, before preflight; excludes process/argument/runtime startup; total_ms excludes final report publication",
            phases: Phases::default(),
            analyzed_tables: Vec::new(),
            export_options: prepared.export,
            fleet_report: None,
            account_checks: Vec::new(),
            exports: Vec::new(),
        })
    }
}

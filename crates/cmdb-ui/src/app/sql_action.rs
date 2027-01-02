use inventory_engine::sql::{
    Bounds, MAX_SQL_BYTES, ReaderUrl, SqlError, SqlResult, SqlValue, run_until_cancelled,
};
use makepad_widgets::{
    ButtonWidgetRefExt, Cx, LabelWidgetRefExt, LiveId, ViewWidgetRefExt, WidgetRef, ids,
};
use std::thread::JoinHandle;
use tokio::sync::oneshot;

const DISPLAY_ROWS: usize = 24;
const DISPLAY_COLUMNS: usize = 12;
const DISPLAY_BYTES: usize = 16_384;

#[derive(Debug)]
enum SqlFailure {
    Runtime,
    Cancelled,
    ReaderStopped,
    Engine(SqlError),
}

impl std::fmt::Display for SqlFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Runtime => f.write_str("Could not start the SQL reader runtime"),
            Self::Cancelled => f.write_str("Query cancelled"),
            Self::ReaderStopped => f.write_str("The SQL reader stopped without a result"),
            Self::Engine(error) => error.fmt(f),
        }
    }
}

#[derive(Default)]
pub(super) struct SqlAction {
    open: bool,
    status: String,
    output: String,
    cancel: Option<oneshot::Sender<()>>,
    task: Option<JoinHandle<Result<String, SqlFailure>>>,
}

impl SqlAction {
    pub(super) fn toggle(&mut self, cx: &mut Cx, ui: &WidgetRef) {
        self.open = !self.open;
        ui.view(cx, ids!(sql_panel)).set_visible(cx, self.open);
        ui.view(cx, ids!(table_pane)).set_visible(cx, !self.open);
        ui.button(cx, ids!(sql_toggle))
            .set_text(cx, if self.open { "Close SQL" } else { "SQL" });
        self.sync_toggle(cx, ui);
    }

    pub(super) fn sync_toggle(&self, cx: &mut Cx, ui: &WidgetRef) {
        ui.button(cx, ids!(sql_toggle))
            .set_visible(cx, self.open || !crate::data::deployed_only());
    }

    pub(super) fn start(&mut self, database: Option<&str>, sql: &str) {
        if self.task.is_some() {
            self.status = "A read is already running".to_owned();
            return;
        }
        let Some(present_database) = database else {
            self.status = "Configure an inventory database first".to_owned();
            self.output.clear();
            return;
        };
        if sql.trim().is_empty() {
            self.status = "Enter a read-only query".to_owned();
            self.output.clear();
            return;
        }
        if sql.len() > MAX_SQL_BYTES {
            self.status = "Query exceeds the 65,536-byte limit".to_owned();
            self.output.clear();
            return;
        }
        let (cancel, cancelled) = oneshot::channel();
        let owned_database = present_database.to_owned();
        let owned_sql = sql.to_owned();
        self.output.clear();
        match std::thread::Builder::new()
            .name("cmdb-inventory-sql".to_owned())
            .spawn(move || execute_query(&owned_database, &owned_sql, cancelled))
        {
            Ok(task) => {
                self.status = "Checking reader access and running query…".to_owned();
                self.cancel = Some(cancel);
                self.task = Some(task);
            }
            Err(_) => self.status = "Could not start the SQL reader".to_owned(),
        }
    }

    pub(super) fn is_open(&self) -> bool {
        self.open
    }
    #[cfg(test)]
    pub(super) fn is_idle(&self) -> bool {
        self.task.is_none()
    }

    pub(super) fn sync(&self, cx: &mut Cx, ui: &WidgetRef) {
        sync_sql_labels(cx, ui, &self.status, &self.output);
    }

    pub(super) fn invalidate(&mut self) {
        self.cancel = None;
        if self.task.is_some() || !self.output.is_empty() {
            self.status = "Database changed · previous query discarded".to_owned();
        } else {
            self.status.clear();
        }
        self.output.clear();
    }

    pub(super) fn shutdown(&mut self) {
        self.invalidate();
        if let Some(task) = self.task.take()
            && task.join().is_err()
        {
            tracing::warn!("SQL reader failed during shutdown");
        }
    }

    pub(super) fn drain(&mut self, cx: &mut Cx, ui: &WidgetRef) {
        let Some(task) = self.task.take_if(|task| task.is_finished()) else {
            return;
        };
        let result = task.join();
        if self.cancel.take().is_none() {
            return;
        }
        let outcome = match result {
            Ok(outcome) => outcome,
            Err(_) => Err(SqlFailure::ReaderStopped),
        };
        match outcome {
            Ok(output) => {
                self.status = "Read complete · results are read-only".to_owned();
                self.output = output;
            }
            Err(error) => {
                self.status = error.to_string();
                self.output.clear();
            }
        }
        sync_sql_labels(cx, ui, &self.status, &self.output);
    }
}

fn execute_query(
    database: &str,
    sql: &str,
    mut cancelled: oneshot::Receiver<()>,
) -> Result<String, SqlFailure> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| SqlFailure::Runtime)?;
    runtime.block_on(async {
        let reader = tokio::select! {
            biased;
            _ = &mut cancelled => return Err(SqlFailure::Cancelled),
            result = ReaderUrl::establish(database) => result.map_err(SqlFailure::Engine)?,
        };
        let result = run_until_cancelled(&reader, sql, Bounds::default(), async {
            cancelled.await.unwrap_or_default();
        })
        .await;
        reader.drain_cleanup().await;
        result
            .map(|rows| format_result(&rows))
            .map_err(SqlFailure::Engine)
    })
}

fn sync_sql_labels(cx: &mut Cx, ui: &WidgetRef, status: &str, output: &str) {
    ui.label(cx, ids!(sql_status)).set_text(cx, status);
    ui.label(cx, ids!(sql_results)).set_text(cx, output);
}

fn format_result(result: &SqlResult) -> String {
    if result.rows.is_empty() {
        return "No rows returned".to_owned();
    }
    let header = result
        .columns
        .iter()
        .take(DISPLAY_COLUMNS)
        .map(|column| bounded_text(column, 128))
        .collect::<Vec<_>>()
        .join(" | ");
    let noun = |count: usize, one: &'static str, many: &'static str| {
        if count == 1 { one } else { many }
    };
    let (rows, columns) = (result.rows.len(), result.columns.len());
    let summary = format!(
        "{rows} {} · {columns} {} · showing at most {DISPLAY_ROWS} rows and {DISPLAY_COLUMNS} columns",
        noun(rows, "row", "rows"),
        noun(columns, "column", "columns"),
    );
    let mut output = result
        .rows
        .iter()
        .take(DISPLAY_ROWS)
        .map(|row| {
            row.iter()
                .take(DISPLAY_COLUMNS)
                .map(display_value)
                .collect::<Vec<_>>()
                .join(" | ")
        })
        .fold(format!("{summary}\n{header}"), |mut output, row| {
            output.push('\n');
            output.push_str(&row);
            output
        });
    if output.len() > DISPLAY_BYTES {
        const PREFIX_BYTES: usize = DISPLAY_BYTES - '…'.len_utf8();
        let end = output.floor_char_boundary(PREFIX_BYTES);
        output.truncate(end);
        output.push('…');
    }
    output
}

fn display_value(value: &SqlValue) -> String {
    match value {
        SqlValue::Null => "NULL".to_owned(),
        SqlValue::Bool(bool_value) => bool_value.to_string(),
        SqlValue::Int(int_value) => int_value.to_string(),
        SqlValue::Real(real_value) => real_value.to_string(),
        SqlValue::Text(json_value) | SqlValue::Json(json_value) => bounded_text(json_value, 128),
        SqlValue::Bytes(bytes_value) => format!("<{} bytes>", bytes_value.len()),
        SqlValue::Timestamp { seconds, micros } => display_timestamp(*seconds, *micros),
    }
}

fn display_timestamp(seconds: i64, micros: u32) -> String {
    if seconds < 0 && micros > 0 {
        let whole = seconds.saturating_add(1).unsigned_abs();
        let fraction = 1_000_000_u32.saturating_sub(micros);
        format!("-{whole}.{fraction:06}")
    } else {
        format!("{seconds}.{micros:06}")
    }
}

fn bounded_text(value: &str, characters: usize) -> String {
    let mut chars = value.chars();
    let mut text = chars
        .by_ref()
        .take(characters)
        .map(|ch| match ch {
            '\n' => '␊',
            '\r' => '␍',
            '\t' => '␉',
            _ => ch,
        })
        .collect::<String>();
    if chars.next().is_some() {
        text.push('…');
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn multiline_cells_and_headers_stay_on_one_line_per_result() {
        let result = SqlResult {
            columns: vec!["first\nsecond".to_owned()],
            rows: vec![
                vec![SqlValue::Text("a\r\nb\tc".to_owned())],
                vec![SqlValue::Json("[\n]".to_owned())],
            ],
        };
        assert_eq!(
            format_result(&result).lines().skip(1).collect::<Vec<_>>(),
            ["first␊second", "a␍␊b␉c", "[␊]"]
        );
        assert_eq!(bounded_text("製\n品", 2), "製␊…");
    }

    #[test]
    fn given_timestamps_before_the_epoch_when_displayed_then_the_fraction_counts_towards_zero() {
        let shown = |seconds, micros| display_value(&SqlValue::Timestamp { seconds, micros });
        assert_eq!(shown(1, 500_000), "1.500000");
        assert_eq!(shown(-1, 0), "-1.000000");
        assert_eq!(shown(-1, 500_000), "-0.500000");
        assert_eq!(shown(-2, 250_000), "-1.750000");
        assert_eq!(shown(i64::MIN, 1), "-9223372036854775807.999999");
    }

    #[test]
    fn given_one_row_and_one_column_when_summarised_then_the_nouns_are_singular() {
        let one = SqlResult {
            columns: vec!["a".to_owned()],
            rows: vec![vec![SqlValue::Int(1)]],
        };
        let text = format_result(&one);
        assert!(text.starts_with("1 row · 1 column · "), "{text}");
        let two = SqlResult {
            columns: vec!["a".to_owned(), "b".to_owned()],
            rows: vec![
                vec![SqlValue::Int(1), SqlValue::Int(2)],
                vec![SqlValue::Int(3), SqlValue::Int(4)],
            ],
        };
        let next_text = format_result(&two);
        assert!(
            next_text.starts_with("2 rows · 2 columns · "),
            "{next_text}"
        );
    }
}

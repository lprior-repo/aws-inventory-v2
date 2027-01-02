use super::{InvestigationRecord, PanelState};

pub(super) fn state_message(state: PanelState, error: &str) -> &str {
    match state {
        PanelState::Empty => "Select a resource from the inventory or graph.",
        PanelState::Loading => "Loading the resource record from PostgreSQL…",
        PanelState::Ready => "",
        PanelState::Missing => "The resource no longer exists in the current snapshot.",
        PanelState::Oversized => {
            "Identity, lifecycle and size are available; record value exceeds the 256 KiB detail limit."
        }
        PanelState::Failed => error,
    }
}

pub(super) fn identity_string(record: &InvestigationRecord) -> String {
    format!(
        "{} / {} / {} / {}",
        record.account, record.region, record.kind, record.id
    )
}

pub(super) fn same_identity(left: &InvestigationRecord, right: &InvestigationRecord) -> bool {
    left.account == right.account
        && left.region == right.region
        && left.kind == right.kind
        && left.id == right.id
}

pub(super) fn format_utc(milliseconds: i64) -> String {
    let nanos = i128::from(milliseconds).saturating_mul(1_000_000);
    time::OffsetDateTime::from_unix_timestamp_nanos(nanos)
        .ok()
        .and_then(|time| {
            time.format(&time::format_description::well_known::Rfc3339)
                .ok()
        })
        .unwrap_or_else(|| format!("{milliseconds} ms"))
}

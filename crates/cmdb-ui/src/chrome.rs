use makepad_widgets::*;

use crate::data::{Facet, Filter, Row};
use crate::table::ResourceTable;

type WidgetPath = &'static [LiveId];

pub(crate) struct FacetControls {
    pub facet: Facet,
    pub input: WidgetPath,
    pub chips: &'static [(WidgetPath, WidgetPath)],
}

pub(crate) const FACET_CONTROLS: [FacetControls; 3] = [
    FacetControls {
        facet: Facet::Account,
        input: ids!(account_filter_input),
        chips: &[
            (ids!(prod_button), ids!(prod_mark)),
            (ids!(staging_button), ids!(staging_mark)),
            (ids!(sandbox_button), ids!(sandbox_mark)),
        ],
    },
    FacetControls {
        facet: Facet::Region,
        input: ids!(region_filter_input),
        chips: &[
            (ids!(useast_button), ids!(useast_mark)),
            (ids!(euwest_button), ids!(euwest_mark)),
        ],
    },
    FacetControls {
        facet: Facet::Kind,
        input: ids!(kind_filter_input),
        chips: &[
            (ids!(ec2_button), ids!(ec2_mark)),
            (ids!(s3_button), ids!(s3_mark)),
            (ids!(rds_button), ids!(rds_mark)),
            (ids!(lambda_button), ids!(lambda_mark)),
        ],
    },
];

impl FacetControls {
    pub fn value<'a>(&self, filter: &'a Filter) -> Option<&'a str> {
        match self.facet {
            Facet::Account => filter.account.as_deref(),
            Facet::Region => filter.region.as_deref(),
            Facet::Kind => filter.kind.as_deref(),
        }
    }

    pub fn value_mut<'a>(&self, filter: &'a mut Filter) -> &'a mut Option<String> {
        match self.facet {
            Facet::Account => &mut filter.account,
            Facet::Region => &mut filter.region,
            Facet::Kind => &mut filter.kind,
        }
    }
}

struct ChromeState {
    summary: String,
    status: String,
    visible_len: usize,
    filter: Filter,
    selected: Option<Row>,
    options: [Vec<String>; FACET_CONTROLS.len()],
}

fn read_state(ui: &WidgetRef, cx: &mut Cx) -> Option<ChromeState> {
    let table_widget = ui.widget(cx, ids!(table));
    let table = table_widget.borrow::<ResourceTable>()?;
    Some(ChromeState {
        summary: table.summary(),
        status: table.status_line(),
        visible_len: table.visible_len(),
        filter: table.filter(),
        selected: table.selected_row(),
        options: FACET_CONTROLS.map(|controls| table.options(controls.facet)),
    })
}

pub(crate) fn sync_chrome(ui: &WidgetRef, cx: &mut Cx) {
    let Some(state) = read_state(ui, cx) else {
        return;
    };
    write_summary(ui, cx, &state);
    for (controls, options) in FACET_CONTROLS.iter().zip(&state.options) {
        let active = controls.value(&state.filter);
        for (index, &(button, mark)) in controls.chips.iter().enumerate() {
            write_chip(
                ui.widget(cx, button),
                ui.widget(cx, mark),
                cx,
                options.get(index),
                active,
            );
        }
    }
    write_details(ui, cx, state.selected);
    script_eval!(cx, { mod.state.visible_count = #(state.visible_len) });
}

fn write_summary(ui: &WidgetRef, cx: &mut Cx, state: &ChromeState) {
    ui.label(cx, ids!(summary)).set_text(cx, &state.summary);
    ui.label(cx, ids!(table_status)).set_text(cx, &state.status);
    ui.label(cx, ids!(all_mark))
        .set_visible(cx, state.filter == Filter::default());
    [
        ids!(ec2_count),
        ids!(s3_count),
        ids!(rds_count),
        ids!(lambda_count),
    ]
    .iter()
    .for_each(|id| ui.label(cx, *id).set_visible(cx, false));
}

fn write_chip(
    button: WidgetRef,
    mark: WidgetRef,
    cx: &mut Cx,
    value: Option<&String>,
    active: Option<&str>,
) {
    match value {
        Some(value) => {
            button.set_text(cx, value);
            button.set_visible(cx, true);
            mark.set_visible(cx, active == Some(value));
        }
        None => {
            button.set_visible(cx, false);
            mark.set_visible(cx, false);
        }
    }
}

fn write_details(ui: &WidgetRef, cx: &mut Cx, selected: Option<Row>) {
    match selected {
        Some(row) => show_details(ui, cx, row),
        None => hide_details(ui, cx),
    }
}

fn show_details(ui: &WidgetRef, cx: &mut Cx, row: Row) {
    ui.view(cx, ids!(detail_body)).set_visible(cx, true);
    ui.label(cx, ids!(detail_empty)).set_visible(cx, false);
    let detail = ui.widget(cx, ids!(detail_body));
    detail.label(cx, ids!(detail_name)).set_text(cx, &row.name);
    detail
        .label(cx, ids!(detail_account))
        .set_text(cx, &row.account);
    detail
        .label(cx, ids!(detail_region))
        .set_text(cx, &row.region);
    detail.label(cx, ids!(detail_kind)).set_text(cx, &row.kind);
    detail.label(cx, ids!(detail_id)).set_text(cx, &row.id);
    let record = row.record_bytes.map_or_else(
        || "Graph neighbor · record not loaded".to_owned(),
        |bytes| format!("{bytes} bytes"),
    );
    let hash = row.content_hash.as_deref().map_or_else(
        || "not loaded".to_owned(),
        |value| format!("BLAKE3 {value}"),
    );
    detail.label(cx, ids!(detail_record)).set_text(cx, &record);
    detail.label(cx, ids!(detail_hash)).set_text(cx, &hash);
    ui.label(cx, ids!(detail_tags))
        .set_text(cx, &tag_summary(&row));
}

fn hide_details(ui: &WidgetRef, cx: &mut Cx) {
    ui.view(cx, ids!(detail_body)).set_visible(cx, false);
    ui.label(cx, ids!(detail_empty)).set_visible(cx, true);
    ui.label(cx, ids!(detail_tags)).set_text(cx, "");
}

fn tag_summary(row: &Row) -> String {
    use std::fmt::Write;

    if row.record_bytes.is_none() {
        return "Tags not loaded from PostgreSQL".to_owned();
    }
    let mut text = tag_observation_summary(row);
    if row.tags.is_empty() && !row.tags_truncated {
        text.push_str("\nNo known persisted tag associations");
        return text;
    }
    text.push('\n');
    let result = row
        .tags
        .iter()
        .take(8)
        .try_for_each(|tag| writeln!(&mut text, "{:?} = {:?}", tag.key, tag.value));
    if let Err(error) = result {
        return format!("Tag display unavailable · {error}");
    }
    let remaining = row.tags.len().saturating_sub(8);
    if remaining > 0 {
        text.push_str(&format!("… {remaining} more tags\n"));
    }
    if row.tags_truncated {
        text.push_str("Tag list truncated by read limit\n");
    }
    text
}

fn tag_observation_summary(row: &Row) -> String {
    let Some(observation) = row.tag_observation else {
        return "Observation completeness unknown".to_owned();
    };
    let coverage = match observation.coverage {
        cmdb_view::TagCoverage::Complete => "Complete tag observation",
        cmdb_view::TagCoverage::Partial => "Partial observation · retained known tags",
        cmdb_view::TagCoverage::Failed => "Failed observation · retained known tags",
        cmdb_view::TagCoverage::Unobserved => "Not observed · retained known tags",
    };
    let mut text = format!("{coverage} · at {} ms UTC", observation.observed_at_ms);
    if observation.coverage != cmdb_view::TagCoverage::Complete
        && let Some(last_complete) = observation.last_complete_at_ms
    {
        text.push_str(&format!("\nLast complete at {last_complete} ms UTC"));
    }
    text
}

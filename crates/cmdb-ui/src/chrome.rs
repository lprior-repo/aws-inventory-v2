use makepad_widgets::{
    ButtonRef, ButtonWidgetRefExt, Cx, LabelWidgetRefExt, LiveId, ScriptApply, ScriptMod,
    ViewWidgetRefExt, WidgetRef, ids, script_apply_eval, script_eval,
};

use crate::data::{Counts, Facet, Filter, Row};
use crate::table::{ChangedWithin, ResourceTable, now_ms, relative_age};

type WidgetPath = &'static [LiveId];

pub(crate) struct FacetControls {
    pub facet: Facet,
    pub browse: WidgetPath,
    pub heading: (WidgetPath, &'static str),
    pub input: WidgetPath,
    pub chips: &'static [(WidgetPath, WidgetPath, WidgetPath)],
}

pub(crate) const FACET_CONTROLS: [FacetControls; 3] = [
    FacetControls {
        facet: Facet::Account,
        browse: ids!(account_browse),
        heading: (ids!(account_heading), "ACCOUNTS"),
        input: ids!(account_filter_input),
        chips: &[
            (
                ids!(prod_button),
                ids!(prod_mark),
                ids!(account_option_0_row),
            ),
            (
                ids!(staging_button),
                ids!(staging_mark),
                ids!(account_option_1_row),
            ),
            (
                ids!(sandbox_button),
                ids!(sandbox_mark),
                ids!(account_option_2_row),
            ),
        ],
    },
    FacetControls {
        facet: Facet::Region,
        browse: ids!(region_browse),
        heading: (ids!(region_heading), "REGIONS"),
        input: ids!(region_filter_input),
        chips: &[
            (
                ids!(useast_button),
                ids!(useast_mark),
                ids!(region_option_0_row),
            ),
            (
                ids!(euwest_button),
                ids!(euwest_mark),
                ids!(region_option_1_row),
            ),
        ],
    },
    FacetControls {
        facet: Facet::Kind,
        browse: ids!(kind_browse),
        heading: (ids!(kind_heading), "TYPES"),
        input: ids!(kind_filter_input),
        chips: &[
            (ids!(ec2_button), ids!(ec2_mark), ids!(kind_option_0_row)),
            (ids!(s3_button), ids!(s3_mark), ids!(kind_option_1_row)),
            (ids!(rds_button), ids!(rds_mark), ids!(kind_option_2_row)),
            (
                ids!(lambda_button),
                ids!(lambda_mark),
                ids!(kind_option_3_row),
            ),
        ],
    },
];

pub(crate) const CHANGED_CHIPS: [(WidgetPath, WidgetPath, ChangedWithin); 4] = [
    (
        ids!(changed_any),
        ids!(changed_any_mark),
        ChangedWithin::Any,
    ),
    (
        ids!(changed_24h),
        ids!(changed_24h_mark),
        ChangedWithin::Day,
    ),
    (ids!(changed_7d), ids!(changed_7d_mark), ChangedWithin::Week),
    (
        ids!(changed_30d),
        ids!(changed_30d_mark),
        ChangedWithin::Month,
    ),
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

type RecordClassControls = (
    &'static [LiveId],
    &'static [LiveId],
    Option<&'static [LiveId]>,
    crate::data::RecordClass,
);

pub(crate) const RECORD_CLASSES: [RecordClassControls; 5] = [
    (
        ids!(class_normal),
        ids!(class_normal_mark),
        Some(ids!(overview_normal)),
        crate::data::RecordClass::WithoutBenchmarks,
    ),
    (
        ids!(class_all),
        ids!(class_all_mark),
        None,
        crate::data::RecordClass::All,
    ),
    (
        ids!(class_deployed),
        ids!(class_deployed_mark),
        Some(ids!(overview_deployed)),
        crate::data::RecordClass::Deployed,
    ),
    (
        ids!(class_excluded),
        ids!(class_excluded_mark),
        Some(ids!(overview_excluded)),
        crate::data::RecordClass::Excluded,
    ),
    (
        ids!(class_unknown),
        ids!(class_unknown_mark),
        Some(ids!(overview_unknown)),
        crate::data::RecordClass::Unknown,
    ),
];

struct ChromeState {
    counts: Option<Counts>,
    summary: String,
    status: String,
    visible_len: usize,
    filter: Filter,
    selected: Option<Row>,
    changed: ChangedWithin,
    facets: [FacetRows; FACET_CONTROLS.len()],
}

struct FacetRows {
    total: usize,
    shown: Vec<(String, Option<u64>)>,
}

struct FacetContext<'a> {
    controls: &'a FacetControls,
    active: Option<&'a str>,
}

fn read_state(ui: &WidgetRef, cx: &mut Cx) -> Option<ChromeState> {
    let table_widget = ui.widget(cx, ids!(table));
    let table = table_widget.borrow::<ResourceTable>()?;
    let filter = table.filter();
    ui.button(cx, ids!(open_resource_graph))
        .set_enabled(cx, table.can_drill() && table.selected_key().is_some());
    let facets = FACET_CONTROLS.map(|controls| read_facet_rows(&table, &controls, &filter));
    Some(ChromeState {
        counts: table.counts(),
        summary: table.summary(),
        status: table.status_line(),
        visible_len: table.visible_len(),
        filter,
        selected: table.selected_row(),
        changed: table.changed_within(),
        facets,
    })
}

fn read_facet_rows(table: &ResourceTable, controls: &FacetControls, filter: &Filter) -> FacetRows {
    let active = controls.value(filter);
    let show_counts = table.can_drill() && !table.more_pending() && active.is_none();
    let options = table.options(controls.facet);
    let total = options.len();
    let shown = displayed_options(options, controls.chips.len(), active)
        .into_iter()
        .map(|value| {
            let count = show_counts
                .then(|| table.facet_count(controls.facet, &value))
                .flatten();
            (value, count)
        })
        .collect();
    FacetRows { total, shown }
}

pub(crate) fn sync_chrome(ui: &WidgetRef, cx: &mut Cx, expanded_tags: Option<&str>) {
    let Some(state) = read_state(ui, cx) else {
        return;
    };
    write_summary(ui, cx, &state);
    for (controls, rows) in FACET_CONTROLS.iter().zip(&state.facets) {
        sync_facet(ui, cx, controls, &state.filter, rows);
    }
    for &(button, mark, window) in &CHANGED_CHIPS {
        set_chip_selection(
            ui.widget(cx, button),
            ui.widget(cx, mark),
            cx,
            state.changed == window,
        );
    }
    write_details(ui, cx, state.selected, expanded_tags);
    script_eval!(cx, { mod.state.visible_count = #(state.visible_len) });
}

fn displayed_options(mut options: Vec<String>, slots: usize, active: Option<&str>) -> Vec<String> {
    let promoted = active.and_then(|inner_active| {
        options
            .iter()
            .position(|option| option == inner_active)
            .filter(|&index| index >= slots)
    });
    match (promoted, slots.checked_sub(1)) {
        (Some(index), Some(kept)) => {
            let value = options.swap_remove(index);
            options.truncate(kept);
            options.push(value);
        }
        _ => options.truncate(slots),
    }
    options
}

fn sync_facet(
    ui: &WidgetRef,
    cx: &mut Cx,
    controls: &FacetControls,
    filter: &Filter,
    rows: &FacetRows,
) {
    let FacetRows { total, shown } = rows;
    let (heading, title) = controls.heading;
    ui.label(cx, heading).set_text(cx, title);
    let browse = ui.button(cx, controls.browse);
    browse.set_visible(cx, *total > shown.len());
    if *total > shown.len() {
        browse.set_text(cx, &format!("All {total} ›"));
    }
    let context = FacetContext {
        controls,
        active: controls.value(filter),
    };
    for (index, chip) in controls.chips.iter().enumerate() {
        sync_facet_chip(ui, cx, &context, chip, shown.get(index));
    }
}

fn sync_facet_chip(
    ui: &WidgetRef,
    cx: &mut Cx,
    context: &FacetContext,
    chip: &(WidgetPath, WidgetPath, WidgetPath),
    option: Option<&(String, Option<u64>)>,
) {
    let (button, mark, row) = *chip;
    let inner_row = ui.widget(cx, row);
    inner_row.set_visible(cx, option.is_some());
    let inner_button = ui.widget(cx, button);
    inner_button.set_visible(cx, option.is_some());
    let Some(option) = option else {
        set_chip_selection(inner_button, ui.widget(cx, mark), cx, false);
        return;
    };
    let (value, _) = option;
    sync_facet_option(cx, context.controls, &inner_row, &inner_button, option);
    let selected = context.active == Some(value.as_str());
    set_chip_selection(inner_button, ui.widget(cx, mark), cx, selected);
}

fn sync_facet_option(
    cx: &mut Cx,
    controls: &FacetControls,
    inner_row: &WidgetRef,
    inner_button: &WidgetRef,
    option: &(String, Option<u64>),
) {
    let (value, count) = option;
    let count_button = inner_row.button(cx, ids!(facet_count));
    count_button.set_visible(cx, count.is_some());
    if let Some(present_count) = count {
        count_button.set_text(cx, &cmdb_ui::naming::grouped(*present_count));
    }
    set_facet_label(cx, controls, inner_button, value);
}

fn set_facet_label(cx: &mut Cx, controls: &FacetControls, inner_button: &WidgetRef, value: &str) {
    if controls.facet == Facet::Kind {
        let mut name = String::new();
        cmdb_ui::naming::write_friendly_kind(value, &mut name);
        inner_button.set_text(cx, &name);
    } else {
        inner_button.set_text(cx, value);
    }
}

fn record_class_selection(
    class: crate::data::RecordClass,
    selected: crate::data::RecordClass,
) -> (bool, String) {
    let active = class == selected;
    let label = if active {
        format!("✓ {}", class.label())
    } else {
        class.label().to_owned()
    };
    (active, label)
}

fn sync_class_chip(
    ui: &WidgetRef,
    cx: &mut Cx,
    selected: crate::data::RecordClass,
    restricted: bool,
    controls: &RecordClassControls,
) {
    let (button, mark, overview, class) = *controls;
    let (active, label) = record_class_selection(class, selected);
    set_chip_selection(ui.widget(cx, button), ui.widget(cx, mark), cx, active);
    let Some(present_overview) = overview else {
        return;
    };
    let control = ui.widget(cx, present_overview);
    // Overview owns Unclassified visibility from the snapshot totals.
    if class != crate::data::RecordClass::Unknown {
        control.set_visible(cx, !restricted || class.is_deployment_scope());
    }
    control.set_text(cx, &label);
}

fn write_summary(ui: &WidgetRef, cx: &mut Cx, state: &ChromeState) {
    ui.label(cx, ids!(summary)).set_text(cx, &state.summary);
    ui.label(cx, ids!(table_status)).set_text(cx, &state.status);
    let tags: Vec<_> = state
        .filter
        .tags()
        .map(crate::overview::tag_label)
        .collect();
    ui.view(cx, ids!(active_tags_bar))
        .set_visible(cx, !tags.is_empty());
    if !tags.is_empty() {
        ui.label(cx, ids!(active_tags_label))
            .set_text(cx, &tags.join("  ·  "));
        ui.button(cx, ids!(remove_last_tag))
            .set_visible(cx, tags.len() > 1);
    }
    ui.view(cx, ids!(account_head)).set_visible(
        cx,
        state
            .counts
            .as_ref()
            .is_some_and(|counts| counts.accounts > 1),
    );
    let unfiltered = state.filter == Filter::initial() && state.changed == ChangedWithin::Any;
    let restricted = crate::data::deployed_only();
    for row in [
        ids!(class_all_row),
        ids!(class_unknown_row),
        ids!(class_excluded_row),
        ids!(class_deployed_row),
        ids!(class_normal_row),
        ids!(class_heading),
    ] {
        ui.widget(cx, row).set_visible(cx, !restricted);
    }
    for controls in &RECORD_CLASSES {
        sync_class_chip(ui, cx, state.filter.class, restricted, controls);
    }
    ui.label(cx, ids!(detail_heading)).set_text(
        cx,
        if state.filter.class.is_deployment_scope() {
            "RESOURCE"
        } else {
            "RECORD"
        },
    );
    ui.label(cx, ids!(overview_class))
        .set_text(cx, &state.filter.class.label().to_ascii_uppercase());
    ui.widget(cx, ids!(all_button)).set_visible(cx, !unfiltered);
}

pub(crate) fn chip_value(
    table: &ResourceTable,
    controls: &FacetControls,
    index: usize,
) -> Option<String> {
    let filter = table.filter();
    displayed_options(
        table.options(controls.facet),
        controls.chips.len(),
        controls.value(&filter),
    )
    .into_iter()
    .nth(index)
}

pub(crate) fn style_scope_chip(cx: &mut Cx, mut chip: ButtonRef, active: bool) {
    if active {
        script_apply_eval!(cx, chip, {
            draw_bg +: {
                color: mod.tokens.surface_selected, color_hover: mod.tokens.surface_selected,
                color_focus: mod.tokens.surface_selected,
                border_color: mod.tokens.selection, border_color_hover: mod.tokens.selection,
                border_color_focus: mod.tokens.selection
            }
            draw_text +: {color: mod.tokens.text_strong, color_focus: mod.tokens.text_strong}
        });
    } else {
        script_apply_eval!(cx, chip, {
            draw_bg +: {
                color: mod.tokens.surface, color_hover: mod.tokens.surface_raised,
                color_focus: mod.tokens.surface,
                border_color: mod.tokens.border_subtle, border_color_hover: mod.tokens.border_strong,
                border_color_focus: mod.tokens.border_subtle
            }
            draw_text +: {color: mod.tokens.text_secondary, color_focus: mod.tokens.text_secondary}
        });
    }
}

fn set_chip_selection(mut button: WidgetRef, mark: WidgetRef, cx: &mut Cx, selected: bool) {
    if mark.visible() == selected {
        return;
    }
    mark.set_visible(cx, selected);
    if selected {
        script_apply_eval!(cx, button, {
            draw_text +: { color: #ebfffb }
            draw_bg +: { color: #133e48 color_focus: #133e48 border_color: #26505a }
        });
    } else {
        script_apply_eval!(cx, button, {
            draw_text +: { color: #c6d6e0 }
            draw_bg +: { color: #0c1c29 color_focus: #0d2431 border_color: #0c1c29 }
        });
    }
}

pub(crate) fn write_details(
    ui: &WidgetRef,
    cx: &mut Cx,
    selected: Option<Row>,
    expanded_tags: Option<&str>,
) {
    let inner_selected = if ui.view(cx, ids!(estate_pane)).visible() {
        let canvas = ui.widget(cx, ids!(estate_canvas));
        let map = canvas.borrow::<crate::dag::estate::EstateMap>();
        selected
            .filter(|row| map.as_deref().and_then(|m| m.selected_key()) == Some(row.key.as_str()))
    } else {
        selected
    };
    ui.widget(cx, ids!(inspect_configuration))
        .set_visible(cx, inner_selected.is_some());
    match inner_selected {
        Some(row) => {
            let expanded = expanded_tags == Some(row.key.as_str());
            show_details(ui, cx, row, expanded);
        }
        None => hide_details(ui, cx),
    }
}

fn show_details(ui: &WidgetRef, cx: &mut Cx, row: Row, expanded: bool) {
    ui.view(cx, ids!(detail_body)).set_visible(cx, true);
    ui.label(cx, ids!(detail_empty)).set_visible(cx, false);
    let detail = ui.widget(cx, ids!(detail_body));
    detail
        .label(cx, ids!(detail_name))
        .set_text(cx, &cmdb_ui::naming::short_name(&row.name, &row.id));
    detail
        .button(cx, ids!(detail_account))
        .set_text(cx, &row.account);
    detail
        .button(cx, ids!(detail_region))
        .set_text(cx, &row.region);
    let mut kind = String::new();
    cmdb_ui::naming::write_friendly_kind(&row.kind, &mut kind);
    detail.button(cx, ids!(detail_kind)).set_text(cx, &kind);
    detail.label(cx, ids!(detail_id)).set_text(cx, &row.id);
    let record = row.record_bytes.map_or_else(
        || "not loaded".to_owned(),
        |bytes| {
            let unit = if bytes == 1 { "byte" } else { "bytes" };
            format!("{bytes} {unit}")
        },
    );
    let hash = row.content_hash.as_deref().map_or_else(
        || "not loaded".to_owned(),
        |value| format!("BLAKE3 {value}"),
    );
    detail.label(cx, ids!(detail_record)).set_text(cx, &record);
    detail.label(cx, ids!(detail_first_seen)).set_text(
        cx,
        &row.first_seen_ms
            .map_or_else(|| "not recorded".to_owned(), format_utc_minute),
    );
    detail
        .label(cx, ids!(detail_last_changed))
        .set_text(cx, &last_changed_text(row.last_changed_ms, now_ms()));
    detail.label(cx, ids!(detail_hash)).set_text(cx, &hash);
    ui.label(cx, ids!(detail_tags))
        .set_text(cx, &tag_summary(&row, expanded));
    let toggle = ui.button(cx, ids!(detail_all_tags));
    toggle.set_visible(cx, row.tags.len() > 8);
    toggle.set_text(
        cx,
        if expanded {
            "Show fewer tags"
        } else {
            "Show all tags"
        },
    );
}

fn last_changed_text(last_changed_ms: Option<i64>, now_ms: i64) -> String {
    match last_changed_ms {
        Some(changed) => format!(
            "{} · {}",
            format_utc_minute(changed),
            relative_age(now_ms, changed)
        ),
        None => "not recorded".to_owned(),
    }
}

fn format_utc_minute(milliseconds: i64) -> String {
    let nanoseconds = i128::from(milliseconds).saturating_mul(1_000_000);
    let Ok(datetime) = time::OffsetDateTime::from_unix_timestamp_nanos(nanoseconds) else {
        return format_utc_millis(milliseconds);
    };
    let month = datetime.month().to_string();
    format!(
        "{} {} {}, {:02}:{:02} UTC",
        datetime.day(),
        month.get(..3).unwrap_or(&month),
        datetime.year(),
        datetime.hour(),
        datetime.minute()
    )
}

pub(crate) fn format_utc_millis(milliseconds: i64) -> String {
    let nanoseconds = i128::from(milliseconds).saturating_mul(1_000_000);
    let Ok(datetime) = time::OffsetDateTime::from_unix_timestamp_nanos(nanoseconds) else {
        return format!("{milliseconds} ms since Unix epoch");
    };
    let Ok(text) = datetime.format(&time::format_description::well_known::Rfc3339) else {
        return format!("{milliseconds} ms since Unix epoch");
    };
    text
}

fn hide_details(ui: &WidgetRef, cx: &mut Cx) {
    ui.view(cx, ids!(detail_body)).set_visible(cx, false);
    ui.label(cx, ids!(detail_empty)).set_visible(cx, true);
    ui.label(cx, ids!(detail_tags)).set_text(cx, "");
    ui.widget(cx, ids!(detail_all_tags)).set_visible(cx, false);
}

fn tag_summary(row: &Row, expanded: bool) -> String {
    if row.record_bytes.is_none() {
        return "Tags not loaded".to_owned();
    }
    let note = tag_observation_note(row);
    if row.tags.is_empty() && !row.tags_truncated {
        return note.unwrap_or_else(|| "No tags".to_owned());
    }
    let mut text = note.unwrap_or_default();
    if !text.is_empty() {
        text.push('\n');
    }
    let limit = if expanded { row.tags.len() } else { 8 };
    for tag in row.tags.iter().take(limit) {
        push_visible(&mut text, &tag.key);
        text.push_str(" = ");
        if tag.value.is_empty() {
            text.push_str("(empty)");
        } else {
            push_visible(&mut text, &tag.value);
        }
        text.push('\n');
    }
    let remaining = row.tags.len().saturating_sub(limit);
    if remaining > 0 {
        let noun = if remaining == 1 { "tag" } else { "tags" };
        text.push_str(&format!("… {remaining} more {noun}\n"));
    }
    if row.tags_truncated {
        text.push_str("More tags exist than can be shown\n");
    }
    text
}

fn push_visible(text: &mut String, value: &str) {
    for character in value.chars() {
        if character.is_control() {
            text.extend(character.escape_default());
        } else {
            text.push(character);
        }
    }
}

fn tag_observation_note(row: &Row) -> Option<String> {
    let Some(observation) = row.tag_observation.as_ref() else {
        return Some(
            if row.tags.is_empty() {
                "Tags not collected"
            } else {
                "Some tags may be missing"
            }
            .to_owned(),
        );
    };
    use inventory_assessment::experience::x05::{
        PortableTagCoverage, TagEvidenceVisibility, failed_tag_read_visible,
        tag_evidence_visibility,
    };
    let portable = match observation.coverage {
        cmdb_view::TagCoverage::Complete => PortableTagCoverage::Complete,
        cmdb_view::TagCoverage::Partial => PortableTagCoverage::Partial,
        cmdb_view::TagCoverage::Failed => PortableTagCoverage::Failed,
        cmdb_view::TagCoverage::Unobserved => PortableTagCoverage::Unobserved,
    };
    let visibility = tag_evidence_visibility(Some(portable));
    let coverage = if failed_tag_read_visible(visibility) {
        "Last tag read failed"
    } else {
        match visibility {
            TagEvidenceVisibility::Verified => return None,
            TagEvidenceVisibility::Incomplete => "Some tags may be missing",
            TagEvidenceVisibility::Unobserved => "Tags not collected",
            TagEvidenceVisibility::FailedVisible => "Last tag read failed",
        }
    };
    let mut text = format!(
        "{coverage} · {}",
        format_utc_minute(observation.observed_at_ms)
    );
    if observation.coverage != cmdb_view::TagCoverage::Complete
        && let Some(last_complete) = observation.last_complete_at_ms
    {
        text.push_str(&format!(
            "\nLast complete read · {}",
            format_utc_minute(last_complete)
        ));
    }
    Some(text)
}

#[cfg(test)]
mod tests {
    use super::{
        displayed_options, format_utc_millis, last_changed_text, tag_observation_note, tag_summary,
    };
    use crate::data::Row;

    #[test]
    fn only_the_selected_record_class_is_checked_and_labelled() {
        for (_, _, _, selected) in super::RECORD_CLASSES {
            let mut active_count = 0;
            for (_, _, _, class) in super::RECORD_CLASSES {
                let (active, label) = super::record_class_selection(class, selected);
                assert_eq!(active, class == selected);
                assert_eq!(label.starts_with("✓ "), active);
                if active {
                    active_count += 1;
                }
            }
            assert_eq!(active_count, 1);
        }
    }

    #[test]
    fn given_one_tag_past_the_collapsed_list_when_summarised_then_the_noun_is_singular() {
        let tagged = |count: usize| Row {
            record_bytes: Some(1),
            tags: (0..count)
                .map(|index| inventory_read::model::ResourceTag {
                    key: format!("k{index}"),
                    value: String::new(),
                })
                .collect(),
            ..Row::default()
        };
        let nine = tag_summary(&tagged(9), false);
        assert!(nine.contains("… 1 more tag\n"), "{nine}");
        let ten = tag_summary(&tagged(10), false);
        assert!(ten.contains("… 2 more tags\n"), "{ten}");
    }

    #[test]
    fn failed_portable_tag_read_is_never_presented_as_complete() {
        let row = Row {
            tag_observation: Some(inventory_read::model::StoredTagObservation {
                coverage: cmdb_view::TagCoverage::Failed,
                observed_at_ms: 0,
                last_complete_at_ms: None,
                sweep_id: String::new(),
                scope_key: None,
            }),
            ..Row::default()
        };
        assert_eq!(
            tag_observation_note(&row).as_deref(),
            Some("Last tag read failed · 1 Jan 1970, 00:00 UTC")
        );
    }

    #[test]
    fn a_missing_tag_read_is_never_shown_as_having_no_tags() {
        let unread = Row {
            record_bytes: Some(1),
            ..Row::default()
        };
        assert_eq!(tag_summary(&unread, false), "Tags not collected");
        let complete = Row {
            tag_observation: Some(inventory_read::model::StoredTagObservation {
                coverage: cmdb_view::TagCoverage::Complete,
                observed_at_ms: 0,
                last_complete_at_ms: Some(0),
                sweep_id: String::new(),
                scope_key: None,
            }),
            ..unread
        };
        assert_eq!(tag_summary(&complete, false), "No tags");
    }

    fn options() -> Vec<String> {
        ["a", "b", "c", "d", "e"].map(String::from).to_vec()
    }

    #[test]
    fn an_active_facet_value_below_the_chip_slots_takes_the_last_chip() {
        assert_eq!(displayed_options(options(), 3, Some("e")), ["a", "b", "e"]);
        assert_eq!(displayed_options(options(), 3, Some("b")), ["a", "b", "c"]);
        assert_eq!(
            displayed_options(options(), 3, Some("zzz")),
            ["a", "b", "c"]
        );
        assert_eq!(displayed_options(options(), 3, None), ["a", "b", "c"]);
        let two: Vec<String> = options().into_iter().take(2).collect();
        assert_eq!(displayed_options(two, 3, Some("b")), ["a", "b"]);
    }

    #[test]
    fn lifecycle_timestamps_render_as_utc_iso_values() {
        assert_eq!(format_utc_millis(0), "1970-01-01T00:00:00Z");
        assert_eq!(format_utc_millis(-1), "1969-12-31T23:59:59.999Z");
        assert_eq!(
            format_utc_millis(1_709_164_800_123),
            "2024-02-29T00:00:00.123Z"
        );
    }

    #[test]
    fn given_a_recorded_change_when_the_inspector_shows_it_then_the_age_follows_the_instant() {
        let now = 1_709_164_800_123 + 3 * 3_600_000;
        assert_eq!(
            last_changed_text(Some(1_709_164_800_123), now),
            "29 Feb 2024, 00:00 UTC · 3 hours ago"
        );
        assert_eq!(last_changed_text(None, now), "not recorded");
    }
}

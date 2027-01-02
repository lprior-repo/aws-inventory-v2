mod matcher;
mod ui;

pub(crate) use matcher::{MAX_ITEMS, contains as contains_search, palette_matches, search_key};
pub use ui::script_mod;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PaletteAction {
    GoInventory,
    GoEstate,
    GoOverview,
    GoTags,
    GoCost,
    GoQuestions,
    GoOntology,
    GoCollectionStatus,
    GoSavedViews,
    Refresh,
    ToggleReduceMotion,
    ClearFilters,
    ExportCsv,
    FitMap,
    OpenSql,
}

impl PaletteAction {
    pub(crate) const ALL: [PaletteAction; 15] = [
        PaletteAction::GoInventory,
        PaletteAction::GoEstate,
        PaletteAction::GoOverview,
        PaletteAction::GoTags,
        PaletteAction::GoCost,
        PaletteAction::GoQuestions,
        PaletteAction::GoOntology,
        PaletteAction::GoCollectionStatus,
        PaletteAction::GoSavedViews,
        PaletteAction::Refresh,
        PaletteAction::ToggleReduceMotion,
        PaletteAction::ClearFilters,
        PaletteAction::ExportCsv,
        PaletteAction::OpenSql,
        PaletteAction::FitMap,
    ];

    pub(crate) fn category(self) -> &'static str {
        match self {
            PaletteAction::GoInventory
            | PaletteAction::GoEstate
            | PaletteAction::GoOverview
            | PaletteAction::GoTags
            | PaletteAction::GoCost
            | PaletteAction::GoQuestions
            | PaletteAction::GoOntology
            | PaletteAction::GoCollectionStatus
            | PaletteAction::GoSavedViews => "View",
            PaletteAction::Refresh
            | PaletteAction::ToggleReduceMotion
            | PaletteAction::ClearFilters
            | PaletteAction::ExportCsv
            | PaletteAction::FitMap
            | PaletteAction::OpenSql => "Action",
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            PaletteAction::GoInventory => "Go to Inventory",
            PaletteAction::GoEstate => "Go to Resource map",
            PaletteAction::GoOverview => "Go to Overview",
            PaletteAction::GoTags => "Go to Tags",
            PaletteAction::GoCost => "Go to Cost",
            PaletteAction::GoQuestions => "Go to Questions",
            PaletteAction::GoOntology => "Go to Resource types",
            PaletteAction::GoCollectionStatus => "Go to Collection status",
            PaletteAction::GoSavedViews => "Go to Saved views",
            PaletteAction::Refresh => "Refresh",
            PaletteAction::ToggleReduceMotion => "Toggle reduce motion",
            PaletteAction::ClearFilters => "Clear filters",
            PaletteAction::ExportCsv => "Export CSV",
            PaletteAction::FitMap => "Fit map",
            PaletteAction::OpenSql => "Run SQL query",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum PaletteItem {
    Action(PaletteAction),
    Filter {
        facet: crate::data::Facet,
        value: String,
        caption: String,
    },
    Resource {
        key: String,
        name: String,
        id: String,
        account: String,
        region: String,
        kind: String,
        shared_id: bool,
    },
}

impl PaletteItem {
    pub(crate) fn category(&self) -> &'static str {
        match self {
            PaletteItem::Action(action) => action.category(),
            PaletteItem::Filter { facet, .. } => match facet {
                crate::data::Facet::Region => "Region",
                crate::data::Facet::Account => "Account",
                crate::data::Facet::Kind => "Type",
            },
            PaletteItem::Resource { .. } => "Resource",
        }
    }

    pub(crate) fn label(&self) -> String {
        let label = match self {
            PaletteItem::Action(action) => action.label().to_owned(),
            PaletteItem::Filter { caption, .. } => caption.clone(),
            PaletteItem::Resource {
                name,
                id,
                account,
                region,
                kind,
                shared_id,
                ..
            } => {
                let mut label = String::new();
                let mut friendly = String::new();
                if *shared_id {
                    label.push_str(account.trim());
                    append_label_part(&mut label, region.trim(), " ");
                    cmdb_ui::naming::write_friendly_kind(kind.trim(), &mut friendly);
                }
                for part in [friendly.trim(), name.trim(), id.trim()] {
                    append_label_part(&mut label, part, "  ·  ");
                }
                label
            }
        };
        let hard_breaks = [
            '\n', '\u{000b}', '\u{000c}', '\r', '\u{0085}', '\u{2028}', '\u{2029}',
        ];
        if label.contains(hard_breaks) {
            label.replace(hard_breaks, " ")
        } else {
            label
        }
    }
}

fn append_label_part(label: &mut String, part: &str, separator: &str) {
    if part.is_empty() {
        return;
    }
    if !label.is_empty() {
        label.push_str(separator);
    }
    label.push_str(part);
}

pub(crate) fn app_applies_typing(open: bool, input_focused: bool) -> bool {
    open && !input_focused
}

pub(crate) fn retake_palette_focus(open: bool, attempts: u8, input_focused: bool) -> bool {
    open && attempts > 0 && !input_focused
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_a_result_then_its_category_word_names_what_it_is() {
        assert_eq!(
            PaletteItem::Action(PaletteAction::GoOverview).category(),
            "View"
        );
        assert_eq!(
            PaletteItem::Action(PaletteAction::Refresh).category(),
            "Action"
        );
        let resource = PaletteItem::Resource {
            key: "k".to_owned(),
            name: "a".to_owned(),
            id: "i-1".to_owned(),
            account: String::new(),
            region: String::new(),
            kind: String::new(),
            shared_id: false,
        };
        assert_eq!(resource.category(), "Resource");
    }

    #[test]
    fn single_line_resource_captions_normalize_hard_breaks_without_changing_identity() {
        for separator in [
            '\n', '\u{000b}', '\u{000c}', '\r', '\u{0085}', '\u{2028}', '\u{2029}',
        ] {
            let name = format!("a{separator}b");
            let item = PaletteItem::Resource {
                key: "key".to_owned(),
                name: name.clone(),
                id: "i-1".to_owned(),
                account: String::new(),
                region: String::new(),
                kind: String::new(),
                shared_id: false,
            };
            assert_eq!(item.label(), "a b  ·  i-1");
            assert!(matches!(
                item, PaletteItem::Resource { key, name: original, .. }
                if key == "key" && original == name
            ));
            let filter = PaletteItem::Filter {
                facet: crate::data::Facet::Region,
                value: name.clone(),
                caption: name.clone(),
            };
            assert_eq!(filter.label(), "a b");
            assert!(matches!(filter, PaletteItem::Filter { value, .. } if value == name));
        }
    }

    #[test]
    fn given_the_palette_just_opened_without_input_focus_then_the_app_buffers_the_character() {
        assert!(app_applies_typing(true, false));
    }

    #[test]
    fn given_the_input_has_focus_then_the_app_does_not_also_apply_it() {
        assert!(!app_applies_typing(true, true));
    }

    #[test]
    fn given_the_palette_is_closed_then_focus_is_not_retaken() {
        assert!(!retake_palette_focus(false, 8, false));
        assert!(!app_applies_typing(false, false));
    }

    #[test]
    fn given_the_palette_is_open_without_focus_then_focus_is_retaken_while_attempts_remain() {
        assert!(retake_palette_focus(true, 1, false));
        assert!(!retake_palette_focus(true, 0, false));
        assert!(!retake_palette_focus(true, 8, true));
    }
}

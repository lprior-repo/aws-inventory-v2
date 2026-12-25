//! The command palette: one overlay that runs an app action or selects a
//! loaded resource. Matching lives in `matcher`; the overlay's DSL in `ui`.

mod matcher;
mod ui;

pub(crate) use matcher::{MAX_ITEMS, palette_matches};
pub use ui::script_mod;

/// An action the palette can run, in the order an empty query lists them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PaletteAction {
    GoInventory,
    GoEstate,
    GoOverview,
    GoOntology,
    GoCollectionStatus,
    GoSavedViews,
    Refresh,
    ToggleReduceMotion,
    ClearFilters,
    ExportCsv,
    FitMap,
}

impl PaletteAction {
    pub(crate) const ALL: [PaletteAction; 11] = [
        PaletteAction::GoInventory,
        PaletteAction::GoEstate,
        PaletteAction::GoOverview,
        PaletteAction::GoOntology,
        PaletteAction::GoCollectionStatus,
        PaletteAction::GoSavedViews,
        PaletteAction::Refresh,
        PaletteAction::ToggleReduceMotion,
        PaletteAction::ClearFilters,
        PaletteAction::ExportCsv,
        PaletteAction::FitMap,
    ];

    /// The word a row shows at its right: a view for the Go actions, otherwise an action.
    pub(crate) fn category(self) -> &'static str {
        match self {
            PaletteAction::GoInventory
            | PaletteAction::GoEstate
            | PaletteAction::GoOverview
            | PaletteAction::GoOntology
            | PaletteAction::GoCollectionStatus
            | PaletteAction::GoSavedViews => "View",
            _ => "Action",
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            PaletteAction::GoInventory => "Go to Inventory",
            PaletteAction::GoEstate => "Go to Estate",
            PaletteAction::GoOverview => "Go to Overview",
            PaletteAction::GoOntology => "Go to Ontology",
            PaletteAction::GoCollectionStatus => "Go to Collection status",
            PaletteAction::GoSavedViews => "Go to Saved views",
            PaletteAction::Refresh => "Refresh",
            PaletteAction::ToggleReduceMotion => "Toggle reduce motion",
            PaletteAction::ClearFilters => "Clear filters",
            PaletteAction::ExportCsv => "Export CSV",
            PaletteAction::FitMap => "Fit map",
        }
    }
}

/// One result row: an action, or a loaded resource identified by its full row key.
/// `shared_id` is set when another loaded resource has the same ID, so the row also shows
/// its account and region.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum PaletteItem {
    Action(PaletteAction),
    Resource {
        key: String,
        name: String,
        id: String,
        account: String,
        region: String,
        shared_id: bool,
    },
}

impl PaletteItem {
    /// The word the result row shows at its right.
    pub(crate) fn category(&self) -> &'static str {
        match self {
            PaletteItem::Action(action) => action.category(),
            PaletteItem::Resource { .. } => "Resource",
        }
    }

    /// The text the result row shows.
    pub(crate) fn label(&self) -> String {
        match self {
            PaletteItem::Action(action) => action.label().to_owned(),
            PaletteItem::Resource {
                name,
                id,
                account,
                region,
                shared_id,
                ..
            } if *shared_id => format!("{name}  ·  {id}  ·  {account} {region}"),
            PaletteItem::Resource { name, id, .. } => format!("{name}  ·  {id}"),
        }
    }
}

/// Whether the app, rather than the palette's input, applies typed text and
/// Backspace: the palette is open and its input does not hold the keyboard yet.
/// Once the input has focus it receives the keys itself, so each is applied once.
pub(crate) fn app_applies_typing(open: bool, input_focused: bool) -> bool {
    open && !input_focused
}

/// Whether the palette should give its input the keyboard again. Only while it
/// is open, the input lacks focus and attempts remain.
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
            shared_id: false,
        };
        assert_eq!(resource.category(), "Resource");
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

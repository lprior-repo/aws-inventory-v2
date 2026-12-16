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
    GoCollectionStatus,
    GoSavedViews,
    Refresh,
    ToggleReduceMotion,
    ClearFilters,
    ExportCsv,
    FitMap,
}

impl PaletteAction {
    pub(crate) const ALL: [PaletteAction; 10] = [
        PaletteAction::GoInventory,
        PaletteAction::GoEstate,
        PaletteAction::GoOverview,
        PaletteAction::GoCollectionStatus,
        PaletteAction::GoSavedViews,
        PaletteAction::Refresh,
        PaletteAction::ToggleReduceMotion,
        PaletteAction::ClearFilters,
        PaletteAction::ExportCsv,
        PaletteAction::FitMap,
    ];

    pub(crate) fn label(self) -> &'static str {
        match self {
            PaletteAction::GoInventory => "Go to Inventory",
            PaletteAction::GoEstate => "Go to Estate",
            PaletteAction::GoOverview => "Go to Overview",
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

/// One result row: an action, or a loaded resource by its index in the rows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum PaletteItem {
    Action(PaletteAction),
    Resource {
        index: usize,
        name: String,
        id: String,
    },
}

impl PaletteItem {
    /// The text the result row shows.
    pub(crate) fn label(&self) -> String {
        match self {
            PaletteItem::Action(action) => action.label().to_owned(),
            PaletteItem::Resource { name, id, .. } => format!("{name}  ·  {id}"),
        }
    }
}

use super::RecordClass;
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Records {
    DeployedOnly,
    Checks,
    All,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartView {
    Overview,
    Inventory,
    Estate,
    EstateSample,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Workspace {
    records: Records,
    view: StartView,
}

impl Workspace {
    fn resolve(records: Option<&str>, view: Option<&str>) -> Self {
        let inner_records = match records {
            Some("all") => Records::All,
            Some("checks") => Records::Checks,
            _ => Records::DeployedOnly,
        };
        let inner_view = match view {
            Some("estate-12k") if inner_records == Records::All => StartView::EstateSample,
            Some("estate" | "estate-12k") => StartView::Estate,
            Some("inventory") => StartView::Inventory,
            Some("overview") => StartView::Overview,
            _ if inner_records == Records::DeployedOnly => StartView::Overview,
            _ => StartView::Inventory,
        };
        Self {
            records: inner_records,
            view: inner_view,
        }
    }

    fn initial_class(self) -> RecordClass {
        match self.records {
            Records::All => RecordClass::All,
            Records::Checks | Records::DeployedOnly => RecordClass::Deployed,
        }
    }
}

static NATIVE: OnceLock<Workspace> = OnceLock::new();

pub fn configure_native_workspace() {
    NATIVE.get_or_init(|| {
        Workspace::resolve(
            std::env::var("CMDB_UI_RECORDS").ok().as_deref(),
            std::env::var("CMDB_UI_START_VIEW").ok().as_deref(),
        )
    });
}

fn workspace() -> Workspace {
    match NATIVE.get().copied() {
        Some(workspace) => workspace,
        None => resolve_workspace(),
    }
}

fn resolve_workspace() -> Workspace {
    let records = std::env::var("CMDB_UI_RECORDS").ok();
    let records = records.as_deref().unwrap_or("checks");
    Workspace::resolve(Some(records), None)
}

#[must_use]
pub fn deployed_only() -> bool {
    workspace().records == Records::DeployedOnly
}

#[must_use]
pub fn start_view() -> StartView {
    workspace().view
}

pub(super) fn initial_class() -> RecordClass {
    workspace().initial_class()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_default_and_unrecognized_modes_keep_raw_records_hidden() {
        for records in [None, Some(""), Some("unsupported"), Some("deployed-only")] {
            let workspace = Workspace::resolve(records, None);
            assert_eq!(workspace.records, Records::DeployedOnly);
            assert_eq!(workspace.initial_class(), RecordClass::Deployed);
            assert_eq!(workspace.view, StartView::Overview);
        }
    }

    #[test]
    fn checks_and_raw_modes_open_inventory_with_distinct_initial_classes() {
        let checks = Workspace::resolve(Some("checks"), None);
        assert_eq!(checks.records, Records::Checks);
        assert_eq!(checks.initial_class(), RecordClass::Deployed);
        assert_eq!(checks.view, StartView::Inventory);
        let all = Workspace::resolve(Some("all"), None);
        assert_eq!(all.records, Records::All);
        assert_eq!(all.initial_class(), RecordClass::All);
        assert_eq!(all.view, StartView::Inventory);
    }

    #[test]
    fn estate_sampling_requires_both_a_raw_scope_and_an_explicit_sample_request() {
        for records in [None, Some("checks"), Some("deployed-only")] {
            let selected = Workspace::resolve(records, Some("estate-12k"));
            assert_eq!(selected.view, StartView::Estate);
            assert_eq!(selected.initial_class(), RecordClass::Deployed);
        }
        let sample = Workspace::resolve(Some("all"), Some("estate-12k"));
        assert_eq!(sample.view, StartView::EstateSample);
        assert_eq!(sample.initial_class(), RecordClass::All);
    }

    #[test]
    fn startup_view_never_widens_the_selected_record_scope() {
        for (view, expected) in [
            ("overview", StartView::Overview),
            ("inventory", StartView::Inventory),
            ("estate", StartView::Estate),
        ] {
            for records in [None, Some("checks"), Some("deployed-only"), Some("all")] {
                let selected = Workspace::resolve(records, Some(view));
                assert_eq!(selected.view, expected);
                assert_eq!(selected.records, Workspace::resolve(records, None).records);
            }
        }
    }
}

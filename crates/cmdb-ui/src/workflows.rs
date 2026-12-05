//! Local investigation state for saved inventory views and resource bookmarks.
//!
//! This file deliberately stores only filters and resource identities/metadata. It
//! never stores connection strings, credentials, or database contents.
// Fixed TSV offsets are guarded by record lengths; size/index arithmetic is bounded.
#![allow(clippy::indexing_slicing, clippy::arithmetic_side_effects)]
use crate::data::{Filter, Row};
use inventory_read::model::TagFilter;
use makepad_widgets::*;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};
static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavedView {
    pub name: String,
    pub filter: Filter,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bookmark {
    pub account: String,
    pub region: String,
    pub kind: String,
    pub id: String,
    pub name: String,
    pub record_bytes: Option<usize>,
    pub content_hash: Option<String>,
    pub first_seen_ms: Option<i64>,
    pub last_changed_ms: Option<i64>,
    pub tags: Vec<(String, String)>,
    pub tags_complete: bool,
}
impl From<&Row> for Bookmark {
    fn from(r: &Row) -> Self {
        Self {
            account: r.account.clone(),
            region: r.region.clone(),
            kind: r.kind.clone(),
            id: r.id.clone(),
            name: r.name.clone(),
            record_bytes: r.record_bytes,
            content_hash: r.content_hash.clone(),
            first_seen_ms: r.first_seen_ms,
            last_changed_ms: r.last_changed_ms,
            tags: r
                .tags
                .iter()
                .map(|t| (t.key.clone(), t.value.clone()))
                .collect(),
            tags_complete: r
                .tag_observation
                .is_some_and(|o| o.coverage == inventory_core::inventory::TagCoverage::Complete)
                && !r.tags_truncated,
        }
    }
}
impl Bookmark {
    pub fn identity(&self) -> (&str, &str, &str, &str) {
        (&self.account, &self.region, &self.kind, &self.id)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Workspace {
    pub views: Vec<SavedView>,
    pub bookmarks: Vec<Bookmark>,
    pub storage_error: Option<String>,
    revision: Option<u64>,
    load_blocked: bool,
    generation: u64,
}

impl Workspace {
    pub fn load() -> Self {
        Self::load_from(&state_path())
    }
    pub fn load_from(path: &Path) -> Self {
        if fs::metadata(path)
            .map(|m| m.len() > 2 * 1024 * 1024)
            .unwrap_or(false)
        {
            return Self {
                storage_error: Some("Saved workspace exceeds the 2 MiB safety limit.".into()),
                load_blocked: true,
                ..Self::default()
            };
        }
        let text = match fs::read_to_string(path) {
            Ok(x) => x,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Self::default(),
            Err(e) => {
                return Self {
                    storage_error: Some(format!("Cannot read local workspace: {e}")),
                    load_blocked: true,
                    ..Self::default()
                };
            }
        };
        if !text.starts_with("# local CMDB investigation state v1\n")
            && !text.starts_with("# local CMDB investigation state v2\n")
        {
            return Self {
                storage_error: Some(
                    "Saved workspace format is unrecognized; it was left untouched.".into(),
                ),
                load_blocked: true,
                ..Self::default()
            };
        }
        let mut out = Self {
            revision: Some(revision(&text)),
            ..Self::default()
        };
        for line in text.lines().take(5001) {
            if out.views.len() + out.bookmarks.len() >= 5000 {
                out.storage_error = Some("Only the first 5,000 saved items were loaded.".into());
                out.load_blocked = true;
                break;
            }
            let count_before = out.views.len() + out.bookmarks.len();
            let f: Vec<_> = line.split('\t').collect();
            match f.first().copied() {
                Some(
                    "# local CMDB investigation state v1" | "# local CMDB investigation state v2",
                ) => {}
                Some("view") if f.len() == 8 => {
                    let (tag, tag_valid) = match (
                        f[6].strip_prefix('S').and_then(dec),
                        f[7].strip_prefix('S').and_then(dec),
                    ) {
                        (Some(k), Some(v)) if !k.is_empty() => (
                            Some(TagFilter {
                                key: k,
                                value: Some(v),
                            }),
                            true,
                        ),
                        (Some(k), None) if !k.is_empty() && f[7] == "N" => (
                            Some(TagFilter {
                                key: k,
                                value: None,
                            }),
                            true,
                        ),
                        _ if f[6] == "N" && f[7] == "N" => (None, true),
                        _ => (None, false),
                    };
                    if let (Some(name), Some(account), Some(region), Some(kind), Some(query)) =
                        (dec(f[1]), dec(f[2]), dec(f[3]), dec(f[4]), dec(f[5]))
                        && tag_valid
                    {
                        out.generation = out.generation.saturating_add(1);
                        out.views.push(SavedView {
                            name,
                            filter: Filter {
                                account: opt(account),
                                region: opt(region),
                                kind: opt(kind),
                                query,
                                tag,
                            },
                        })
                    }
                }
                Some("bookmark") if f.len() == 11 || f.len() == 12 => {
                    let parsed_tags = if f[10].is_empty() {
                        Some(Vec::new())
                    } else {
                        f[10]
                            .split(';')
                            .map(|t| {
                                let (k, v) = t.split_once('=')?;
                                Some((dec(k)?, dec(v)?))
                            })
                            .collect::<Option<Vec<_>>>()
                    };
                    if let (
                        Some(account),
                        Some(region),
                        Some(kind),
                        Some(id),
                        Some(name),
                        Some(size),
                        Some(hash),
                        Some(first),
                        Some(changed),
                        Some(tags),
                        Some(complete),
                    ) = (
                        dec(f[1]),
                        dec(f[2]),
                        dec(f[3]),
                        dec(f[4]),
                        dec(f[5]),
                        dec(f[6]),
                        dec(f[7]),
                        dec(f[8]),
                        dec(f[9]),
                        parsed_tags,
                        if f.len() == 12 {
                            dec(f[11])
                        } else {
                            Some("false".to_owned())
                        },
                    ) {
                        out.generation = out.generation.saturating_add(1);
                        out.bookmarks.push(Bookmark {
                            account,
                            region,
                            kind,
                            id,
                            name,
                            record_bytes: size.parse().ok(),
                            content_hash: opt(hash),
                            first_seen_ms: first.parse().ok(),
                            last_changed_ms: changed.parse().ok(),
                            tags,
                            tags_complete: complete == "true",
                        })
                    }
                }
                Some("bookmark") if f.len() == 6 => {
                    if let (Some(account), Some(region), Some(kind), Some(id), Some(name)) =
                        (dec(f[1]), dec(f[2]), dec(f[3]), dec(f[4]), dec(f[5]))
                    {
                        out.generation = out.generation.saturating_add(1);
                        out.bookmarks.push(Bookmark {
                            account,
                            region,
                            kind,
                            id,
                            name,
                            record_bytes: None,
                            content_hash: None,
                            first_seen_ms: None,
                            last_changed_ms: None,
                            tags: Vec::new(),
                            tags_complete: false,
                        })
                    }
                }
                Some(x) if x.is_empty() || x.starts_with('#') => {}
                _ => {
                    out.storage_error = Some(
                        "Saved workspace contains an invalid record; loaded data is read-only."
                            .into(),
                    );
                    out.load_blocked = true;
                    break;
                }
            }
            if out.views.len() + out.bookmarks.len() == count_before
                && (f.first() == Some(&"view") || f.first() == Some(&"bookmark"))
            {
                out.storage_error = Some(
                    "Saved workspace contains a malformed record; loaded data is read-only.".into(),
                );
                out.load_blocked = true;
                break;
            }
        }
        out
    }
    pub fn save_view(&mut self, name: impl Into<String>, filter: Filter) {
        let name = name.into().trim().to_owned();
        if name.is_empty() {
            return;
        }
        if let Some(v) = self.views.iter_mut().find(|v| v.name == name) {
            if v.filter == filter {
                return;
            }
            v.filter = filter;
        } else {
            self.views.push(SavedView { name, filter });
        }
        self.generation = self.generation.saturating_add(1);
        self.persist_result();
    }
    pub fn rename_view(&mut self, old: &str, new: impl Into<String>) -> bool {
        let new = new.into().trim().to_owned();
        if new.is_empty() || new == old || self.views.iter().any(|v| v.name == new) {
            return false;
        }
        let Some(i) = self.views.iter().position(|v| v.name == old) else {
            return false;
        };
        let Some(view) = self.views.get_mut(i) else {
            return false;
        };
        view.name = new;
        self.generation = self.generation.saturating_add(1);
        self.persist_result();
        true
    }
    pub fn delete_view(&mut self, name: &str) -> bool {
        let n = self.views.len();
        self.views.retain(|v| v.name != name);
        let changed = n != self.views.len();
        if changed {
            self.generation = self.generation.saturating_add(1);
            self.persist_result();
        }
        changed
    }
    pub fn bookmark(&mut self, row: &Row) -> bool {
        let b = Bookmark::from(row);
        if self.bookmarks.iter().any(|x| x.identity() == b.identity()) {
            return false;
        }
        self.bookmarks.push(b);
        self.generation = self.generation.saturating_add(1);
        self.persist_result();
        true
    }
    pub fn unbookmark(&mut self, b: &Bookmark) -> bool {
        let n = self.bookmarks.len();
        self.bookmarks.retain(|x| x.identity() != b.identity());
        let c = n != self.bookmarks.len();
        if c {
            self.generation = self.generation.saturating_add(1);
            self.persist_result();
        }
        c
    }
    pub fn persist(&mut self) -> io::Result<()> {
        self.persist_to(&state_path())
    }
    fn persist_result(&mut self) {
        if self.load_blocked {
            return;
        }
        match self.persist() {
            Ok(()) => self.storage_error = None,
            Err(e) => {
                if e.kind() == io::ErrorKind::AlreadyExists {
                    self.load_blocked = true;
                }
                self.storage_error = Some(e.to_string())
            }
        }
    }
    pub fn persist_to(&mut self, path: &Path) -> io::Result<()> {
        let mut data = String::from("# local CMDB investigation state v2\n");
        for v in &self.views {
            let f = &v.filter;
            let (k, val) = f.tag.as_ref().map_or(("N".into(), "N".into()), |t| {
                (
                    format!("S{}", enc(&t.key)),
                    t.value
                        .as_ref()
                        .map_or("N".into(), |x| format!("S{}", enc(x))),
                )
            });
            data.push_str(&format!(
                "view\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
                enc(&v.name),
                enc(f.account.as_deref().unwrap_or("")),
                enc(f.region.as_deref().unwrap_or("")),
                enc(f.kind.as_deref().unwrap_or("")),
                enc(&f.query),
                k,
                val
            ));
        }
        for b in &self.bookmarks {
            let tags = b
                .tags
                .iter()
                .map(|(k, v)| format!("{}={}", enc(k), enc(v)))
                .collect::<Vec<_>>()
                .join(";");
            data.push_str(&format!(
                "bookmark\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
                enc(&b.account),
                enc(&b.region),
                enc(&b.kind),
                enc(&b.id),
                enc(&b.name),
                b.record_bytes.map(|x| x.to_string()).unwrap_or_default(),
                enc(b.content_hash.as_deref().unwrap_or("")),
                b.first_seen_ms.map(|x| x.to_string()).unwrap_or_default(),
                b.last_changed_ms.map(|x| x.to_string()).unwrap_or_default(),
                tags,
                b.tags_complete
            ));
        }
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        if self.views.len() + self.bookmarks.len() > 5000 || data.len() > 2 * 1024 * 1024 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "saved workspace exceeds safety limits",
            ));
        }
        let lock_path = path.with_extension("lock");
        let mut lock_options = fs::OpenOptions::new();
        lock_options.read(true).write(true).create(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            lock_options.mode(0o600);
        }
        let lock = lock_options.open(&lock_path)?;
        lock.try_lock()?;
        if fs::metadata(path)
            .map(|m| m.len() > 2 * 1024 * 1024)
            .unwrap_or(false)
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "on-disk workspace exceeds the safety limit",
            ));
        }
        let actual = match fs::read_to_string(path) {
            Ok(s) => Some(revision(&s)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => None,
            Err(e) => return Err(e),
        };
        if actual != self.revision {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "workspace changed in another app instance; reload before saving",
            ));
        }
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let serial = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let tmp = path.with_extension(format!("{}-{nonce}-{serial}.tmp", std::process::id()));
        let _cleanup = TempCleanup { temp: tmp.clone() };
        {
            let mut opts = fs::OpenOptions::new();
            opts.write(true).create_new(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                opts.mode(0o600);
            }
            let mut file = opts.open(&tmp)?;
            file.write_all(data.as_bytes())?;
            file.sync_all()?;
        }
        fs::rename(&tmp, path)?;
        self.revision = Some(revision(&data));
        Ok(())
    }
}

/// Differences between a bookmarked observation and the currently selected row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResourceComparison {
    pub identity: String,
    pub lifecycle: Vec<String>,
    pub properties: Vec<String>,
}
pub fn compare(bookmark: &Bookmark, current: &Row) -> ResourceComparison {
    let mut lifecycle = Vec::new();
    let mut properties = Vec::new();
    if let (Some(before), Some(after)) = (bookmark.record_bytes, current.record_bytes)
        && before != after
    {
        lifecycle.push(format!("Record size: {before} → {after}"));
    }
    if let (Some(before), Some(after)) = (
        bookmark.content_hash.as_ref(),
        current.content_hash.as_ref(),
    ) && before != after
    {
        lifecycle.push(format!("Content hash: {before} → {after}"));
    }
    if let (Some(before), Some(after)) = (bookmark.first_seen_ms, current.first_seen_ms)
        && before != after
    {
        lifecycle.push(format!("First seen: {before} → {after}"));
    }
    if let (Some(before), Some(after)) = (bookmark.last_changed_ms, current.last_changed_ms)
        && before != after
    {
        lifecycle.push(format!("Last changed: {before} → {after}"));
    }
    let now: Vec<_> = current
        .tags
        .iter()
        .map(|t| (t.key.clone(), t.value.clone()))
        .collect();
    let current_complete = current
        .tag_observation
        .is_some_and(|o| o.coverage == inventory_core::inventory::TagCoverage::Complete)
        && !current.tags_truncated;
    if !bookmark.tags_complete || !current_complete {
        properties.push(
            "Tag comparison unavailable: one observation is incomplete or unobserved.".into(),
        );
    } else {
        for (k, v) in &bookmark.tags {
            if !now.contains(&(k.clone(), v.clone())) {
                properties.push(format!("Tag removed/changed: {k}={v}"));
            }
        }
        for (k, v) in &now {
            if !bookmark.tags.contains(&(k.clone(), v.clone())) {
                properties.push(format!("Tag added/changed: {k}={v}"));
            }
        }
    }
    ResourceComparison {
        identity: format!(
            "{} · {} · {} · {}",
            bookmark.account, bookmark.region, bookmark.kind, bookmark.id
        ),
        lifecycle,
        properties,
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WorkflowAction {
    ApplyFilter(Filter),
    ExportLoadedRows,
    OpenResource(Bookmark),
}

script_mod! {
    use mod.prelude.widgets.*
    use mod.widgets.*
    let SavedInvestigationRow = View{
        width: Fill height: 60 flow: Down spacing: 0
        row_head := RoundedView{width: Fill height: 59 flow: Right spacing: 9 padding: Inset{left: 9 right: 8 top: 7 bottom: 6} align: Align{y: 0.5}
            draw_bg.color: #102534 draw_bg.border_color: #203b49 draw_bg.border_radius: theme.radius_s
            selected_mark := SolidView{width: 3 height: 42 draw_bg.color: #55d9cb visible: false}
            View{width: Fill height: Fit flow: Down spacing: 3
                row_name := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: #ecf7f6 draw_text.text_style: theme.font_body_m}
                row_filter := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: #9db3c1 draw_text.text_style: theme.font_body_s}
            }
            select_row := Button{text: "Select"}
        }
        SolidView{width: Fill height: 1 draw_bg.color: #203746}
    }
    let BookmarkInvestigationRow = View{
        width: Fill height: 60 flow: Down spacing: 0
        row_head := RoundedView{width: Fill height: 59 flow: Right spacing: 9 padding: Inset{left: 9 right: 8 top: 7 bottom: 6} align: Align{y: 0.5}
            draw_bg.color: #102534 draw_bg.border_color: #203b49 draw_bg.border_radius: theme.radius_s
            selected_mark := SolidView{width: 3 height: 42 draw_bg.color: #55d9cb visible: false}
            View{width: Fill height: Fit flow: Down spacing: 3
                row_resource := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: #ecf7f6 draw_text.text_style: theme.font_body_m}
                row_scope := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: #9db3c1 draw_text.text_style: theme.font_body_s}
            }
            select_row := Button{text: "Select"}
        }
        SolidView{width: Fill height: 1 draw_bg.color: #203746}
    }
    let InvestigationListEmpty = View{width: Fill height: 58 align: Align{x: 0.5 y: 0.5} empty_label := Label{text: "No matching entries" draw_text.color: #9db3c1 draw_text.text_style: theme.font_body_s}}
    mod.widgets.WorkflowPanelBase = #(WorkflowPanel::register_widget(vm))
    mod.widgets.WorkflowPanel = set_type_default() do mod.widgets.WorkflowPanelBase{
        width: Fill height: Fill flow: Down spacing: 12
        padding: Inset{left: 28 right: 28 top: 20 bottom: 18}
        draw_bg +: {color: #071522}
        View{width: Fill height: Fit flow: Down spacing: 4
            View{width: Fill height: Fit flow: Right spacing: 14 align: Align{y: 0.5}
                Label{text: "Saved investigations" draw_text.color: #ecf7f6 draw_text.text_style: theme.font_title_m}
                status := Label{width: Fill height: Fit max_lines: 2 text_overflow: Ellipsis text: "Saved on this device only." draw_text.color: #9db3c1 draw_text.text_style: theme.font_body_s}
            }
            Label{text: "Keep useful filters and compare bookmarked resource observations on this device." draw_text.color: #9db3c1 draw_text.text_style: theme.font_body_m}
        }
        RoundedView{width: Fill height: Fit flow: Down spacing: 10 padding: Inset{left: 16 right: 16 top: 14 bottom: 14}
            draw_bg.color: #102534 draw_bg.border_color: #234252 draw_bg.border_radius: theme.radius_s
            Label{text: "CURRENT INVENTORY" draw_text.color: #55d9cb draw_text.text_style: theme.font_body_s}
            View{width: Fill height: Fit flow: Right spacing: 10 align: Align{y: 0.5}
                save_name := TextInput{width: Fill height: 38 empty_text: "Name this filter"}
                save_view := Button{text: "Save current filter"}
                bookmark_current := Button{text: "Bookmark selected resource"}
                export_loaded := Button{text: "Export loaded rows"}
            }
        }
        View{width: Fill height: Fit flow: Right spacing: 16
            RoundedView{width: Fill height: Fit flow: Down spacing: 10 padding: Inset{left: 16 right: 16 top: 14 bottom: 14}
                draw_bg.color: #0d202e draw_bg.border_color: #234252 draw_bg.border_radius: theme.radius_s
                View{width: Fill height: Fit flow: Right spacing: 8 align: Align{y: 0.5}
                    Label{text: "SAVED FILTERS" draw_text.color: #55d9cb draw_text.text_style: theme.font_body_m}
                    view_count := Label{text: "0" draw_text.color: #9db3c1 draw_text.text_style: theme.font_body_s}
                }
                saved_search := TextInput{width: Fill height: 38 empty_text: "Search saved filters"}
                saved_rows := PortalList{width: Fill height: 174 spacing: 2 scroll_bar: ScrollBar{} Row := CachedView{SavedInvestigationRow{}} Empty := CachedView{InvestigationListEmpty{}}}
                selected_view := Label{width: Fill height: Fit text: "No saved filters" draw_text.color: #ecf7f6 draw_text.text_style: theme.font_body_m}
                View{width: Fill height: Fit flow: Right spacing: 8
                    previous_view := Button{text: "‹ Previous"}
                    next_view := Button{text: "Next ›"}
                    apply_view := Button{text: "Apply filter"}
                }
                View{width: Fill height: Fit flow: Right spacing: 8
                    rename_name := TextInput{width: Fill height: 38 empty_text: "Rename selected filter"}
                    rename_view := Button{text: "Rename"}
                    delete_view := Button{text: "Delete"}
                }
            }
            RoundedView{width: Fill height: Fit flow: Down spacing: 10 padding: Inset{left: 16 right: 16 top: 14 bottom: 14}
                draw_bg.color: #0d202e draw_bg.border_color: #234252 draw_bg.border_radius: theme.radius_s
                View{width: Fill height: Fit flow: Right spacing: 8 align: Align{y: 0.5}
                    Label{text: "BOOKMARKED RESOURCES" draw_text.color: #55d9cb draw_text.text_style: theme.font_body_m}
                    bookmark_count := Label{text: "0" draw_text.color: #9db3c1 draw_text.text_style: theme.font_body_s}
                }
                bookmark_search := TextInput{width: Fill height: 38 empty_text: "Search by ID, name, account, region, or kind"}
                bookmark_rows := PortalList{width: Fill height: 174 spacing: 2 scroll_bar: ScrollBar{} Row := CachedView{BookmarkInvestigationRow{}} Empty := CachedView{InvestigationListEmpty{}}}
                selected_bookmark := Label{width: Fill height: Fit text: "No bookmarks" draw_text.color: #ecf7f6 draw_text.text_style: theme.font_body_m}
                View{width: Fill height: Fit flow: Right spacing: 8
                    previous_bookmark := Button{text: "‹ Previous"}
                    next_bookmark := Button{text: "Next ›"}
                    compare_bookmark := Button{text: "Investigate bookmark"}
                    delete_bookmark := Button{text: "Remove"}
                }
                comparison := Label{width: Fill height: Fit max_lines: 2 text_overflow: Ellipsis text: "Select a bookmarked identity and the same current resource to compare lifecycle and tag evidence." draw_text.color: #c1d1dc draw_text.text_style: theme.font_body_s}
            }
        }
    }
}

#[derive(Script, ScriptHook, Widget)]
pub struct WorkflowPanel {
    #[deref]
    view: View,
    #[rust]
    workspace: Workspace,
    #[rust]
    current: Option<Row>,
    #[rust]
    current_filter: Filter,
    #[rust]
    view_index: usize,
    #[rust]
    bookmark_index: usize,
    #[rust]
    status_text: String,
    #[rust]
    initialized: bool,
    #[rust]
    view_matches: Vec<usize>,
    #[rust]
    bookmark_matches: Vec<usize>,
    #[rust]
    view_pressed: Option<usize>,
    #[rust]
    bookmark_pressed: Option<usize>,
    #[rust]
    last_view_query: String,
    #[rust]
    last_bookmark_query: String,
    #[rust]
    matches_generation: Option<u64>,
}
impl Widget for WorkflowPanel {
    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        let mut list_index = 0;
        while let Some(step) = self.view.draw_walk(cx, scope, walk).step() {
            if let Some(mut list) = step.as_portal_list().borrow_mut() {
                match list_index {
                    0 => self.draw_views(cx, &mut list),
                    1 => self.draw_bookmarks(cx, &mut list),
                    _ => {}
                }
                list_index += 1;
            }
        }
        DrawStep::done()
    }
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        self.view.handle_event(cx, event, scope);
    }
}
fn draw_list_empty(cx: &mut Cx2d, list: &mut PortalList) {
    list.set_item_range(cx, 0, 1);
    while let Some(item_id) = list.next_visible_item(cx) {
        let item = list.item(cx, item_id, id!(Empty));
        item.draw_all_unscoped(cx);
    }
}

impl WorkflowPanel {
    pub fn sync(&mut self, cx: &mut Cx, filter: &Filter, current: Option<&Row>) {
        if !self.initialized {
            self.workspace = Workspace::load();
            self.initialized = true;
        }
        self.current_filter = filter.clone();
        self.current = current.cloned();
        let view_query = self
            .view
            .text_input(cx, ids!(saved_search))
            .text()
            .trim()
            .to_lowercase();
        let generation_changed = self.matches_generation != Some(self.workspace.generation);
        let view_query_changed = view_query != self.last_view_query;
        if view_query_changed {
            self.view_pressed = None;
            self.last_view_query = view_query.clone();
        }
        if view_query_changed || generation_changed {
            self.view_matches = self
                .workspace
                .views
                .iter()
                .enumerate()
                .filter_map(|(i, v)| {
                    let haystack =
                        format!("{} {}", v.name, filter_summary(&v.filter)).to_lowercase();
                    haystack.contains(&view_query).then_some(i)
                })
                .collect();
        }
        let bookmark_query = self
            .view
            .text_input(cx, ids!(bookmark_search))
            .text()
            .trim()
            .to_lowercase();
        let bookmark_query_changed = bookmark_query != self.last_bookmark_query;
        if bookmark_query_changed {
            self.bookmark_pressed = None;
            self.last_bookmark_query = bookmark_query.clone();
        }
        if bookmark_query_changed || generation_changed {
            self.bookmark_matches = self
                .workspace
                .bookmarks
                .iter()
                .enumerate()
                .filter_map(|(i, b)| {
                    let haystack =
                        format!("{} {} {} {} {}", b.account, b.region, b.kind, b.id, b.name)
                            .to_lowercase();
                    haystack.contains(&bookmark_query).then_some(i)
                })
                .collect();
        }
        self.matches_generation = Some(self.workspace.generation);
        if self.view_matches.is_empty() {
            self.view_index = usize::MAX;
        } else if self.view_matches.binary_search(&self.view_index).is_err() {
            self.view_index = self.view_matches.first().copied().unwrap_or(0);
        }
        if self.bookmark_matches.is_empty() {
            self.bookmark_index = usize::MAX;
        } else if self
            .bookmark_matches
            .binary_search(&self.bookmark_index)
            .is_err()
        {
            self.bookmark_index = self.bookmark_matches.first().copied().unwrap_or(0);
        }
        self.view
            .label(cx, ids!(view_count))
            .set_text(cx, &self.workspace.views.len().to_string());
        self.view
            .label(cx, ids!(bookmark_count))
            .set_text(cx, &self.workspace.bookmarks.len().to_string());
        let view_caption = self
            .workspace
            .views
            .get(self.view_index)
            .map(|x| {
                format!(
                    "{} · {} of {}\n{}",
                    x.name,
                    self.view_index.saturating_add(1),
                    self.workspace.views.len(),
                    filter_summary(&x.filter)
                )
            })
            .unwrap_or_else(|| "No saved filters".into());
        self.view
            .label(cx, ids!(selected_view))
            .set_text(cx, &view_caption);
        let book_caption = self
            .workspace
            .bookmarks
            .get(self.bookmark_index)
            .map(|x| {
                format!(
                    "{} ({}) · {} of {}\n{} · {} · {}",
                    x.name,
                    x.id,
                    self.bookmark_index.saturating_add(1),
                    self.workspace.bookmarks.len(),
                    x.account,
                    x.region,
                    x.kind
                )
            })
            .unwrap_or_else(|| "No bookmarks".into());
        self.view
            .label(cx, ids!(selected_bookmark))
            .set_text(cx, &book_caption);
        let cmp = self
            .workspace
            .bookmarks
            .get(self.bookmark_index)
            .zip(current);
        if let Some((b, r)) = cmp.filter(|(b, r)| {
            b.account == r.account && b.region == r.region && b.kind == r.kind && b.id == r.id
        }) {
            let c = compare(b, r);
            let text = if c.lifecycle.is_empty() && c.properties.is_empty() {
                "No observed differences".into()
            } else {
                c.lifecycle
                    .into_iter()
                    .chain(c.properties)
                    .collect::<Vec<_>>()
                    .join("\n")
            };
            self.view.label(cx, ids!(comparison)).set_text(cx, &text);
        } else if self.workspace.bookmarks.get(self.bookmark_index).is_some() && current.is_some() {
            self.view.label(cx,ids!(comparison)).set_text(cx,"Select the same bookmarked resource identity to compare lifecycle and tag evidence.");
        } else {
            self.view.label(cx,ids!(comparison)).set_text(cx,"Select a bookmarked identity and a current row to compare lifecycle and tag changes.");
        }
        let status = if let Some(error) = &self.workspace.storage_error {
            format!("Could not save local workspace: {error}")
        } else if self.status_text.is_empty() {
            "Saved on this device only.".to_owned()
        } else {
            self.status_text.clone()
        };
        self.view.label(cx, ids!(status)).set_text(cx, &status);
        let _ = filter;
    }
    fn draw_views(&mut self, cx: &mut Cx2d, list: &mut PortalList) {
        if self.view_matches.is_empty() {
            draw_list_empty(cx, list);
            return;
        }
        list.set_item_range(cx, 0, self.view_matches.len());
        while let Some(position) = list.next_visible_item(cx) {
            let Some(&index) = self.view_matches.get(position) else {
                continue;
            };
            let Some(entry) = self.workspace.views.get(index) else {
                continue;
            };
            let item = list.item(cx, position, id!(Row));
            item.label(cx, ids!(row_name)).set_text(cx, &entry.name);
            item.label(cx, ids!(row_filter))
                .set_text(cx, &filter_summary(&entry.filter));
            item.view(cx, ids!(selected_mark))
                .set_visible(cx, index == self.view_index);
            item.draw_all_unscoped(cx);
        }
    }
    fn draw_bookmarks(&mut self, cx: &mut Cx2d, list: &mut PortalList) {
        if self.bookmark_matches.is_empty() {
            draw_list_empty(cx, list);
            return;
        }
        list.set_item_range(cx, 0, self.bookmark_matches.len());
        while let Some(position) = list.next_visible_item(cx) {
            let Some(&index) = self.bookmark_matches.get(position) else {
                continue;
            };
            let Some(entry) = self.workspace.bookmarks.get(index) else {
                continue;
            };
            let item = list.item(cx, position, id!(Row));
            item.label(cx, ids!(row_resource))
                .set_text(cx, &format!("{} · {}", entry.name, entry.id));
            item.label(cx, ids!(row_scope)).set_text(
                cx,
                &format!("{} · {} · {}", entry.account, entry.region, entry.kind),
            );
            item.view(cx, ids!(selected_mark))
                .set_visible(cx, index == self.bookmark_index);
            item.draw_all_unscoped(cx);
        }
    }
    fn select_clicked_rows(&mut self, cx: &mut Cx, actions: &Actions) {
        let mut view_click = None;
        let list = self.view.portal_list(cx, ids!(saved_rows));
        for (position, item) in list.items_with_actions(actions) {
            let head = item.view(cx, ids!(row_head));
            if item.button(cx, ids!(select_row)).clicked(actions) {
                view_click = Some(position);
            }
            if let Some(down) = head.finger_down(actions)
                && down.device.is_primary_hit()
            {
                self.view_pressed = Some(position);
            }
            if let Some(up) = head.finger_up(actions) {
                let pressed = self.view_pressed.take();
                if up.is_over && up.device.is_primary_hit() && pressed == Some(position) {
                    view_click = Some(position);
                }
            }
        }
        if let Some(position) = view_click
            && let Some(index) = self.view_matches.get(position)
        {
            self.view_index = *index;
        }
        let mut bookmark_click = None;
        let list = self.view.portal_list(cx, ids!(bookmark_rows));
        for (position, item) in list.items_with_actions(actions) {
            let head = item.view(cx, ids!(row_head));
            if item.button(cx, ids!(select_row)).clicked(actions) {
                bookmark_click = Some(position);
            }
            if let Some(down) = head.finger_down(actions)
                && down.device.is_primary_hit()
            {
                self.bookmark_pressed = Some(position);
            }
            if let Some(up) = head.finger_up(actions) {
                let pressed = self.bookmark_pressed.take();
                if up.is_over && up.device.is_primary_hit() && pressed == Some(position) {
                    bookmark_click = Some(position);
                }
            }
        }
        if let Some(position) = bookmark_click
            && let Some(index) = self.bookmark_matches.get(position)
        {
            self.bookmark_index = *index;
        }
    }
    pub fn take_action(&mut self, cx: &mut Cx, actions: &Actions) -> Option<WorkflowAction> {
        let result = self.take_action_inner(cx, actions);
        let filter = self.current_filter.clone();
        let current = self.current.clone();
        self.sync(cx, &filter, current.as_ref());
        result
    }
    fn take_action_inner(&mut self, cx: &mut Cx, actions: &Actions) -> Option<WorkflowAction> {
        self.select_clicked_rows(cx, actions);
        if self.view.button(cx, ids!(save_view)).clicked(actions) {
            let name = self.view.text_input(cx, ids!(save_name)).text();
            if !name.trim().is_empty() {
                self.workspace.save_view(name, self.current_filter.clone());
            }
            return None;
        }
        if self
            .view
            .button(cx, ids!(bookmark_current))
            .clicked(actions)
        {
            if let Some(r) = self.current.clone() {
                self.workspace.bookmark(&r);
            }
            return None;
        }
        if self.view.button(cx, ids!(export_loaded)).clicked(actions) {
            return Some(WorkflowAction::ExportLoadedRows);
        }
        if self.view.button(cx, ids!(previous_view)).clicked(actions) {
            if let Some(pos) = self.view_matches.iter().position(|i| *i == self.view_index) {
                self.view_index = self
                    .view_matches
                    .get(pos.saturating_sub(1))
                    .copied()
                    .unwrap_or(self.view_index);
            }
            return None;
        }
        if self.view.button(cx, ids!(next_view)).clicked(actions) {
            if let Some(pos) = self.view_matches.iter().position(|i| *i == self.view_index)
                && let Some(next) = self.view_matches.get(pos.saturating_add(1))
            {
                self.view_index = *next;
            }
            return None;
        }
        if self.view.button(cx, ids!(apply_view)).clicked(actions) {
            return self.apply_saved_view(self.view_index);
        }
        if self.view.button(cx, ids!(delete_view)).clicked(actions) {
            if self.view_matches.binary_search(&self.view_index).is_ok()
                && let Some(name) = self
                    .workspace
                    .views
                    .get(self.view_index)
                    .map(|v| v.name.clone())
            {
                self.workspace.delete_view(&name);
            }
            self.view_index = self
                .view_index
                .min(self.workspace.views.len().saturating_sub(1));
            return None;
        }
        if self.view.button(cx, ids!(rename_view)).clicked(actions) {
            let name = self.view.text_input(cx, ids!(rename_name)).text();
            if self.view_matches.binary_search(&self.view_index).is_ok()
                && let Some(old) = self
                    .workspace
                    .views
                    .get(self.view_index)
                    .map(|v| v.name.clone())
            {
                self.workspace.rename_view(&old, name);
            }
            return None;
        }
        if self
            .view
            .button(cx, ids!(previous_bookmark))
            .clicked(actions)
        {
            if let Some(pos) = self
                .bookmark_matches
                .iter()
                .position(|i| *i == self.bookmark_index)
            {
                self.bookmark_index = self
                    .bookmark_matches
                    .get(pos.saturating_sub(1))
                    .copied()
                    .unwrap_or(self.bookmark_index);
            }
            return None;
        }
        if self.view.button(cx, ids!(next_bookmark)).clicked(actions) {
            if let Some(pos) = self
                .bookmark_matches
                .iter()
                .position(|i| *i == self.bookmark_index)
                && let Some(next) = self.bookmark_matches.get(pos.saturating_add(1))
            {
                self.bookmark_index = *next;
            }
            return None;
        }
        if self
            .view
            .button(cx, ids!(compare_bookmark))
            .clicked(actions)
        {
            if self
                .bookmark_matches
                .binary_search(&self.bookmark_index)
                .is_err()
            {
                return None;
            }
            return self
                .workspace
                .bookmarks
                .get(self.bookmark_index)
                .cloned()
                .map(WorkflowAction::OpenResource);
        }
        if self.view.button(cx, ids!(delete_bookmark)).clicked(actions) {
            if self
                .bookmark_matches
                .binary_search(&self.bookmark_index)
                .is_ok()
                && let Some(b) = self.workspace.bookmarks.get(self.bookmark_index).cloned()
            {
                self.workspace.unbookmark(&b);
            }
            self.bookmark_index = self
                .bookmark_index
                .min(self.workspace.bookmarks.len().saturating_sub(1));
            return None;
        }
        None
    }
    pub fn apply_saved_view(&self, index: usize) -> Option<WorkflowAction> {
        if self.view_matches.binary_search(&index).is_err() {
            return None;
        }
        self.workspace
            .views
            .get(index)
            .map(|v| WorkflowAction::ApplyFilter(v.filter.clone()))
    }
    pub fn set_status(&mut self, cx: &mut Cx, message: &str) {
        self.status_text = message.to_owned();
        self.view.label(cx, ids!(status)).set_text(cx, message);
    }
}
fn filter_summary(f: &Filter) -> String {
    let mut p = Vec::new();
    if let Some(x) = &f.account {
        p.push(format!("account {x}"));
    }
    if let Some(x) = &f.region {
        p.push(format!("region {x}"));
    }
    if let Some(x) = &f.kind {
        p.push(x.clone());
    }
    if !f.query.is_empty() {
        p.push(format!("query ‘{}’", f.query));
    }
    if let Some(t) = &f.tag {
        p.push(format!(
            "tag {}={}",
            t.key,
            t.value.as_deref().unwrap_or("<present>")
        ));
    }
    if p.is_empty() {
        "All resources".into()
    } else {
        p.join(" · ")
    }
}
fn state_path() -> PathBuf {
    let root = std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/state")))
        .unwrap_or_else(std::env::temp_dir);
    root.join("aws-inventory-v2/workspace.tsv")
}
struct TempCleanup {
    temp: PathBuf,
}
impl Drop for TempCleanup {
    fn drop(&mut self) {
        match fs::remove_file(&self.temp) {
            Ok(()) | Err(_) => {}
        }
    }
}
fn revision(text: &str) -> u64 {
    text.as_bytes()
        .iter()
        .fold(0xcbf29ce484222325u64, |hash, b| {
            (hash ^ u64::from(*b)).wrapping_mul(0x100000001b3)
        })
}
fn opt(s: String) -> Option<String> {
    if s.is_empty() { None } else { Some(s) }
}
fn enc(s: &str) -> String {
    let mut o = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            o.push(char::from(b))
        } else {
            o.push_str(&format!("%{b:02X}"))
        }
    }
    o
}
fn dec(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut o = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            if i + 2 >= b.len() {
                return None;
            }
            o.push(u8::from_str_radix(std::str::from_utf8(&b[i + 1..i + 3]).ok()?, 16).ok()?);
            i += 3
        } else {
            o.push(b[i]);
            i += 1
        }
    }
    String::from_utf8(o).ok()
}

/// Stable text export for the currently loaded page. The caller should label it
/// as loaded rows because this is not an export of every database match.
/// Export complete rows up to `max_bytes`; returns the text and row count.
pub fn export_loaded_tsv_bounded(rows: &[Row], max_bytes: usize) -> (String, usize) {
    let mut s = String::from(
        "account\tregion\tkind\tid\tname\tresource_key\tfirst_seen_ms\tlast_changed_ms\ttags\n",
    );
    let mut count = 0;
    for r in rows {
        let tags = r
            .tags
            .iter()
            .map(|t| format!("{}={}", t.key, t.value))
            .collect::<Vec<_>>()
            .join("; ");
        let cells = [
            r.account.clone(),
            r.region.clone(),
            r.kind.clone(),
            r.id.clone(),
            r.name.clone(),
            r.key.clone(),
            r.first_seen_ms.map(|x| x.to_string()).unwrap_or_default(),
            r.last_changed_ms.map(|x| x.to_string()).unwrap_or_default(),
            tags,
        ];
        let line = format!(
            "{}\n",
            cells
                .iter()
                .map(|x| x.replace(['\t', '\n', '\r'], " "))
                .collect::<Vec<_>>()
                .join("\t")
        );
        if s.len().saturating_add(line.len()) > max_bytes {
            break;
        }
        s.push_str(&line);
        count += 1;
    }
    (s, count)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn workspace_round_trip_keeps_tag_modes_and_bookmark_evidence() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("local/workspace.tsv");
        let mut workspace = Workspace::default();
        let mut filter = Filter::default();
        filter.tag = Some(TagFilter {
            key: "owner".into(),
            value: None,
        });
        workspace.views.push(SavedView {
            name: "tag present".into(),
            filter,
        });
        let mut empty = Filter::default();
        empty.tag = Some(TagFilter {
            key: "owner".into(),
            value: Some(String::new()),
        });
        workspace.views.push(SavedView {
            name: "empty tag".into(),
            filter: empty,
        });
        let row = Row {
            account: "123".into(),
            region: "us-east-1".into(),
            kind: "AWS::S3::Bucket".into(),
            id: "bucket/a".into(),
            name: "bucket".into(),
            key: "resource/key".into(),
            record_bytes: Some(72),
            content_hash: Some("abc123".into()),
            first_seen_ms: Some(10),
            last_changed_ms: Some(20),
            tags: vec![inventory_read::model::ResourceTag {
                key: "owner;= %é".into(),
                value: "team;= %é".into(),
            }],
            tags_truncated: false,
            tag_observation: None,
        };
        let mut bookmark = Bookmark::from(&row);
        bookmark.tags_complete = true;
        workspace.bookmarks.push(bookmark);
        workspace.generation = 3;
        workspace.persist_to(&path).unwrap();
        let loaded = Workspace::load_from(&path);
        assert_eq!(loaded, workspace);
    }
}

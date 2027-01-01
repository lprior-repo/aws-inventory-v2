mod panel;

use crate::data::{Filter, Row};
use inventory_read::model::TagFilter;
use std::ffi::OsString;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

pub use panel::{WorkflowAction, WorkflowPanel};

pub fn script_mod(vm: &mut makepad_widgets::ScriptVm) {
    panel::script_mod(vm);
}
static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavedView {
    pub name: String,
    pub filter: Filter,
}

pub const EMPTY_NAME_REASON: &str = "Name the filter before saving.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveOutcome {
    Created,
    Updated,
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
                .as_ref()
                .is_some_and(|o| o.coverage == inventory_core::inventory::TagCoverage::Complete)
                && !r.tags_truncated,
        }
    }
}
impl Bookmark {
    pub fn identity(&self) -> (&str, &str, &str, &str) {
        (&self.account, &self.region, &self.kind, &self.id)
    }
    pub fn is_observation_of(&self, row: &Row) -> bool {
        self.identity() == (&row.account, &row.region, &row.kind, &row.id)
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
    pub fn reload(&mut self) {
        self.reload_from(&state_path());
    }
    pub fn reload_from(&mut self, path: &Path) {
        *self = Self::load_from(path);
    }
    pub fn load_from(path: &Path) -> Self {
        if fs::metadata(path).is_ok_and(|m| m.len() > 2 * 1024 * 1024) {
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
            && !text.starts_with("# local CMDB investigation state v3\n")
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
        let multi_tag = text.starts_with("# local CMDB investigation state v3\n");
        let mut lines = text.lines();
        for line in lines.by_ref().take(5001) {
            if out.views.len().saturating_add(out.bookmarks.len()) >= 5000 {
                out.storage_error = Some("Only the first 5,000 saved items were loaded.".into());
                out.load_blocked = true;
                break;
            }
            let count_before = out.views.len().saturating_add(out.bookmarks.len());
            let f: Vec<_> = line.split('\t').collect();
            match f.first().copied() {
                Some(
                    "# local CMDB investigation state v1"
                    | "# local CMDB investigation state v2"
                    | "# local CMDB investigation state v3",
                ) => {}
                Some("view") if f.len() == 8 || f.len() == 9 || (multi_tag && f.len() == 10) => {
                    use crate::data::RecordClass;
                    let class = match f.get(8).copied() {
                        None => Some(RecordClass::Deployed),
                        Some("Deployed") if multi_tag => Some(RecordClass::Deployed),
                        Some("Hide benchmarks") => Some(RecordClass::WithoutBenchmarks),
                        Some("All records") => Some(RecordClass::All),
                        Some("Excluded") => Some(RecordClass::Excluded),
                        Some("Unclassified") => Some(RecordClass::Unknown),
                        _ => None,
                    };
                    let (tag, tag_valid) = match (
                        field(&f, 6).strip_prefix('S').and_then(dec),
                        field(&f, 7).strip_prefix('S').and_then(dec),
                    ) {
                        (Some(k), Some(v)) if !k.is_empty() => (
                            Some(TagFilter {
                                key: k,
                                value: Some(v),
                            }),
                            true,
                        ),
                        (Some(k), None) if !k.is_empty() && field(&f, 7) == "N" => (
                            Some(TagFilter {
                                key: k,
                                value: None,
                            }),
                            true,
                        ),
                        _ if field(&f, 6) == "N" && field(&f, 7) == "N" => (None, true),
                        _ => (None, false),
                    };
                    if let (Some(name), Some(account), Some(region), Some(kind), Some(query)) = (
                        dec(field(&f, 1)),
                        dec(field(&f, 2)),
                        dec(field(&f, 3)),
                        dec(field(&f, 4)),
                        dec(field(&f, 5)),
                    ) && tag_valid
                        && let Some(present_class) = class
                        && let Some(required_tags) = decode_required_tags(f.get(9).copied())
                    {
                        out.generation = out.generation.saturating_add(1);
                        out.views.push(SavedView {
                            name,
                            filter: Filter {
                                class: present_class,
                                account: opt(account),
                                region: opt(region),
                                kind: opt(kind),
                                query,
                                tag,
                                required_tags,
                            },
                        })
                    }
                }
                Some("bookmark") if f.len() == 11 || f.len() == 12 => {
                    let parsed_tags = if field(&f, 10).is_empty() {
                        Some(Vec::new())
                    } else {
                        field(&f, 10)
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
                        Some(record_bytes),
                        Some(hash),
                        Some(first_seen_ms),
                        Some(last_changed_ms),
                        Some(tags),
                        Some(tags_complete),
                    ) = (
                        dec(field(&f, 1)),
                        dec(field(&f, 2)),
                        dec(field(&f, 3)),
                        dec(field(&f, 4)),
                        dec(field(&f, 5)),
                        dec(field(&f, 6)).and_then(|s| optional_number::<usize>(&s)),
                        dec(field(&f, 7)),
                        dec(field(&f, 8)).and_then(|s| optional_number::<i64>(&s)),
                        dec(field(&f, 9)).and_then(|s| optional_number::<i64>(&s)),
                        parsed_tags,
                        if f.len() == 12 {
                            dec(field(&f, 11)).and_then(|s| match s.as_str() {
                                "true" => Some(true),
                                "false" => Some(false),
                                _ => None,
                            })
                        } else {
                            Some(false)
                        },
                    ) {
                        out.generation = out.generation.saturating_add(1);
                        out.bookmarks.push(Bookmark {
                            account,
                            region,
                            kind,
                            id,
                            name,
                            record_bytes,
                            content_hash: opt(hash),
                            first_seen_ms,
                            last_changed_ms,
                            tags,
                            tags_complete,
                        })
                    }
                }
                Some("bookmark") if f.len() == 6 => {
                    if let (Some(account), Some(region), Some(kind), Some(id), Some(name)) = (
                        dec(field(&f, 1)),
                        dec(field(&f, 2)),
                        dec(field(&f, 3)),
                        dec(field(&f, 4)),
                        dec(field(&f, 5)),
                    ) {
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
            if out.views.len().saturating_add(out.bookmarks.len()) == count_before
                && (f.first() == Some(&"view") || f.first() == Some(&"bookmark"))
            {
                out.storage_error = Some(
                    "Saved workspace contains a malformed record; loaded data is read-only.".into(),
                );
                out.load_blocked = true;
                break;
            }
        }
        if !out.load_blocked && lines.next().is_some() {
            out.storage_error =
                Some("Saved workspace exceeds 5,001 lines; loaded data is read-only.".into());
            out.load_blocked = true;
        }
        out
    }
    pub fn is_blocked(&self) -> bool {
        self.load_blocked
    }
    pub fn save_view(
        &mut self,
        name: impl Into<String>,
        filter: Filter,
    ) -> Result<SaveOutcome, String> {
        self.save_view_at(&state_path(), name, filter)
    }
    fn save_view_at(
        &mut self,
        path: &Path,
        name: impl Into<String>,
        filter: Filter,
    ) -> Result<SaveOutcome, String> {
        if self.load_blocked {
            return Err(self.blocked_reason());
        }
        let trimmed_name = name.into().trim().to_owned();
        if trimmed_name.is_empty() {
            return Err(EMPTY_NAME_REASON.into());
        }
        let existing = self.views.iter().position(|v| v.name == trimmed_name);
        if existing
            .and_then(|i| self.views.get(i))
            .is_some_and(|v| v.filter == filter)
        {
            return Ok(SaveOutcome::Updated);
        }
        self.commit_at(path, move |w| {
            match existing.and_then(|i| w.views.get_mut(i)) {
                Some(v) => v.filter = filter,
                None => w.views.push(SavedView {
                    name: trimmed_name,
                    filter,
                }),
            }
        })?;
        Ok(if existing.is_some() {
            SaveOutcome::Updated
        } else {
            SaveOutcome::Created
        })
    }
    pub fn rename_view(&mut self, old: &str, new: impl Into<String>) -> Result<bool, String> {
        if self.load_blocked {
            return Err(self.blocked_reason());
        }
        let trimmed_new = new.into().trim().to_owned();
        if trimmed_new.is_empty()
            || trimmed_new == old
            || self.views.iter().any(|v| v.name == trimmed_new)
        {
            return Ok(false);
        }
        let Some(i) = self.views.iter().position(|v| v.name == old) else {
            return Ok(false);
        };
        self.commit(move |w| {
            if let Some(view) = w.views.get_mut(i) {
                view.name = trimmed_new;
            }
        })?;
        Ok(true)
    }
    pub fn delete_view(&mut self, name: &str) -> Result<bool, String> {
        if self.load_blocked {
            return Err(self.blocked_reason());
        }
        if !self.views.iter().any(|v| v.name == name) {
            return Ok(false);
        }
        let owned_name = name.to_owned();
        self.commit(move |w| w.views.retain(|v| v.name != owned_name))?;
        Ok(true)
    }
    pub fn bookmark(&mut self, row: &Row) -> Result<bool, String> {
        self.bookmark_at(&state_path(), row)
    }
    fn bookmark_at(&mut self, path: &Path, row: &Row) -> Result<bool, String> {
        if self.load_blocked {
            return Err(self.blocked_reason());
        }
        let b = Bookmark::from(row);
        if self.bookmarks.iter().any(|x| x.identity() == b.identity()) {
            return Ok(false);
        }
        self.commit_at(path, move |w| w.bookmarks.push(b))?;
        Ok(true)
    }
    pub fn unbookmark(&mut self, b: &Bookmark) -> Result<bool, String> {
        if self.load_blocked {
            return Err(self.blocked_reason());
        }
        if !self.bookmarks.iter().any(|x| x.identity() == b.identity()) {
            return Ok(false);
        }
        let target = b.clone();
        self.commit(move |w| w.bookmarks.retain(|x| x.identity() != target.identity()))?;
        Ok(true)
    }
    fn blocked_reason(&self) -> String {
        self.storage_error
            .clone()
            .unwrap_or_else(|| "saved workspace was not fully loaded; reload before saving".into())
    }
    fn commit(&mut self, change: impl FnOnce(&mut Self)) -> Result<(), String> {
        self.commit_at(&state_path(), change)
    }
    fn commit_at(&mut self, path: &Path, change: impl FnOnce(&mut Self)) -> Result<(), String> {
        if self.load_blocked {
            return Err(self.blocked_reason());
        }
        let before_views = self.views.clone();
        let before_bookmarks = self.bookmarks.clone();
        change(self);
        self.generation = self.generation.saturating_add(1);
        match self.persist_to(path) {
            Ok(()) => {
                self.storage_error = None;
                Ok(())
            }
            Err(e) => {
                self.views = before_views;
                self.bookmarks = before_bookmarks;
                self.generation = self.generation.saturating_add(1);
                if e.kind() == io::ErrorKind::AlreadyExists {
                    self.load_blocked = true;
                }
                let reason = e.to_string();
                self.storage_error = Some(reason.clone());
                Err(reason)
            }
        }
    }
    pub fn persist_to(&mut self, path: &Path) -> io::Result<()> {
        if self.load_blocked {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "saved workspace was not fully loaded; reload before saving",
            ));
        }
        let mut data = if self
            .views
            .iter()
            .any(|v| !v.filter.required_tags.is_empty())
        {
            String::from("# local CMDB investigation state v3\n")
        } else {
            String::from("# local CMDB investigation state v2\n")
        };
        for v in &self.views {
            let f = &v.filter;
            // Keep the v2/v3 file token independent of the displayed class name.
            let class = match f.class {
                crate::data::RecordClass::Deployed => "Deployed",
                crate::data::RecordClass::WithoutBenchmarks => "Hide benchmarks",
                crate::data::RecordClass::All => "All records",
                crate::data::RecordClass::Excluded => "Excluded",
                crate::data::RecordClass::Unknown => "Unclassified",
            };
            let (k, val) = f.tag.as_ref().map_or(("N".into(), "N".into()), |t| {
                (
                    format!("S{}", enc(&t.key)),
                    t.value
                        .as_ref()
                        .map_or("N".into(), |x| format!("S{}", enc(x))),
                )
            });
            data.push_str(&format!(
                "view\t{}\t{}\t{}\t{}\t{}\t{}\t{}{}\n",
                enc(&v.name),
                enc(f.account.as_deref().unwrap_or("")),
                enc(f.region.as_deref().unwrap_or("")),
                enc(f.kind.as_deref().unwrap_or("")),
                enc(&f.query),
                k,
                val,
                if !f.required_tags.is_empty() {
                    let tags = f
                        .required_tags
                        .iter()
                        .map(|tag| {
                            let key = enc(&tag.key);
                            match &tag.value {
                                Some(value) => format!("{key}={}", enc(value)),
                                None => key,
                            }
                        })
                        .collect::<Vec<_>>()
                        .join(";");
                    format!("\t{class}\t{tags}")
                } else if f.class == crate::data::RecordClass::Deployed {
                    String::new()
                } else {
                    format!("\t{class}")
                }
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
                b.record_bytes.map_or_else(String::new, |x| x.to_string()),
                enc(b.content_hash.as_deref().unwrap_or("")),
                b.first_seen_ms.map_or_else(String::new, |x| x.to_string()),
                b.last_changed_ms
                    .map_or_else(String::new, |x| x.to_string()),
                tags,
                b.tags_complete
            ));
        }
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        if self.views.len().saturating_add(self.bookmarks.len()) > 5000
            || data.len() > 2 * 1024 * 1024
        {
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
        if fs::metadata(path).is_ok_and(|m| m.len() > 2 * 1024 * 1024) {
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
    let current_complete = current
        .tag_observation
        .as_ref()
        .is_some_and(|o| o.coverage == inventory_core::inventory::TagCoverage::Complete)
        && !current.tags_truncated;
    if !bookmark.tags_complete || !current_complete {
        properties.push(
            "Tag comparison unavailable: one observation is incomplete or unobserved.".into(),
        );
    } else {
        use std::collections::HashSet;

        let now: HashSet<(&str, &str)> = current
            .tags
            .iter()
            .map(|tag| (tag.key.as_str(), tag.value.as_str()))
            .collect();
        let before: HashSet<(&str, &str)> = bookmark
            .tags
            .iter()
            .map(|(key, value)| (key.as_str(), value.as_str()))
            .collect();
        for (k, v) in &bookmark.tags {
            if !now.contains(&(k.as_str(), v.as_str())) {
                properties.push(format!("Tag removed/changed: {k}={v}"));
            }
        }
        for tag in &current.tags {
            if !before.contains(&(tag.key.as_str(), tag.value.as_str())) {
                properties.push(format!("Tag added/changed: {}={}", tag.key, tag.value));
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
fn state_path() -> PathBuf {
    state_path_from(|name| std::env::var_os(name))
}
fn state_path_from(variable: impl Fn(&str) -> Option<OsString>) -> PathBuf {
    let root = variable("XDG_STATE_HOME")
        .map(PathBuf::from)
        .or_else(|| variable("HOME").map(|h| PathBuf::from(h).join(".local/state")))
        .or_else(|| variable("LOCALAPPDATA").map(PathBuf::from))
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
fn decode_required_tags(field: Option<&str>) -> Option<Vec<TagFilter>> {
    let Some(present_field) = field else {
        return Some(Vec::new());
    };
    present_field
        .split(';')
        .map(|pair| {
            let (key, value) = match pair.split_once('=') {
                Some((key, value)) => (dec(key)?, Some(dec(value)?)),
                None => (dec(pair)?, None),
            };
            (!key.is_empty()).then_some(TagFilter { key, value })
        })
        .collect()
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
fn field<'a>(fields: &[&'a str], index: usize) -> &'a str {
    fields.get(index).copied().unwrap_or_default()
}

fn optional_number<T: std::str::FromStr>(s: &str) -> Option<Option<T>> {
    if s.is_empty() {
        Some(None)
    } else {
        s.parse().ok().map(Some)
    }
}

fn dec(s: &str) -> Option<String> {
    let mut bytes = s.bytes();
    let mut decoded = Vec::new();
    while let Some(byte) = bytes.next() {
        if byte == b'%' {
            let digits = [bytes.next()?, bytes.next()?];
            decoded.push(u8::from_str_radix(std::str::from_utf8(&digits).ok()?, 16).ok()?);
        } else {
            decoded.push(byte);
        }
    }
    String::from_utf8(decoded).ok()
}

pub fn export_loaded_tsv_bounded(rows: &[Row], max_bytes: usize) -> (String, usize) {
    let mut s = String::from(
        "account\tregion\tkind\tid\tname\tresource_key\tfirst_seen_ms\tlast_changed_ms\ttags\n",
    );
    let mut count: usize = 0;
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
            r.first_seen_ms.map_or_else(String::new, |x| x.to_string()),
            r.last_changed_ms
                .map_or_else(String::new, |x| x.to_string()),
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
        if crate::tsv_budget::exceeds(s.len(), line.len(), max_bytes) {
            break;
        }
        s.push_str(&line);
        count = count.saturating_add(1);
    }
    (s, count)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn state_path_with(variables: &[(&str, &str)]) -> PathBuf {
        state_path_from(|name| {
            variables
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| OsString::from(value))
        })
    }
    #[test]
    fn given_only_the_windows_app_data_folder_when_the_state_path_is_chosen_then_it_is_used() {
        assert_eq!(
            state_path_with(&[("LOCALAPPDATA", "/app-data")]),
            PathBuf::from("/app-data/aws-inventory-v2/workspace.tsv")
        );
    }
    #[test]
    fn given_unix_state_folders_when_the_state_path_is_chosen_then_they_win_over_app_data() {
        let home = ("HOME", "/home/user");
        let app_data = ("LOCALAPPDATA", "/app-data");
        assert_eq!(
            state_path_with(&[("XDG_STATE_HOME", "/state"), home, app_data]),
            PathBuf::from("/state/aws-inventory-v2/workspace.tsv")
        );
        assert_eq!(
            state_path_with(&[home, app_data]),
            PathBuf::from("/home/user/.local/state/aws-inventory-v2/workspace.tsv")
        );
    }
    #[test]
    fn workspace_rejects_an_unread_tail_without_overwriting_disk() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("workspace.tsv");
        let fixture = |comments: usize| {
            format!(
                "# local CMDB investigation state v2\nview\tfirst\t\t\t\t\tN\tN\n{}view\tlast\t\t\t\t\tN\tN\n",
                "# ignored\n".repeat(comments)
            )
        };

        let at_limit = fixture(4998);
        assert_eq!(at_limit.lines().count(), 5001);
        fs::write(&path, &at_limit)?;
        let mut complete = Workspace::load_from(&path);
        assert!(!complete.load_blocked);
        assert_eq!(complete.views.len(), 2);
        complete.persist_to(&path)?;

        let over_limit = fixture(4999);
        assert_eq!(over_limit.lines().count(), 5002);
        fs::write(&path, &over_limit)?;
        let mut prefix = Workspace::load_from(&path);
        assert!(prefix.load_blocked);
        assert!(prefix.storage_error.is_some());
        assert_eq!(prefix.views.len(), 1);
        prefix.views.push(SavedView {
            name: "unrelated".into(),
            filter: Filter::default(),
        });
        assert_eq!(
            prefix.persist_to(&path).err().map(|e| e.kind()),
            Some(io::ErrorKind::InvalidData)
        );
        assert_eq!(fs::read_to_string(&path)?, over_limit);
        Ok(())
    }

    #[test]
    fn workspace_round_trip_keeps_tag_modes_and_bookmark_evidence() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("local/workspace.tsv");
        let mut workspace = Workspace::default();
        workspace.views.push(SavedView {
            name: "tag present".into(),
            filter: Filter {
                tag: Some(TagFilter {
                    key: "owner".into(),
                    value: None,
                }),
                ..Filter::default()
            },
        });
        workspace.views.push(SavedView {
            name: "empty tag".into(),
            filter: Filter {
                tag: Some(TagFilter {
                    key: "owner".into(),
                    value: Some(String::new()),
                }),
                ..Filter::default()
            },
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
        workspace.persist_to(&path)?;
        let loaded = Workspace::load_from(&path);
        if loaded == workspace {
            Ok(())
        } else {
            Err(io::Error::other(format!(
                "round trip changed the workspace: {loaded:?} != {workspace:?}"
            )))
        }
    }

    #[test]
    fn given_a_saved_view_when_round_tripped_then_its_filter_comes_back_unchanged() -> io::Result<()>
    {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("local/workspace.tsv");
        let filter = Filter {
            class: crate::data::RecordClass::Excluded,
            account: Some("123".into()),
            region: Some("us-east-1".into()),
            kind: Some("AWS::EC2::Instance".into()),
            query: "checkout".into(),
            tag: None,
            required_tags: vec![],
        };
        let mut workspace = Workspace::default();
        workspace.views.push(SavedView {
            name: "checkout".into(),
            filter: filter.clone(),
        });
        workspace.persist_to(&path)?;
        let loaded = Workspace::load_from(&path);
        assert_eq!(loaded.views, workspace.views);
        Ok(())
    }

    #[test]
    fn saved_drills_preserve_exact_and_presence_tags_without_changing_single_tag_views()
    -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("workspace.tsv");
        let mut workspace = Workspace::default();
        for class in [
            crate::data::RecordClass::Deployed,
            crate::data::RecordClass::WithoutBenchmarks,
        ] {
            let mut filter = Filter {
                class,
                ..Filter::default()
            };
            for (key, value) in [
                ("team;=ß", Some("a=b;c")),
                ("stage", None),
                ("empty", Some("")),
                ("last", Some("one")),
            ] {
                filter.refine_tag(TagFilter {
                    key: key.to_owned(),
                    value: value.map(str::to_owned),
                });
            }
            workspace.views.push(SavedView {
                name: class.label().to_owned(),
                filter,
            });
        }
        workspace.views.push(SavedView {
            name: "simple".into(),
            filter: Filter::default(),
        });
        workspace.persist_to(&path)?;
        let loaded = Workspace::load_from(&path);
        assert!(!loaded.is_blocked());
        assert_eq!(loaded.views, workspace.views);
        Ok(())
    }

    #[test]
    fn compare_reports_no_changes_for_identical_complete_observations() {
        let row = row_with_id("bucket/a");
        let observed = Row {
            tag_observation: Some(inventory_read::model::StoredTagObservation {
                coverage: inventory_core::inventory::TagCoverage::Complete,
                observed_at_ms: 0,
                last_complete_at_ms: None,
                sweep_id: "ui-fixture".into(),
                scope_key: None,
            }),
            tags: vec![inventory_read::model::ResourceTag {
                key: "owner".into(),
                value: "team-a".into(),
            }],
            ..row.clone()
        };
        let bookmark = Bookmark::from(&observed);
        assert!(bookmark.tags_complete);
        let diff = compare(&bookmark, &observed);
        assert!(diff.lifecycle.is_empty());
        assert!(diff.properties.is_empty());
        assert!(diff.identity.contains("123"));
        assert!(diff.identity.contains("bucket/a"));
    }

    #[test]
    fn compare_notes_incomplete_tag_evidence_when_observation_missing() {
        let row = row_with_id("bucket/a");
        let bookmark = Bookmark::from(&row);
        let mut row2 = row_with_id("bucket/a");
        row2.tags.push(inventory_read::model::ResourceTag {
            key: "new".into(),
            value: "added".into(),
        });
        let diff = compare(&bookmark, &row2);
        assert!(
            diff.properties
                .iter()
                .any(|p| p.contains("incomplete or unobserved")),
            "should note incomplete tag evidence"
        );
    }

    #[test]
    fn compare_preserves_tag_change_order_and_duplicate_reports() {
        let row = Row {
            tag_observation: Some(inventory_read::model::StoredTagObservation {
                coverage: inventory_core::inventory::TagCoverage::Complete,
                observed_at_ms: 0,
                last_complete_at_ms: None,
                sweep_id: "ui-fixture".into(),
                scope_key: None,
            }),
            tags: vec![
                inventory_read::model::ResourceTag {
                    key: "added".into(),
                    value: "3".into(),
                },
                inventory_read::model::ResourceTag {
                    key: "added".into(),
                    value: "3".into(),
                },
                inventory_read::model::ResourceTag {
                    key: "a".into(),
                    value: "2".into(),
                },
            ],
            ..row_with_id("bucket/a")
        };
        let mut bookmark = Bookmark::from(&row);
        bookmark.tags_complete = true;
        bookmark.tags = vec![
            ("a".into(), "1".into()),
            ("missing".into(), "2".into()),
            ("missing".into(), "2".into()),
            ("a".into(), "1".into()),
        ];

        let expected: Vec<String> = [
            "Tag removed/changed: a=1",
            "Tag removed/changed: missing=2",
            "Tag removed/changed: missing=2",
            "Tag removed/changed: a=1",
            "Tag added/changed: added=3",
            "Tag added/changed: added=3",
            "Tag added/changed: a=2",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect();
        assert_eq!(compare(&bookmark, &row).properties, expected);
    }

    fn row_with_id(id: &str) -> Row {
        Row {
            account: "123".into(),
            region: "us-east-1".into(),
            kind: "AWS::S3::Bucket".into(),
            id: id.into(),
            name: id.into(),
            key: format!("key/{}", id),
            record_bytes: None,
            content_hash: None,
            first_seen_ms: None,
            last_changed_ms: None,
            tags: vec![],
            tags_truncated: false,
            tag_observation: None,
        }
    }

    #[test]
    fn export_loaded_tsv_bounded_limits_total_bytes_and_reports_rows() -> io::Result<()> {
        let mut row1 = row_with_id("id1");
        row1.account = "111".into();
        row1.region = "r1".into();
        let mut row2 = row_with_id("id2");
        row2.account = "222".into();
        row2.region = "r2".into();
        let rows = vec![row1, row2];
        let (text, count) = export_loaded_tsv_bounded(&rows, 4096);
        assert_eq!(count, 2);
        let second = "222\tr2\tAWS::S3::Bucket\tid2\tid2\tkey/id2\t\t\t\n";
        let first = "111\tr1\tAWS::S3::Bucket\tid1\tid1\tkey/id1\t\t\t\n";
        assert!(
            text.ends_with(&format!("{first}{second}")),
            "both rows: {text}"
        );
        assert!(text.starts_with("account\tregion\tkind\tid\tname\tresource_key"));
        let second_row_start = text
            .find(second)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "second row missing"))?;
        let one_row_budget = second_row_start
            .saturating_add(second.len())
            .saturating_sub(1);
        let (one_row, one) = export_loaded_tsv_bounded(&rows, one_row_budget);
        assert_eq!(one, 1);
        assert!(one_row.ends_with(first));
        assert_eq!(one_row.len(), second_row_start);
        let (header_only, none) = export_loaded_tsv_bounded(&rows, 20);
        assert_eq!(none, 0);
        assert!(header_only.starts_with("account\tregion"));
        Ok(())
    }

    #[test]
    fn enc_dec_round_trips_special_characters_in_tag_keys_and_values() -> io::Result<()> {
        let original = "owner;= %é";
        let encoded = enc(original);
        assert!(encoded.contains("%3B"));
        assert!(encoded.contains("%3D"));
        assert!(encoded.contains("%25"));
        let decoded = dec(&encoded)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "decode failed"))?;
        assert_eq!(decoded, original);
        Ok(())
    }

    #[test]
    fn given_an_existing_view_name_when_saved_again_then_outcome_is_updated_not_created()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("workspace.tsv");
        let mut workspace = Workspace::default();
        let east = Filter {
            region: Some("us-east-1".into()),
            ..Filter::default()
        };
        let west = Filter {
            region: Some("us-west-2".into()),
            ..Filter::default()
        };
        assert_eq!(
            workspace.save_view_at(&path, "Regional", east)?,
            SaveOutcome::Created
        );
        assert_eq!(
            workspace.save_view_at(&path, "Regional", west)?,
            SaveOutcome::Updated
        );
        assert_eq!(workspace.views.len(), 1);
        assert_eq!(
            workspace
                .views
                .first()
                .and_then(|v| v.filter.region.as_deref()),
            Some("us-west-2")
        );
        Ok(())
    }

    fn bookmark_line(size: &str, complete: &str) -> String {
        [
            "bookmark",
            "aws",
            "us-east-1",
            "ec2",
            "i-1",
            "web",
            size,
            "",
            "10",
            "20",
            "",
            complete,
        ]
        .join("\t")
    }

    #[test]
    fn given_a_valid_bookmark_line_then_its_size_and_completeness_load() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("workspace.tsv");
        fs::write(
            &path,
            format!(
                "# local CMDB investigation state v2\n{}\n",
                bookmark_line("72", "true")
            ),
        )?;
        let workspace = Workspace::load_from(&path);
        assert!(!workspace.is_blocked());
        let bookmark = workspace
            .bookmarks
            .first()
            .ok_or_else(|| io::Error::other("the valid bookmark did not load"))?;
        assert_eq!(bookmark.record_bytes, Some(72));
        assert!(bookmark.tags_complete);
        Ok(())
    }

    #[test]
    fn given_a_bookmark_with_a_malformed_size_then_the_store_is_blocked_and_the_file_is_kept()
    -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("workspace.tsv");
        let text = format!(
            "# local CMDB investigation state v2\n{}\n",
            bookmark_line("BAD", "true")
        );
        fs::write(&path, &text)?;
        let mut workspace = Workspace::load_from(&path);
        assert!(workspace.is_blocked());
        assert!(workspace.bookmarks.is_empty());
        assert!(
            workspace
                .save_view_at(&path, "East", Filter::default())
                .is_err()
        );
        assert_eq!(fs::read_to_string(&path)?, text);
        Ok(())
    }

    #[test]
    fn given_a_bookmark_with_an_unknown_completeness_then_the_store_is_blocked() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("workspace.tsv");
        fs::write(
            &path,
            format!(
                "# local CMDB investigation state v2\n{}\n",
                bookmark_line("72", "yes")
            ),
        )?;
        let workspace = Workspace::load_from(&path);
        assert!(workspace.is_blocked());
        assert!(workspace.bookmarks.is_empty());
        Ok(())
    }

    #[test]
    fn given_a_blocked_store_when_a_view_is_saved_then_nothing_is_added_and_the_reason_is_returned()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("workspace.tsv");
        fs::write(&path, "not a workspace\n")?;
        let mut workspace = Workspace::load_from(&path);
        assert!(workspace.is_blocked());
        let reason = workspace
            .save_view_at(&path, "East", Filter::default())
            .err()
            .ok_or_else(|| io::Error::other("a blocked store accepted a save"))?;
        assert!(reason.contains("unrecognized"), "reason: {reason}");
        assert!(workspace.views.is_empty());
        assert_eq!(fs::read_to_string(&path)?, "not a workspace\n");
        Ok(())
    }

    #[test]
    fn given_a_blocked_store_when_a_bookmark_is_added_then_nothing_is_added()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("workspace.tsv");
        fs::write(&path, "not a workspace\n")?;
        let mut workspace = Workspace::load_from(&path);
        let row = row_with_id("bucket/a");
        assert!(workspace.bookmark_at(&path, &row).is_err());
        assert!(workspace.bookmarks.is_empty());
        Ok(())
    }

    #[test]
    fn given_a_blocked_store_when_the_file_becomes_readable_again_then_reload_unblocks_it()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("workspace.tsv");
        fs::write(&path, "# local CMDB investigation state v2\n")?;
        let mut workspace = Workspace::load_from(&path);
        fs::write(
            &path,
            "# local CMDB investigation state v2\nview\tother\t\t\t\t\tN\tN\n",
        )?;
        assert!(
            workspace
                .save_view_at(&path, "East", Filter::default())
                .is_err()
        );
        assert!(workspace.is_blocked());
        assert!(workspace.views.is_empty());
        let mut reloaded = Workspace::load_from(&path);
        assert!(!reloaded.is_blocked());
        assert_eq!(reloaded.views.len(), 1);
        reloaded.save_view_at(&path, "East", Filter::default())?;
        assert_eq!(reloaded.views.len(), 2);
        Ok(())
    }

    #[test]
    fn given_a_blocked_store_when_reloaded_after_the_file_is_fixed_then_it_is_no_longer_blocked()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("workspace.tsv");
        fs::write(&path, "not a workspace\n")?;
        let mut workspace = Workspace::load_from(&path);
        assert!(workspace.is_blocked());
        fs::write(&path, "# local CMDB investigation state v2\n")?;
        workspace.reload_from(&path);
        assert!(!workspace.is_blocked());
        assert!(workspace.storage_error.is_none());
        assert_eq!(
            workspace.save_view_at(&path, "East", Filter::default())?,
            SaveOutcome::Created
        );
        Ok(())
    }

    #[test]
    fn given_a_padded_name_when_saved_then_the_stored_name_is_trimmed()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("workspace.tsv");
        let mut workspace = Workspace::default();
        workspace.save_view_at(&path, "  East  ", Filter::default())?;
        assert_eq!(
            workspace.views.first().map(|v| v.name.as_str()),
            Some("East")
        );
        Ok(())
    }

    #[test]
    fn given_a_blank_name_when_saved_then_the_empty_name_reason_is_returned()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("workspace.tsv");
        let mut workspace = Workspace::default();
        let reason = workspace
            .save_view_at(&path, "   ", Filter::default())
            .err()
            .ok_or_else(|| io::Error::other("a blank name was saved"))?;
        assert_eq!(reason, EMPTY_NAME_REASON);
        assert!(workspace.views.is_empty());
        Ok(())
    }
}

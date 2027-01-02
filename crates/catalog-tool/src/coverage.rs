use std::{
    collections::BTreeMap,
    fmt::{self, Write as _},
    fs, io,
    path::{Path, PathBuf},
};

use thiserror::Error;

use crate::hash::sha256_hex;
use crate::report::{self, ReportError, ReportMode};

pub const REPORT_PATH: &str = "catalog/coverage-denominator.report";

const MODELS: &str = "catalog/aws-models.report";
const PLANS: &str = "catalog/aws-plans.report";
const CLASSES: &str = "catalog/aws-classes.report";
const OVERLAY: &str = "catalog/aws-overlay.report";
const OWNER_TABLE: &str = "catalog/cloudcontrol-resources.toml";

#[derive(Debug, Error)]
pub enum Error {
    #[error(transparent)]
    Report(#[from] ReportError),

    #[error("{file}: {source}")]
    Io { file: PathBuf, source: io::Error },

    #[error("{file}: {message}")]
    Invalid { file: &'static str, message: String },

    #[error("funnel {funnel}: stage {stage} exceeds the stage before it")]
    NotMonotone { funnel: &'static str, stage: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Count {
    Recorded(u64),
    NotRecorded,
}

impl fmt::Display for Count {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Recorded(count) => write!(f, "{count}"),
            Self::NotRecorded => f.write_str("not_recorded"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stage {
    pub name: String,
    pub count: Count,
}

impl Stage {
    fn recorded(name: impl Into<String>, count: u64) -> Self {
        Self {
            name: name.into(),
            count: Count::Recorded(count),
        }
    }

    fn not_recorded(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            count: Count::NotRecorded,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Funnel {
    pub name: &'static str,
    pub stages: Vec<Stage>,
    pub excluded: Vec<Stage>,
    pub notes: Vec<Stage>,
    pub basis: Vec<String>,
}

impl Funnel {
    #[must_use]
    pub fn first_violation(&self) -> Option<&str> {
        let mut previous = u64::MAX;
        for stage in &self.stages {
            let Count::Recorded(count) = stage.count else {
                continue;
            };
            if count > previous {
                return Some(&stage.name);
            }
            previous = count;
        }
        None
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub digest: String,
    pub inputs: Vec<(&'static str, String)>,
    pub funnels: Vec<Funnel>,
}

impl Report {
    pub fn render(&self) -> Result<String, ReportError> {
        let mut text = String::new();
        writeln!(
            text,
            "# coverage denominator; counts are read from committed catalog artifacts"
        )?;
        writeln!(text, "catalog-digest sha256:{}", self.digest)?;
        for (path, sha256) in &self.inputs {
            writeln!(text, "input {path} sha256:{sha256}")?;
        }
        for funnel in &self.funnels {
            writeln!(text, "funnel {}", funnel.name)?;
            for stage in &funnel.stages {
                writeln!(text, "stage {} {}", stage.name, stage.count)?;
            }
            for stage in &funnel.excluded {
                writeln!(text, "excluded {} {}", stage.name, stage.count)?;
            }
            for stage in &funnel.notes {
                writeln!(text, "note {} {}", stage.name, stage.count)?;
            }
            for basis in &funnel.basis {
                writeln!(text, "basis {basis}")?;
            }
        }
        Ok(text)
    }
}

pub fn run(root: &Path, mode: ReportMode) -> Result<(), Error> {
    let text = build(root)?.render()?;
    report::publish(&root.join(REPORT_PATH), &text, mode)?;
    Ok(())
}

pub fn build(root: &Path) -> Result<Report, Error> {
    let models = Input::load(root, MODELS)?;
    let plans = Input::load(root, PLANS)?;
    let classes = Input::load(root, CLASSES)?;
    let overlay = Input::load(root, OVERLAY)?;
    let owner_table = Input::load(root, OWNER_TABLE)?;

    let inputs = [&models, &plans, &classes, &overlay, &owner_table];
    let digest = digest_inputs(&inputs);

    let funnels = vec![
        operation_funnel(&models, &classes, &plans, &overlay)?,
        resource_kind_funnel(&models, &plans)?,
    ];
    for funnel in &funnels {
        if let Some(stage) = funnel.first_violation() {
            return Err(Error::NotMonotone {
                funnel: funnel.name,
                stage: stage.to_owned(),
            });
        }
    }

    Ok(Report {
        digest,
        inputs: inputs
            .iter()
            .map(|input| (input.path, input.sha256.clone()))
            .collect(),
        funnels,
    })
}

fn digest_inputs(inputs: &[&Input]) -> String {
    let manifest: String = inputs
        .iter()
        .map(|input| format!("{} {}\n", input.path, input.sha256))
        .collect();
    sha256_hex(manifest.as_bytes())
}

struct Input {
    path: &'static str,
    text: String,
    sha256: String,
}

impl Input {
    fn load(root: &Path, path: &'static str) -> Result<Self, Error> {
        let file = root.join(path);
        let bytes = fs::read(&file).map_err(|source| Error::Io {
            file: file.clone(),
            source,
        })?;
        let sha256 = sha256_hex(&bytes);
        let text = String::from_utf8(bytes).map_err(|error| Error::Io {
            file,
            source: io::Error::new(io::ErrorKind::InvalidData, error),
        })?;
        Ok(Self { path, text, sha256 })
    }

    fn invalid(&self, message: impl Into<String>) -> Error {
        Error::Invalid {
            file: self.path,
            message: message.into(),
        }
    }

    fn expect_equal(&self, what: &str, actual: u64, expected: u64) -> Result<(), Error> {
        if actual == expected {
            Ok(())
        } else {
            Err(self.invalid(format!("{what}: {actual} != {expected}")))
        }
    }
}

fn sum(values: &[u64]) -> Option<u64> {
    values
        .iter()
        .try_fold(0_u64, |total, value| total.checked_add(*value))
}

fn unrecorded_categories() -> Vec<Stage> {
    vec![
        Stage::not_recorded("unsupported"),
        Stage::not_recorded("inaccessible"),
        Stage::not_recorded("skipped"),
        Stage::not_recorded("unobserved"),
    ]
}

fn key_values(input: &Input) -> Result<BTreeMap<String, u64>, Error> {
    let mut values = BTreeMap::new();
    for line in input.text.lines() {
        let fields: Vec<&str> = line.split_whitespace().collect();
        let [key, value] = fields.as_slice() else {
            continue;
        };
        let Ok(number) = value.parse::<u64>() else {
            continue;
        };
        if values.insert((*key).to_owned(), number).is_some() {
            return Err(input.invalid(format!("duplicate key {key}")));
        }
    }
    Ok(values)
}

fn key_value(input: &Input, values: &BTreeMap<String, u64>, key: &str) -> Result<u64, Error> {
    values
        .get(key)
        .copied()
        .ok_or_else(|| input.invalid(format!("missing {key}")))
}

struct ClassCounts {
    operations: u64,
    enumerate: u64,
    expand: u64,
    denied: u64,
    unclassified: u64,
}

fn class_counts(input: &Input) -> Result<ClassCounts, Error> {
    let values = key_values(input)?;
    let counts = ClassCounts {
        operations: key_value(input, &values, "operations")?,
        enumerate: key_value(input, &values, "enumerate")?,
        expand: key_value(input, &values, "expand")?,
        denied: key_value(input, &values, "denied")?,
        unclassified: key_value(input, &values, "unclassified")?,
    };
    let partition = sum(&[
        counts.enumerate,
        counts.expand,
        counts.denied,
        counts.unclassified,
    ])
    .ok_or_else(|| input.invalid("class partition sum exceeds u64::MAX"))?;
    input.expect_equal("class partition", partition, counts.operations)?;
    Ok(counts)
}

struct OverlayCounts {
    enumerate: u64,
    expand: u64,
    denied_overlay: u64,
    denied_deny_list: u64,
    deferred: u64,
}

fn overlay_counts(input: &Input, known: u64) -> Result<OverlayCounts, Error> {
    let lines = parse_overlay_lines(input)?;
    input.expect_equal("overlay rows", lines.rows, known)?;
    validate_overlay_totals(input, &lines.counts, &lines.totals)
}

struct OverlayLines<'a> {
    counts: BTreeMap<&'a str, u64>,
    totals: BTreeMap<&'a str, u64>,
    rows: u64,
}

fn parse_overlay_lines(input: &Input) -> Result<OverlayLines<'_>, Error> {
    let mut counts: BTreeMap<&str, u64> = BTreeMap::new();
    let mut totals: BTreeMap<&str, u64> = BTreeMap::new();
    let mut rows = 0_u64;
    for line in input.text.lines() {
        let columns: Vec<&str> = line.split('\t').collect();
        match columns.as_slice() {
            ["totals", fields @ ..] => {
                record_overlay_totals(fields, &mut totals);
            }
            ["operation", _service, _name, status, detail] => {
                rows = rows
                    .checked_add(1)
                    .ok_or_else(|| input.invalid("overlay row count exceeds u64::MAX"))?;
                let key = overlay_key(input, status, detail)?;
                let entry = counts.entry(key).or_insert(0);
                *entry = entry
                    .checked_add(1)
                    .ok_or_else(|| input.invalid("overlay class row count exceeds u64::MAX"))?;
            }
            _ => {}
        }
    }
    Ok(OverlayLines {
        counts,
        totals,
        rows,
    })
}

fn record_overlay_totals<'a>(fields: &[&'a str], totals: &mut BTreeMap<&'a str, u64>) {
    for (key, value) in fields.iter().filter_map(|field| field.split_once('=')) {
        if let Ok(number) = value.parse::<u64>() {
            totals.insert(key, number);
        }
    }
}

fn overlay_key(input: &Input, status: &str, detail: &str) -> Result<&'static str, Error> {
    let class = detail.split(',').next().unwrap_or("");
    let key = match (status, class) {
        ("enumerate", "class=overlay") => "enumerate",
        ("expand", "class=overlay") => "expand",
        ("denied", "class=overlay") => "denied_overlay",
        ("denied", "class=deny-list") => "denied_deny_list",
        ("deferred", "class=overlay") => "deferred",
        _ => {
            return Err(input.invalid(format!("unknown overlay row status {status} {class}")));
        }
    };
    Ok(key)
}

fn validate_overlay_totals(
    input: &Input,
    counts: &BTreeMap<&str, u64>,
    totals: &BTreeMap<&str, u64>,
) -> Result<OverlayCounts, Error> {
    let count = |key: &str| match counts.get(key) {
        Some(count) => *count,
        None => 0,
    };
    let overlay = OverlayCounts {
        enumerate: count("enumerate"),
        expand: count("expand"),
        denied_overlay: count("denied_overlay"),
        denied_deny_list: count("denied_deny_list"),
        deferred: count("deferred"),
    };
    let total = |key: &str| {
        totals
            .get(key)
            .copied()
            .ok_or_else(|| input.invalid(format!("totals missing {key}")))
    };
    input.expect_equal(
        "totals callable_enumerate",
        total("callable_enumerate")?,
        overlay.enumerate,
    )?;
    input.expect_equal(
        "totals callable_expand",
        total("callable_expand")?,
        overlay.expand,
    )?;
    input.expect_equal(
        "totals denied_by_overlay",
        total("denied_by_overlay")?,
        overlay.denied_overlay,
    )?;
    input.expect_equal("totals deferred", total("deferred")?, overlay.deferred)?;
    Ok(overlay)
}

fn operation_funnel(
    models: &Input,
    classes: &Input,
    plans: &Input,
    overlay: &Input,
) -> Result<Funnel, Error> {
    let known = key_value(models, &key_values(models)?, "operations")?;
    let resolved_classes = class_counts(classes)?;
    models.expect_equal("classes operations", resolved_classes.operations, known)?;

    let plan_values = key_values(plans)?;
    plans.expect_equal(
        "plans operations",
        key_value(plans, &plan_values, "operations")?,
        known,
    )?;
    plans.expect_equal(
        "plans enumerate",
        key_value(plans, &plan_values, "enumerate")?,
        resolved_classes.enumerate,
    )?;
    plans.expect_equal(
        "plans expand",
        key_value(plans, &plan_values, "expand")?,
        resolved_classes.expand,
    )?;

    let resolved_overlay = overlay_counts(overlay, known)?;
    let callable = resolved_overlay
        .enumerate
        .checked_add(resolved_overlay.expand)
        .ok_or_else(|| models.invalid("callable overlay sum exceeds u64::MAX"))?;
    let excluded = sum(&[
        resolved_overlay.denied_overlay,
        resolved_overlay.denied_deny_list,
        resolved_overlay.deferred,
    ])
    .ok_or_else(|| models.invalid("excluded category sum exceeds u64::MAX"))?;
    overlay_partition(callable, excluded, known)?;
    let candidate = resolved_classes
        .enumerate
        .checked_add(resolved_classes.expand)
        .ok_or_else(|| models.invalid("candidate operations sum exceeds u64::MAX"))?;

    Ok(build_operation_funnel(
        known,
        candidate,
        callable,
        &resolved_overlay,
        &resolved_classes,
    ))
}

fn build_operation_funnel(
    known: u64,
    candidate: u64,
    callable: u64,
    overlay: &OverlayCounts,
    classes: &ClassCounts,
) -> Funnel {
    let mut excluded_stages = vec![
        Stage::recorded("denied_by_overlay", overlay.denied_overlay),
        Stage::recorded("denied_by_deny_list", overlay.denied_deny_list),
        Stage::recorded("deferred_by_overlay", overlay.deferred),
    ];
    excluded_stages.extend(unrecorded_categories());
    Funnel {
        name: "operations",
        stages: vec![
            Stage::recorded("known_operations", known),
            Stage::recorded("candidate_operations", candidate),
            Stage::recorded("callable_overlay", callable),
            Stage::not_recorded("fixture_tested"),
            Stage::not_recorded("emulator_tested"),
            Stage::not_recorded("real_aws_tested"),
        ],
        excluded: excluded_stages,
        notes: vec![
            Stage::recorded("class_denied", classes.denied),
            Stage::recorded("class_unclassified", classes.unclassified),
        ],
        basis: Vec::new(),
    }
}

fn overlay_partition(callable: u64, excluded: u64, known: u64) -> Result<(), Error> {
    match callable.checked_add(excluded) {
        Some(total) if total == known => Ok(()),
        Some(total) => Err(Error::Invalid {
            file: OVERLAY,
            message: format!("callable {callable} + excluded {excluded} = {total} != {known}"),
        }),
        None => Err(Error::Invalid {
            file: OVERLAY,
            message: format!("callable {callable} + excluded {excluded} exceeds u64::MAX"),
        }),
    }
}

fn resource_kind_funnel(models: &Input, plans: &Input) -> Result<Funnel, Error> {
    let known = key_value(models, &key_values(models)?, "resources")?;
    let plan_values = key_values(plans)?;
    plans.expect_equal(
        "plans resources",
        key_value(plans, &plan_values, "resources")?,
        known,
    )?;
    let read = key_value(plans, &plan_values, "resources_with_read")?;
    let list_and_read = key_value(plans, &plan_values, "resources_with_list_and_read")?;
    let list = key_value(plans, &plan_values, "resources_with_list")?;
    let arn = key_value(plans, &plan_values, "resources_with_arn")?;
    Ok(Funnel {
        name: "resource_kinds",
        stages: vec![
            Stage::recorded("known_resource_kinds", known),
            Stage::recorded("read_modeled", read),
            Stage::recorded("list_and_read_modeled", list_and_read),
            Stage::not_recorded("fixture_tested"),
            Stage::not_recorded("emulator_tested"),
            Stage::not_recorded("real_aws_tested"),
        ],
        excluded: unrecorded_categories(),
        notes: vec![
            Stage::recorded("list_modeled", list),
            Stage::recorded("arn_modeled", arn),
        ],
        basis: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn owner_table_bytes_are_part_of_catalog_digest() {
        let base = Input {
            path: OWNER_TABLE,
            text: String::new(),
            sha256: "first".to_owned(),
        };
        let changed = Input {
            path: OWNER_TABLE,
            text: String::new(),
            sha256: "second".to_owned(),
        };
        assert_ne!(digest_inputs(&[&base]), digest_inputs(&[&changed]));
    }

    #[test]
    fn class_partition_overflow_is_rejected_instead_of_saturating() {
        let input = Input {
            path: CLASSES,
            text: format!(
                "operations {}\nenumerate {}\nexpand 1\ndenied 0\nunclassified 0",
                u64::MAX,
                u64::MAX
            ),
            sha256: "overflow".to_owned(),
        };
        assert!(matches!(class_counts(&input), Err(Error::Invalid { .. })));
    }

    #[test]
    fn consistent_class_partition_is_accepted() {
        let input = Input {
            path: CLASSES,
            text: "operations 10\nenumerate 4\nexpand 3\ndenied 2\nunclassified 1".to_owned(),
            sha256: "consistent".to_owned(),
        };
        assert!(class_counts(&input).is_ok());
    }

    #[test]
    fn overlay_partition_rejects_saturated_equality() {
        assert!(matches!(
            overlay_partition(u64::MAX, 1, u64::MAX),
            Err(Error::Invalid { .. })
        ));
        assert!(matches!(
            overlay_partition(u64::MAX, u64::MAX, u64::MAX),
            Err(Error::Invalid { .. })
        ));
        assert!(overlay_partition(10, 5, 15).is_ok());
        assert!(matches!(
            overlay_partition(3, 5, 7),
            Err(Error::Invalid { .. })
        ));
    }

    #[test]
    fn operation_funnel_rejects_a_saturated_class_partition() {
        let models = Input {
            path: MODELS,
            text: format!("operations {}\nresources 1", u64::MAX),
            sha256: "models".to_owned(),
        };
        let classes = Input {
            path: CLASSES,
            text: format!(
                "operations {}\nenumerate {}\nexpand 1\ndenied 0\nunclassified 0",
                u64::MAX,
                u64::MAX
            ),
            sha256: "classes".to_owned(),
        };
        let plans = Input {
            path: PLANS,
            text: format!(
                "operations {}\nenumerate {}\nexpand 1\nresources 1\nresources_with_read 0\nresources_with_list_and_read 0\nresources_with_list 0\nresources_with_arn 0",
                u64::MAX,
                u64::MAX
            ),
            sha256: "plans".to_owned(),
        };
        let overlay = Input {
            path: OVERLAY,
            text: format!(
                "totals callable_enumerate={}\ncallable_expand=1\ndenied_by_overlay=0\ndeferred=0",
                u64::MAX
            ),
            sha256: "overlay".to_owned(),
        };
        assert!(matches!(
            operation_funnel(&models, &classes, &plans, &overlay),
            Err(Error::Invalid { .. })
        ));
    }
}

use self::decision::{
    admits_numeric_suffix, admits_provided_suffix, admits_runtime, admits_runtime_kind, alnum_byte,
    canonical_byte, digit_byte,
};
use super::calendar::{CalendarDate, LifecycleInputError, MilestoneKind, parse_date};

mod decision;
#[cfg(kani)]
mod proofs;
#[cfg(test)]
mod tests;

const RUNTIME_FAMILIES: &[&str] = &[
    "nodejs", "python", "java", "dotnet", "go", "ruby", "provided",
];

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct RuntimeId(String);

impl RuntimeId {
    pub fn parse(text: &str) -> Result<Self, LifecycleInputError> {
        let canonical = canonical_runtime(text);
        let configured = configured_runtime(text);
        if !admits_runtime(canonical, configured) {
            return Err(LifecycleInputError::UnsupportedRuntime);
        }
        Ok(Self(text.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LambdaMilestone {
    pub runtime: RuntimeId,
    pub kind: MilestoneKind,
    pub date: CalendarDate,
    pub source_id: String,
}

impl LambdaMilestone {
    pub fn deprecation(&self) -> Option<CalendarDate> {
        self.date_for(MilestoneKind::Deprecation)
    }

    pub fn block(&self) -> Option<CalendarDate> {
        self.date_for(MilestoneKind::Block)
    }

    fn date_for(&self, kind: MilestoneKind) -> Option<CalendarDate> {
        if self.kind == kind {
            Some(self.date)
        } else {
            None
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LambdaCalendarRow<'a> {
    pub runtime: &'a str,
    pub kind: MilestoneKind,
    pub date: &'a str,
    pub source_id: &'a str,
}

pub fn parse_lambda_milestone(
    row: &LambdaCalendarRow<'_>,
) -> Result<LambdaMilestone, LifecycleInputError> {
    let runtime = RuntimeId::parse(row.runtime)?;
    let lambda_kind = matches!(row.kind, MilestoneKind::Deprecation | MilestoneKind::Block);
    if !admits_runtime_kind(lambda_kind) {
        return Err(LifecycleInputError::UnsupportedMilestoneKind);
    }
    let date = parse_date(row.date)?;
    if row.source_id.is_empty() {
        return Err(LifecycleInputError::MissingSourceId);
    }
    Ok(LambdaMilestone {
        runtime,
        kind: row.kind,
        date,
        source_id: row.source_id.to_owned(),
    })
}

pub fn runtime_is_configured(runtime: &str) -> bool {
    admits_runtime(canonical_runtime(runtime), configured_runtime(runtime))
}

fn canonical_runtime(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(canonical_byte)
}

fn configured_runtime(text: &str) -> bool {
    RUNTIME_FAMILIES.iter().any(|family| {
        text.strip_prefix(family)
            .is_some_and(|tail| tail_ok(family, tail))
    })
}

fn tail_ok(family: &str, tail: &str) -> bool {
    if *family == "provided" {
        provided_tail_ok(tail)
    } else {
        numeric_tail_ok(tail)
    }
}

fn provided_tail_ok(tail: &str) -> bool {
    let bare = tail.is_empty();
    let segments_ok = tail.strip_prefix('.').is_some_and(provided_segments_ok);
    admits_provided_suffix(bare, segments_ok)
}

fn provided_segments_ok(segments: &str) -> bool {
    !segments.is_empty()
        && segments
            .split('.')
            .all(|part| !part.is_empty() && part.bytes().all(alnum_byte))
}

fn numeric_tail_ok(tail: &str) -> bool {
    let digit_count = tail.bytes().take_while(|byte| digit_byte(*byte)).count();
    let Some(rest) = tail.get(digit_count..) else {
        return false;
    };
    let has_dot = rest.starts_with('.');
    let digit_run = digit_count > 0 && (rest.is_empty() || has_dot);
    let segment = rest.strip_prefix('.');
    let extra_part = segment.is_some_and(|text| text.contains('.'));
    let segment_ok = segment.is_some_and(|text| !text.is_empty() && text.bytes().all(alnum_byte));
    admits_numeric_suffix(digit_run, has_dot, segment_ok, extra_part)
}

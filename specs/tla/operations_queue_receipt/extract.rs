//! Build the historical Operations Queue source-bound native proof harnesses.
use std::error::Error;
use std::{env, fs};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
const TEMPLATE: &str = include_str!("native.rs.template");
const LOOKUP: &str = "let row = self.report.as_ref()?.freshness.rows.get(item_id)?;";
const GUARDED_LOOKUP: &str = "let row = self.current_queue_report()?.freshness.rows.get(item_id)?;";
const ROWS: &str = "let rows = self
            .report
            .as_ref()
            .map_or(&[][..], |report| report.freshness.rows.as_slice());";
const GUARDED_ROWS: &str = "let rows = self
            .current_queue_report()
            .map_or(&[][..], |report| report.freshness.rows.as_slice());";
const GUARD: &str = "    fn current_queue_report(&self) -> Option<&OperationsReport> {
        self.report
            .as_ref()
            .filter(|report| report.view == self.queue_view)
    }

";

fn anchor(source: &str, marker: &str) -> Result<usize> {
    let mut found = source.match_indices(marker);
    let (start, _) = found
        .next()
        .ok_or_else(|| format!("missing marker {marker:?}"))?;
    if found.next().is_some() {
        return Err(format!("duplicate marker {marker:?}").into());
    }
    Ok(start)
}

fn replace(source: &str, old: &str, new: &str) -> Result<String> {
    anchor(source, old)?;
    Ok(source.replacen(old, new, 1))
}

fn span<'a>(source: &'a str, start: &str, end: &str) -> Result<&'a str> {
    source
        .get(anchor(source, start)?..anchor(source, end)?)
        .ok_or_else(|| format!("reversed markers {start:?} and {end:?}").into())
}

fn harness(source: &str, guard: &str, rows: &str, action: &str) -> Result<String> {
    let set_view = span(source, "    fn set_view", "    fn drain_worker")?;
    let receipt = span(source, "    fn apply_result", "    fn status_text")?;
    let draw_method = &source[anchor(source, "    fn draw_queue(")?..];
    let visible = &draw_method[anchor(draw_method, rows)?..];
    let (read_rows, _) = visible
        .split_once("        if rows.is_empty()")
        .ok_or("missing render-source boundary")?;
    if !read_rows.trim_end().ends_with(rows) {
        return Err("render-source boundary drifted".into());
    }
    anchor(source, action)?;
    let methods = format!(
        "{set_view}{receipt}{guard}    fn visible(&self)->usize {{\n{read_rows}rows.len()\n}}\n\
         fn clicked(&self,item_id:usize)->Option<&str> {{\n{action}\nSome(&row.account)\n}}\n"
    );
    replace(TEMPLATE, "EXTRACTED_OPERATIONS_METHODS", &methods)
}

fn main() -> Result<()> {
    let mut args = env::args_os().skip(1);
    let source = fs::read_to_string(args.next().ok_or("usage: extract HISTORICAL_SOURCE")?)?;
    if args.next().is_some() {
        return Err("usage: extract HISTORICAL_SOURCE".into());
    }
    let candidate = replace(
        &replace(&source, LOOKUP, GUARDED_LOOKUP)?,
        ROWS,
        GUARDED_ROWS,
    )?;
    let baseline = harness(&source, "", ROWS, LOOKUP)?;
    let guarded = harness(&candidate, GUARD, GUARDED_ROWS, GUARDED_LOOKUP)?;
    fs::write("baseline.rs", baseline)?;
    fs::write("candidate.rs", guarded)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn source_boundaries_fail_closed() {
        assert!(replace("good good", "good", "bad").is_err());
        assert!(span("second first", "first", "second").is_err());
        assert!(anchor("ordinary", "missing").is_err());
    }
}

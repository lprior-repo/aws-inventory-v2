use std::{
    ffi::OsString,
    fmt::Write as _,
    io::{self, Read, Write},
};

use super::{Result, uint};

const STATS_LIMIT: u64 = 8 * 1024 * 1024;
const SETUP_TEXT_LIMIT: usize = 64 * 1024;

fn cache_counts(input: impl Read) -> Result<(u64, u64)> {
    let mut bytes = Vec::new();
    input.take(STATS_LIMIT + 1).read_to_end(&mut bytes)?;
    if u64::try_from(bytes.len())? > STATS_LIMIT {
        return Err("mock statistics exceed 8 MiB".into());
    }
    let row: serde_json::Value = serde_json::from_slice(&bytes)?;
    let cache = &row["cache"];
    Ok((uint(cache, "entries")?, uint(cache, "misses")?))
}

fn ascii_json_string(value: &str) -> Result<String> {
    let quoted = serde_json::to_string(value)?;
    let mut result = String::with_capacity(quoted.len());
    for character in quoted.chars() {
        if character < '\u{7f}' {
            result.push(character);
        } else {
            for unit in character.encode_utf16(&mut [0; 2]) {
                write!(result, "\\u{unit:04x}")?;
            }
        }
    }
    Ok(result)
}

fn setup_row([instance, mode, startup, entries, misses, prebuild]: [&str; 6]) -> Result<String> {
    if !matches!(mode, "warm" | "cold") {
        return Err("mock setup mode must be warm or cold".into());
    }
    if [instance, prebuild]
        .iter()
        .any(|value| value.len() > SETUP_TEXT_LIMIT)
    {
        return Err("mock setup text exceeds 64 KiB".into());
    }
    let startup = startup.parse::<u64>()?;
    let entries = entries.parse::<u64>()?;
    let misses = misses.parse::<u64>()?;
    let instance = ascii_json_string(instance)?;
    let prebuild = ascii_json_string(if prebuild.is_empty() {
        "none"
    } else {
        prebuild
    })?;
    Ok(format!(
        "{{\"instance\":{instance},\"mode\":\"{mode}\",\"startup_ms\":{startup},\
         \"cache_entries_before\":{entries},\"cache_misses_before\":{misses},\
         \"prebuild\":{prebuild}}}\n"
    ))
}

pub(super) fn entry(mode: &str, mut args: impl Iterator<Item = OsString>) -> Result<()> {
    match mode {
        "mock-cache-counts" if args.next().is_none() => {
            let (entries, misses) = cache_counts(io::stdin().lock())?;
            writeln!(io::stdout().lock(), "{entries} {misses}")?;
        }
        "mock-setup-row" => {
            let mut args = args.take(7);
            let values: [Option<OsString>; 6] = std::array::from_fn(|_| args.next());
            if args.next().is_some() {
                return Err("mock-setup-row requires six arguments".into());
            }
            let [
                Some(instance),
                Some(mode),
                Some(startup),
                Some(entries),
                Some(misses),
                Some(prebuild),
            ] = values
            else {
                return Err("mock-setup-row requires six arguments".into());
            };
            let values = [&instance, &mode, &startup, &entries, &misses, &prebuild]
                .map(|value| value.to_str().ok_or("mock setup arguments must be UTF-8"));
            let [instance, mode, startup, entries, misses, prebuild] = values;
            let row = setup_row([instance?, mode?, startup?, entries?, misses?, prebuild?])?;
            io::stdout().lock().write_all(row.as_bytes())?;
        }
        _ => return Err("mock-cache-counts takes no arguments; mock-setup-row takes six".into()),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_cache_fields_in_order_and_rejects_corrupt_input() -> Result<()> {
        let valid = br#"{"requests":42,"cache":{"hits":4,"entries":7,"misses":9}}"#;
        assert_eq!(cache_counts(valid.as_slice())?, (7, 9));
        for bad in [
            r#"{"cache":{"entries":1}}"#,
            r#"{"cache":{"entries":-1,"misses":0}}"#,
            r#"{"cache":{"entries":1.0,"misses":0}}"#,
            r#"{"cache":{"entries":"1","misses":0}}"#,
            r#"{"cache":{"entries":true,"misses":0}}"#,
            r#"{"cache":{"entries":18446744073709551616,"misses":0}}"#,
            r#"{"cache":{"entries":1,"misses":0}} trailing"#,
        ] {
            assert!(cache_counts(bad.as_bytes()).is_err());
        }
        assert_eq!(
            cache_counts(io::repeat(b' '))
                .err()
                .map(|error| error.to_string()),
            Some("mock statistics exceed 8 MiB".to_owned())
        );
        Ok(())
    }

    #[test]
    fn emits_exact_compact_setup_row_and_round_trips_unicode() -> Result<()> {
        assert_eq!(
            setup_row([
                "shared_warm",
                "warm",
                "50",
                "100",
                "100",
                "warm: 100 responses, 2 MiB, in 40 ms"
            ])?,
            concat!(
                r#"{"instance":"shared_warm","mode":"warm","startup_ms":50,"cache_entries_before":100,"cache_misses_before":100,"prebuild":"warm: 100 responses, 2 MiB, in 40 ms"}"#,
                "\n"
            )
        );
        let row = setup_row(["cold_é💚", "cold", "2", "0", "0", "\"\n\u{7f}"])?;
        assert_eq!(
            row,
            concat!(
                r#"{"instance":"cold_\u00e9\ud83d\udc9a","mode":"cold","startup_ms":2,"cache_entries_before":0,"cache_misses_before":0,"prebuild":"\"\n\u007f"}"#,
                "\n"
            )
        );
        let decoded: serde_json::Value = serde_json::from_str(&row)?;
        assert_eq!(decoded["instance"], "cold_é💚");
        assert_eq!(decoded["prebuild"], "\"\n\u{7f}");
        let empty = setup_row(["cold", "cold", "1", "0", "0", ""])?;
        assert!(empty.ends_with("\"prebuild\":\"none\"}\n"));
        Ok(())
    }

    #[test]
    fn rejects_bad_setup_values() {
        for input in [
            ["mock", "other", "1", "0", "0", ""],
            ["mock", "cold", "-1", "0", "0", ""],
            ["mock", "warm", "1", "bogus", "0", ""],
            ["mock", "warm", "1", "0", "18446744073709551616", ""],
        ] {
            assert!(setup_row(input).is_err());
        }
        let large = "x".repeat(SETUP_TEXT_LIMIT + 1);
        assert!(setup_row(["mock", "cold", "1", "0", "0", &large]).is_err());
    }
}

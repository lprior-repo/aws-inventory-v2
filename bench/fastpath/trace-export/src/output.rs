use std::io::{self, Write};

pub const COLUMNS: [&str; 18] = [
    "kind",
    "start_us",
    "elapsed_us",
    "ok",
    "stage",
    "service",
    "operation",
    "region",
    "trace_id",
    "attempt",
    "dropped",
    "class",
    "attempts",
    "generation",
    "prepare_us",
    "cache_check_us",
    "rows",
    "done",
];

#[derive(Clone, Copy)]
pub enum Cell<'a> {
    Missing,
    Text(&'a str),
    Number(u64),
}
pub type Row<'a> = [Cell<'a>; COLUMNS.len()];

pub fn csv<'a, E: From<io::Error>>(
    mut out: impl Write,
    rows: impl IntoIterator<Item = Result<Row<'a>, E>>,
) -> Result<(), E> {
    write!(out, "{}\r\n", COLUMNS.join(","))?;
    for row in rows {
        for (i, cell) in row?.iter().enumerate() {
            if i != 0 {
                out.write_all(b",")?;
            }
            match cell {
                Cell::Missing => {}
                Cell::Text(value) if value.contains([',', '"', '\r', '\n']) => {
                    out.write_all(b"\"")?;
                    for (i, segment) in value.split('"').enumerate() {
                        if i != 0 {
                            out.write_all(b"\"\"")?;
                        }
                        out.write_all(segment.as_bytes())?;
                    }
                    out.write_all(b"\"")?;
                }
                Cell::Text(value) => out.write_all(value.as_bytes())?,
                Cell::Number(value) => write!(out, "{value}")?,
            }
        }
        out.write_all(b"\r\n")?;
    }
    out.flush()?;
    Ok(())
}

fn json_text(out: &mut impl Write, text: &str) -> io::Result<()> {
    out.write_all(b"\"")?;
    for ch in text.chars() {
        match ch {
            '"' => out.write_all(b"\\\"")?,
            '\\' => out.write_all(b"\\\\")?,
            '<' | '\u{2028}' | '\u{2029}' | '\0'..='\u{1f}' => {
                write!(out, "\\u{:04x}", u32::from(ch))?
            }
            _ => write!(out, "{ch}")?,
        }
    }
    out.write_all(b"\"")
}

pub fn split_template(template: &str) -> io::Result<(&str, &str)> {
    const MARKER: &str = "__EVENTS__";
    let (before, after) = template
        .split_once(MARKER)
        .ok_or_else(|| io::Error::other("timeline marker missing"))?;
    if after.contains(MARKER) {
        return Err(io::Error::other("timeline marker repeated"));
    }
    Ok((before, after))
}

pub fn html<'a, E: From<io::Error>>(
    mut out: impl Write,
    (before, after): (&str, &str),
    rows: impl IntoIterator<Item = Result<Row<'a>, E>>,
) -> Result<(), E> {
    out.write_all(before.as_bytes())?;
    out.write_all(b"[[")?;
    for (i, key) in COLUMNS.iter().enumerate() {
        if i != 0 {
            out.write_all(b",")?;
        }
        json_text(&mut out, key)?;
    }
    out.write_all(b"],[")?;
    for (i, row) in rows.into_iter().enumerate() {
        if i != 0 {
            out.write_all(b",")?;
        }
        out.write_all(b"[")?;
        for (j, cell) in row?.iter().enumerate() {
            if j != 0 {
                out.write_all(b",")?;
            }
            match cell {
                Cell::Missing => out.write_all(b"null")?,
                Cell::Text(value) => json_text(&mut out, value)?,
                Cell::Number(value) => write!(out, "{value}")?,
            }
        }
        out.write_all(b"]")?;
    }
    out.write_all(b"]]")?;
    out.write_all(after.as_bytes())?;
    out.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn csv_retains_order_and_missing_values() -> io::Result<()> {
        let mut row = [Cell::Missing; COLUMNS.len()];
        row[0] = Cell::Text("attempt");
        row[1] = Cell::Number(8);
        row[16] = Cell::Number(0);
        row[17] = Cell::Text("false");
        let mut bytes = Vec::new();
        csv(&mut bytes, [Ok::<_, io::Error>(row)])?;
        assert_eq!(
            bytes,
            format!(
                "{}\r\nattempt,8,,,,,,,,,,,,,,,0,false\r\n",
                COLUMNS.join(",")
            )
            .into_bytes()
        );
        Ok(())
    }
    #[test]
    fn html_writes_schema_and_handles_literal_text() -> Result<(), Box<dyn std::error::Error>> {
        let mut row = [Cell::Missing; COLUMNS.len()];
        row[0] = Cell::Text("attempt");
        row[1] = Cell::Number(8);
        row[12] = Cell::Text("démo\u{2028}");
        let mut bytes = Vec::new();
        html(
            &mut bytes,
            split_template("before __EVENTS__ after")?,
            [Ok::<_, io::Error>(row)],
        )?;
        let page = String::from_utf8(bytes)?;
        assert!(page.starts_with("before [[\"kind\",\"start_us\""));
        assert!(page.contains("[\"attempt\",8,null"));
        assert!(page.contains("démo\\u2028"));
        assert!(split_template("empty").is_err());
        assert!(split_template("__EVENTS__ __EVENTS__").is_err());
        Ok(())
    }
}

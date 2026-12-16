use crate::chrome::format_utc_millis;
use crate::data::Row;

const HEADER: &str = "name,id,kind,region,account,first_seen_utc,last_changed_utc";

/// Writes `rows` as RFC 4180 CSV under the header row, stopping at `max_rows`
/// rows or once the next row would take the text past `max_bytes`. Returns the
/// text and how many rows it holds.
pub(crate) fn rows_to_csv<'a>(
    rows: impl Iterator<Item = &'a Row>,
    max_rows: usize,
    max_bytes: usize,
) -> (String, usize) {
    let mut out = format!("{HEADER}\r\n");
    let mut written: usize = 0;
    for row in rows.take(max_rows) {
        let fields = [
            quote(&row.name),
            quote(&row.id),
            quote(&row.kind),
            quote(&row.region),
            quote(&row.account),
            row.first_seen_ms.map(format_utc_millis).unwrap_or_default(),
            row.last_changed_ms
                .map(format_utc_millis)
                .unwrap_or_default(),
        ];
        let line = format!("{}\r\n", fields.join(","));
        if crate::tsv_budget::exceeds(out.len(), line.len(), max_bytes) {
            break;
        }
        out.push_str(&line);
        written = written.saturating_add(1);
    }
    (out, written)
}

/// A field as CSV needs it: quoted when it holds a comma, a quote or a line
/// break, with each inner quote doubled.
fn quote(value: &str) -> String {
    if value.contains([',', '"', '\r', '\n']) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(name: &str, id: &str) -> Row {
        Row {
            name: name.to_owned(),
            id: id.to_owned(),
            kind: "AWS::S3::Bucket".to_owned(),
            region: "eu-north-1".to_owned(),
            account: "111111111111".to_owned(),
            key: format!("key/{id}"),
            ..Row::default()
        }
    }

    #[test]
    fn given_a_name_with_comma_quote_and_newline_then_csv_quotes_and_doubles() {
        let rows = [row("a, \"b\"\nc", "id1")];
        let (text, count) = rows_to_csv(rows.iter(), 10, 4096);
        assert_eq!(count, 1);
        assert_eq!(
            text,
            "name,id,kind,region,account,first_seen_utc,last_changed_utc\r\n\
             \"a, \"\"b\"\"\nc\",id1,AWS::S3::Bucket,eu-north-1,111111111111,,\r\n"
        );
    }

    #[test]
    fn given_a_non_ascii_tag_free_row_then_csv_keeps_utf8_intact() {
        let rows = [row("製品 · Göteborg", "id1")];
        let (text, count) = rows_to_csv(rows.iter(), 10, 4096);
        assert_eq!(count, 1);
        assert!(text.contains("\n製品 · Göteborg,id1,"), "{text}");
    }

    #[test]
    fn given_timestamps_then_csv_writes_them_as_utc_iso_values() {
        let mut stamped = row("a", "id1");
        stamped.first_seen_ms = Some(0);
        stamped.last_changed_ms = Some(1_709_164_800_123);
        let rows = [stamped];
        let (text, _) = rows_to_csv(rows.iter(), 10, 4096);
        assert!(
            text.ends_with(",1970-01-01T00:00:00Z,2024-02-29T00:00:00.123Z\r\n"),
            "{text}"
        );
    }

    #[test]
    fn given_a_row_cap_then_csv_stops_and_reports_rows_written() {
        let rows = [row("a", "1"), row("b", "2"), row("c", "3")];
        let (text, count) = rows_to_csv(rows.iter(), 2, 4096);
        assert_eq!(count, 2);
        assert_eq!(text.lines().count(), 3, "header plus two rows: {text}");
        assert!(!text.contains(",c,") && !text.contains("\nc,"));
    }

    #[test]
    fn given_a_byte_cap_then_csv_stops_before_the_row_that_overflows() {
        let rows = [row("a", "1"), row("b", "2")];
        let header_and_first = rows_to_csv(rows.iter(), 1, 4096).0;
        let (text, count) = rows_to_csv(rows.iter(), 10, header_and_first.len());
        assert_eq!(count, 1);
        assert_eq!(text, header_and_first);
    }
}

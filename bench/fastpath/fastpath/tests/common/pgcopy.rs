//! Test helper: parse a PostgreSQL binary COPY buffer produced by `CopyBuf`.

/// One value per field of a tuple: `None` for NULL.
pub type Row = Vec<Option<Vec<u8>>>;

/// Parse the tuples of a COPY buffer (header included, trailer absent).
pub fn read_copy(buf: &[u8]) -> Vec<Row> {
    assert!(buf.starts_with(fastpath::copy::HEADER), "PGCOPY header");
    let mut i = fastpath::copy::HEADER.len();
    let mut rows = Vec::new();
    while i < buf.len() {
        let n = i16::from_be_bytes([buf[i], buf[i + 1]]);
        i += 2;
        let mut row = Vec::with_capacity(n as usize);
        for _ in 0..n {
            let len = i32::from_be_bytes(buf[i..i + 4].try_into().expect("4 bytes"));
            i += 4;
            if len < 0 {
                row.push(None);
            } else {
                let len = len as usize;
                row.push(Some(buf[i..i + len].to_vec()));
                i += len;
            }
        }
        rows.push(row);
    }
    rows
}

/// Text value of a non-null field.
pub fn text(row: &Row, idx: usize) -> String {
    let v = row[idx].as_deref().expect("non-null column");
    String::from_utf8(v.to_vec()).expect("utf-8 text")
}

/// int8 value of a non-null field.
pub fn int8(row: &Row, idx: usize) -> i64 {
    let v = row[idx].as_deref().expect("non-null column");
    i64::from_be_bytes(v.try_into().expect("8 bytes"))
}

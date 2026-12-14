use std::io::{self, Write};

pub(crate) fn quoted(out: &mut impl Write, value: &str) -> io::Result<()> {
    out.write_all(b"\"")?;
    for ch in value.chars() {
        match ch {
            '"' => out.write_all(b"\\\"")?,
            '\\' => out.write_all(b"\\\\")?,
            '<' => out.write_all(b"\\u003c")?,
            '\u{2028}' => out.write_all(b"\\u2028")?,
            '\u{2029}' => out.write_all(b"\\u2029")?,
            '\u{0}'..='\u{1f}' => write!(out, "\\u{:04x}", u32::from(ch))?,
            _ => out.write_all(ch.encode_utf8(&mut [0; 4]).as_bytes())?,
        }
    }
    out.write_all(b"\"")
}

pub(crate) fn render(
    out: &mut impl Write,
    template: &str,
    names: &[String],
    paths: &[(u64, Vec<usize>)],
) -> io::Result<()> {
    let marker = "__PROFILE__";
    let (prefix, suffix) = template
        .split_once(marker)
        .ok_or_else(|| io::Error::other("missing profile marker"))?;
    if suffix.contains(marker) {
        return Err(io::Error::other("duplicate profile marker"));
    }
    out.write_all(prefix.as_bytes())?;
    out.write_all(b"{\"names\":[")?;
    for (n, item) in names.iter().enumerate() {
        if n != 0 {
            out.write_all(b",")?;
        }
        quoted(out, item)?;
    }
    out.write_all(b"],\"paths\":[")?;
    for (n, (count, frames)) in paths.iter().enumerate() {
        if n != 0 {
            out.write_all(b",")?;
        }
        write!(out, "[{count},[")?;
        for (i, frame) in frames.iter().enumerate() {
            if i != 0 {
                out.write_all(b",")?;
            }
            write!(out, "{frame}")?;
        }
        out.write_all(b"]]")?;
    }
    out.write_all(b"]}")?;
    out.write_all(suffix.as_bytes())
}

#[test]
fn ordinary_samples_use_expected_payload() -> io::Result<()> {
    let mut buf = Vec::new();
    render(
        &mut buf,
        "[__PROFILE__]",
        &["root (int)".to_owned(), "leaf".to_owned()],
        &[(2, vec![0, 1])],
    )?;
    assert_eq!(
        buf,
        br#"[{"names":["root (int)","leaf"],"paths":[[2,[0,1]]]}]"#
    );
    Ok(())
}

#[test]
fn symbols_are_data_in_the_shipped_viewer() -> io::Result<()> {
    let odd = "</script>\u{2028}\u{2029}\r\n\"\\é";
    let mut buf = Vec::new();
    render(
        &mut buf,
        include_str!("../../flamegraph.html"),
        &[odd.to_owned()],
        &[],
    )?;
    let s = std::str::from_utf8(&buf).map_err(io::Error::other)?;
    assert!(s.contains(r#"\u003c/script>\u2028\u2029\u000d\u000a\"\\é"#));
    assert!(!s.contains(odd));
    assert_eq!(s.matches("</script>").count(), 1);
    Ok(())
}

#[test]
fn wrong_template_is_rejected_before_output() {
    for invalid in ["no marker", "__PROFILE__ twice: __PROFILE__"] {
        let mut buf = Vec::new();
        assert!(render(&mut buf, invalid, &[], &[]).is_err());
        assert!(buf.is_empty());
    }
}

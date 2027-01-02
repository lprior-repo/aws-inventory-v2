use super::decision::{ReportInputDecision, report_input_decision};
fn extract_text_lopdf(bytes: &[u8]) -> Result<String, Box<dyn std::error::Error>> {
    let doc = lopdf::Document::load_mem(bytes)?;
    let pages: Vec<u32> = doc.get_pages().keys().copied().collect();
    Ok(doc.extract_text(&pages)?)
}
use super::encode::{encode_document, page_content, paginate};
use super::{MAX_PDF_BYTES, PdfError, PdfLimits, pdf_text, publish_pdf};

#[test]
fn report_input_decision_rejects_each_stale_source_and_accepts_coherent_sources() {
    assert_eq!(
        report_input_decision(false, false),
        ReportInputDecision::PresentationMismatch,
    );
    assert_eq!(
        report_input_decision(false, true),
        ReportInputDecision::PresentationMismatch,
    );
    assert_eq!(
        report_input_decision(true, false),
        ReportInputDecision::ActionPlanMismatch,
    );
    assert_eq!(
        report_input_decision(true, true),
        ReportInputDecision::Ready,
    );
}

#[test]
fn pdf_escapes_pdf_literal_delimiters() {
    let lines = ["Quarter (final)\\analysis".to_owned()];
    let content = page_content(&lines);
    let content_ref = content.as_ref().ok();
    let literal = b"(Quarter \\(final\\)\\\\analysis) Tj";
    assert!(
        content_ref
            .as_deref()
            .is_some_and(|value| value.windows(literal.len()).any(|part| part == literal))
    );
}

#[test]
fn pdf_text_marks_control_and_non_ascii_characters_explicitly() {
    assert_eq!(
        pdf_text("private\ncontact", "field").as_deref(),
        Ok("private\\u{000A}contact")
    );
    assert_eq!(
        pdf_text("東京", "field").as_deref(),
        Ok("\\u{6771}\\u{4EAC}")
    );
}

#[test]
fn ordinary_pdf_text_keeps_literals_distinct_from_generated_escapes()
-> Result<(), Box<dyn std::error::Error>> {
    let raw = "é\\u{E9}\n\\u{000A}";
    let expected = r"\u{E9}\\u{E9}\u{000A}\\u{000A}";
    assert_eq!(pdf_text(raw, "field")?, expected);
    let mut lines = Vec::new();
    super::push_field(&mut lines, "Contact: ", raw, "contact")?;
    super::push_line(&mut lines, raw)?;
    let long = "W".repeat(54);
    super::push_line(&mut lines, &format!("{long}{raw}"))?;
    assert_eq!(
        lines,
        [
            format!("Contact: {expected}"),
            expected.to_owned(),
            long,
            expected.to_owned()
        ]
    );
    let pdf = encode_document(&[lines.as_slice()], MAX_PDF_BYTES)?;
    let extracted = extract_text_lopdf(&pdf)?;
    assert_eq!(extracted.matches(expected).count(), 3);
    Ok(())
}

#[test]
fn appendix_preserves_repeated_spaces_without_aliasing_literal_markers() -> Result<(), PdfError> {
    let mut lines = Vec::new();
    for input in ["a b", "a  b", r"a \u{0020}b", "é   b"] {
        super::content::push_appendix_line(&mut lines, input)?;
    }
    assert_eq!(
        lines,
        [
            "a b",
            r"a \u{0020}b",
            r"a \\u{0020}b",
            r"\u{E9} \u{0020}\u{0020}b"
        ]
    );
    Ok(())
}

#[test]
fn appendix_keeps_controls_distinct_from_blank_lines() -> Result<(), PdfError> {
    let mut appendix = super::ReportAppendix::default();
    appendix.push_section(
        "A\\B",
        vec!["  ".to_owned(), "\t\n".to_owned(), r"\u{0009}".to_owned()],
    );
    let mut lines = Vec::new();
    super::append_appendix(&mut lines, &appendix)?;
    assert_eq!(lines, ["", r"A\\B", "", r"\u{0009}\u{000A}", r"\\u{0009}"]);
    Ok(())
}

#[test]
fn finding_and_scope_rows_normalize_each_kind_of_field_once() -> Result<(), PdfError> {
    let mut lines = Vec::new();
    let value = serde_json::json!({"evidence_source": [1]});
    super::append_finding(
        &mut lines,
        &super::FindingLine {
            rank: 1,
            resource_id: "i \\é",
            local_id: 2,
            rule_id: &[serde_json::json!(0), serde_json::json!(92)],
            safe_value: &value,
            coverage: "a\tb",
            reason: r"\u{0009}",
            next_action: "é\\",
        },
    )?;
    let text = lines.join(" ");
    assert!(text.contains(r"i\u{0020}\u{005C}\u{E9}:"));
    assert!(text.contains(r"\x00\x5C;"));
    assert!(text.contains(r"a\u{0009}b;"));
    assert!(text.contains(r"\\u{0009};"));
    assert!(text.contains(r"\u{E9}\\;"));

    lines.clear();
    super::append_scope_explanation(
        &mut lines,
        &serde_json::json!({
            "outcome": "x\\\n",
            "explanation": [0, 92, 255]
        }),
    )?;
    assert_eq!(lines, [r"Scope explanation (x\\\u{000A}): \x00\x5C\xFF"]);
    Ok(())
}

#[test]
fn pdf_pages_and_encoded_bytes_fail_closed_at_their_limits() {
    let lines = (0..49)
        .map(|index| format!("line {index}"))
        .collect::<Vec<_>>();
    let pages = paginate(&lines).ok();
    assert!(
        pages
            .as_ref()
            .is_some_and(|item_pages| item_pages.len() == 2)
    );
    if let Some(present_pages) = pages {
        assert_eq!(
            encode_document(&present_pages, 1024),
            Err(PdfError::TooManyBytes)
        );
    }
    assert!(PdfLimits::new(MAX_PDF_BYTES + 1, 64, 128).is_err());
    assert_eq!(PdfLimits::new(1024, 64, 128).ok().map(|_| ()), Some(()));
}

#[test]
fn publisher_rejects_clipped_writer_shaped_streams_without_publishing()
-> Result<(), Box<dyn std::error::Error>> {
    let directory = tempfile::tempdir()?;
    let too_many_lines = (0..49)
        .map(|index| format!("line {index}"))
        .collect::<Vec<_>>();
    let one_page = [too_many_lines.as_slice()];
    let clipped_vertical = encode_document(&one_page, MAX_PDF_BYTES)?;
    assert!(matches!(
        publish_pdf(directory.path(), "too-many-lines.pdf", &clipped_vertical),
        Err(super::PdfPublicationError::Pdf(PdfError::InvalidDocument))
    ));
    assert!(!directory.path().join("too-many-lines.pdf").exists());

    let too_wide = ["W".repeat(60)];
    let next_one_page = [too_wide.as_slice()];
    let clipped_horizontal = encode_document(&next_one_page, MAX_PDF_BYTES)?;
    assert!(matches!(
        publish_pdf(directory.path(), "too-wide-line.pdf", &clipped_horizontal),
        Err(super::PdfPublicationError::Pdf(PdfError::InvalidDocument))
    ));
    assert!(!directory.path().join("too-wide-line.pdf").exists());
    Ok(())
}

#[test]
fn pdf_page_stream_is_one_based_searchable_pdf_with_balanced_text_operators() {
    let lines = [
        "Executive summary".to_owned(),
        "Coverage status: PARTIAL".to_owned(),
    ];
    let pages = [lines.as_slice()];
    let output = encode_document(&pages, MAX_PDF_BYTES);
    let output_ref = output.as_ref().ok();
    assert!(output_ref.is_some_and(|bytes| {
        bytes.starts_with(b"%PDF-1.4")
            && bytes.ends_with(b"%%EOF\n")
            && bytes
                .windows(24)
                .any(|part| part == b"Coverage status: PARTIAL")
            && bytes.windows(16).any(|part| part == b"/Count 1 /Kids [")
            && bytes.windows(3).any(|part| part == b"ET\n")
    }));
}

#[test]
fn wrapping_keeps_the_separator_before_a_word_wider_than_a_line() {
    let mut lines = Vec::new();
    let pushed = super::content::push_wrapped(&mut lines, &format!("ab {}", "m".repeat(70)));
    assert!(pushed.is_ok());
    assert!(lines.first().is_some_and(|line| line.starts_with("ab ")));
    assert!(!lines.first().is_some_and(|line| line.starts_with("abm")));
    let joined: String = lines.concat();
    assert_eq!(joined, format!("ab {}", "m".repeat(70)));
}

#[test]
fn wrapping_does_not_flush_a_whitespace_only_line_between_long_words() -> Result<(), PdfError> {
    let input = format!(
        "{} {} {}",
        "x".repeat(204),
        "x".repeat(101),
        "x".repeat(103)
    );
    let mut lines = Vec::new();
    super::content::push_wrapped(&mut lines, &input)?;
    assert_eq!(lines.len(), 5);
    assert_eq!(lines.concat(), input);
    assert!(lines.iter().all(|line| !line.trim_ascii().is_empty()));
    // The fixture uses only x (500 units) and spaces (278 units).
    assert!(lines.iter().all(|line| {
        let width: usize = line
            .bytes()
            .map(|byte| if byte == b' ' { 278 } else { 500 })
            .sum();
        width <= super::content::LINE_WIDTH_UNITS
    }));
    Ok(())
}

#[test]
fn finding_limit_uses_rank_then_resource_identifier_then_local_id() -> Result<(), PdfError> {
    let value = serde_json::Value::Null;
    let finding = |rank: u32, resource_id: &'static str, local_id: u32| super::FindingLine {
        rank,
        resource_id,
        local_id,
        rule_id: &[],
        safe_value: &value,
        coverage: "complete",
        reason: "example",
        next_action: "review",
    };
    let mut findings = Vec::new();
    super::retain_key_finding(&mut findings, &finding(1, "zeta", 1), 1)?;
    super::retain_key_finding(&mut findings, &finding(1, "alpha", 2), 1)?;
    super::retain_key_finding(&mut findings, &finding(2, "aardvark", 3), 1)?;
    super::retain_key_finding(&mut findings, &finding(1, "alpha", 4), 1)?;
    assert_eq!(
        findings.first().map(|row| (row.resource_id, row.local_id)),
        Some(("alpha", 2))
    );
    Ok(())
}

#[test]
fn pdf_binary_identifiers_do_not_alias_literal_escape_sequences() -> Result<(), PdfError> {
    let control = [serde_json::json!(0)];
    let literal = [92, 120, 48, 48].map(|byte| serde_json::json!(byte));
    let plain = [97, 32, 98].map(|byte| serde_json::json!(byte));
    let escaped = super::safe_byte_text(&control, "rule_id")?;
    let literal_text = super::safe_byte_text(&literal, "rule_id")?;
    assert_eq!(escaped, r"\x00");
    assert_eq!(literal_text, r"\x5Cx00");
    assert_ne!(escaped, literal_text);
    assert_eq!(super::safe_byte_text(&plain, "rule_id")?, "a b");
    assert_ne!(page_content(&[escaped])?, page_content(&[literal_text])?);
    Ok(())
}

#[test]
fn pdf_resource_ids_remain_distinct_after_normalization_and_wrapping() -> Result<(), PdfError> {
    use super::content::{pdf_resource_id, push_composed};

    let rendered = |value: &str| -> Result<Vec<String>, PdfError> {
        let mut lines = Vec::new();
        push_composed(&mut lines, &format!("Resource {}", pdf_resource_id(value)?))?;
        Ok(lines)
    };
    assert_ne!(rendered("東京")?, rendered(r"\u{6771}\u{4EAC}")?);
    assert_ne!(rendered("a  b")?, rendered("a b")?);
    assert_ne!(rendered("a\nb")?, rendered(r"a\u{000A}b")?);
    assert_ne!(rendered("a b")?, rendered(r"a\u{0020}b")?);
    assert_ne!(rendered(r"a\b")?, rendered(r"a\u{005C}b")?);
    assert_ne!(rendered(" a")?, rendered("a ")?);
    assert_eq!(rendered(" \\\t")?, [r"Resource \u{0020}\u{005C}\u{0009}"]);
    assert_eq!(pdf_resource_id("i-example-123")?, "i-example-123");
    assert_eq!(pdf_resource_id(r"a\b")?, r"a\u{005C}b");
    assert_eq!(pdf_resource_id("a b")?, r"a\u{0020}b");
    Ok(())
}


#[test]
fn lopdf_load_mem_rejects_corrupt_xref() -> Result<(), Box<dyn std::error::Error>> {
    let mut lines = Vec::new();
    super::push_line(&mut lines, "Hello")?;
    let mut pdf = encode_document(&[lines.as_slice()], MAX_PDF_BYTES)?;
    // Break the xref: change every "obj" to "obx" and set startxref to 999999.
    let mut i = 0;
    while i + 3 <= pdf.len() {
        if pdf[i..i + 3] == *b"obj" {
            pdf[i + 2] = b'x';
        }
        i += 1;
    }
    let pos = pdf.windows(9).position(|w| w == b"startxref").expect("startxref");
    pdf[pos + 9..pos + 15].copy_from_slice(b"999999");
    assert!(lopdf::Document::load_mem(&pdf).is_err());
    Ok(())
}

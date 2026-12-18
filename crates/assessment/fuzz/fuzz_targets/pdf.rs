#![no_main]
#![forbid(unsafe_code)]

use inventory_assessment::report::pdf::{MAX_PDF_BYTES, publish_pdf};
use libfuzzer_sys::fuzz_target;

const MAX_PDF_INPUT_BYTES: usize = 2 * 1024 * 1024;

fn inspect_pdf(bytes: &[u8]) {
    if bytes.len() > MAX_PDF_INPUT_BYTES {
        return;
    }
    let Ok(parsed) = pdf_extract::extract_text_from_mem(bytes) else {
        return;
    };
    let Ok(directory) = tempfile::tempdir() else {
        return;
    };
    let Ok(report) = publish_pdf(directory.path(), "fuzz.pdf", bytes) else {
        return;
    };
    assert!(report.byte_len() <= MAX_PDF_BYTES);
    let Ok(mut file) = report.open_file() else {
        return;
    };
    let mut reopened = Vec::new();
    if std::io::Read::read_to_end(&mut file, &mut reopened).is_err() {
        return;
    }
    assert_eq!(reopened, bytes);
    let reparsed = pdf_extract::extract_text_from_mem(&reopened);
    assert_eq!(reparsed.as_ref().ok(), Some(&parsed));
}

fuzz_target!(|bytes: &[u8]| {
    inspect_pdf(bytes);
});

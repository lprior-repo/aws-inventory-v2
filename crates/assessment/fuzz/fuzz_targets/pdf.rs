#![no_main]
#![forbid(unsafe_code)]

use inventory_assessment::report::pdf::{MAX_PDF_BYTES, publish_pdf};
use libfuzzer_sys::fuzz_target;

const MAX_PDF_INPUT_BYTES: usize = 2 * 1024 * 1024;

fn inspect_pdf(bytes: &[u8]) {
    if bytes.len() > MAX_PDF_INPUT_BYTES {
        return;
    }
    let directory = tempfile::tempdir().expect("create publication directory");
    let Ok(report) = publish_pdf(directory.path(), "fuzz.pdf", bytes) else {
        return;
    };
    assert!(report.byte_len() <= MAX_PDF_BYTES);
    let mut file = report.open_file().expect("open published report");
    let mut reopened = Vec::new();
    std::io::Read::read_to_end(&mut file, &mut reopened).expect("read published report");
    assert_eq!(reopened, bytes);
    let _parsed = pdf_extract::extract_text_from_mem(&reopened);
}

fuzz_target!(|bytes: &[u8]| {
    inspect_pdf(bytes);
});

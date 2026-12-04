//! The SIMD backend (AVX2 on x86_64, NEON on aarch64) must produce exactly
//! the same PGCOPY bytes, continuation tokens and row counts as the portable
//! scanner, for every fixture page of every generated operation.

use fastpath::copy::{CopyBuf, row_prefix};
use fastpath::{Page, ec2, iam, resource_explorer_2 as rx};

type Decode =
    fn(&[u8], &mut CopyBuf, &mut Vec<u8>, &[u8], bool) -> Result<Page, fastpath::json::DecodeError>;

fn run(op: &str, decode: Decode, body: impl Fn(usize, usize) -> String) -> usize {
    let prefix = row_prefix(7, "us-east-1");
    let mut checked = 0;
    for items in [1usize, 16, 100, 1000] {
        for page in 0..fixtures::PAGES {
            let body = body(items, page);
            let mut a = CopyBuf::with_capacity(1 << 20);
            let mut b = CopyBuf::with_capacity(1 << 20);
            let (mut ta, mut tb) = (Vec::new(), Vec::new());
            let pa = decode(body.as_bytes(), &mut a, &mut ta, &prefix, true)
                .unwrap_or_else(|e| panic!("{op} simd {items}/{page}: {e}"));
            let pb = decode(body.as_bytes(), &mut b, &mut tb, &prefix, false)
                .unwrap_or_else(|e| panic!("{op} portable {items}/{page}: {e}"));
            assert_eq!(pa, pb, "{op} {items}/{page}: page summary");
            assert_eq!(ta, tb, "{op} {items}/{page}: continuation token");
            assert_eq!(a.buf, b.buf, "{op} {items}/{page}: COPY bytes");
            assert_eq!(pa.rows as usize, items, "{op} {items}/{page}: row count");
            assert_eq!(
                pa.has_token,
                page + 1 < fixtures::PAGES,
                "{op} {items}/{page}: token presence"
            );
            checked += 1;
        }
    }
    checked
}

#[test]
fn simd_and_portable_backends_agree_on_every_fixture() {
    let mut n = 0;
    n += run("ListViews", rx::list_views::decode_page_with, |i, p| {
        fixtures::list_views(i, p)
    });
    n += run(
        "ListResources",
        rx::list_resources::decode_page_with,
        |i, p| fixtures::list_resources(i, p),
    );
    n += run("ListRoles", iam::list_roles::decode_page_with, |i, p| {
        fixtures::list_roles(i, p)
    });
    n += run(
        "DescribeInstances",
        ec2::describe_instances::decode_page_with,
        |i, p| fixtures::describe_instances(i, p),
    );
    eprintln!(
        "checked {n} pages; SIMD backend on this CPU: {}",
        if fastpath::simd_supported() {
            if cfg!(target_arch = "x86_64") {
                "AVX2"
            } else {
                "NEON"
            }
        } else {
            "none (both runs portable)"
        }
    );
    assert_eq!(n, 4 * 4 * fixtures::PAGES);
}

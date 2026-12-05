use fastpath::copy::CopyBuf;
use fastpath::json::Cursor;
use fastpath::resource_explorer_2::list_resources;
use std::time::Instant;

fn time<F: FnMut()>(name: &str, bytes: usize, rows: usize, iters: usize, mut f: F) {
    for _ in 0..iters / 10 {
        f();
    }
    let mut best = f64::MAX;
    for _ in 0..7 {
        let t = Instant::now();
        for _ in 0..iters {
            f();
        }
        best = best.min(t.elapsed().as_nanos() as f64 / iters as f64);
    }
    let ns = best;
    println!(
        "{name:<28} {:>9.0} ns/page {:>7.1} ns/row {:>6.2} GB/s",
        ns,
        ns / rows as f64,
        bytes as f64 / ns
    );
}

fn main() {
    let body = fixtures::body("ListResources", 1000, 1)
        .unwrap()
        .into_bytes();
    let n = body.len();
    let iters = 500;
    time("scan only (skip container)", n, 1000, iters, || {
        let mut c: Cursor<'_> = Cursor::new(&body);
        c.skip().unwrap();
        std::hint::black_box(&c);
    });
    let mut copy = CopyBuf::with_capacity(4 << 20);
    let mut tok = Vec::new();
    time("full decode_page", n, 1000, iters, || {
        copy.reset();
        list_resources::decode_page(
            &body,
            &mut copy,
            &mut tok,
            &fastpath::copy::row_prefix(1, "us-east-1"),
        )
        .unwrap();
        std::hint::black_box(&copy.buf);
    });
    println!("copy bytes per page: {}", copy.buf.len());
    use fastpath::resource_explorer_2::list_views;
    use fastpath::sigv4::{self, Signer};
    let mut signer = Signer::new(
        sigv4::Credentials {
            access_key_id: "AKIDEXAMPLE".into(),
            secret_access_key: "wJalrXUtnFEMI/K7MDENG+bPxRfiCYEXAMPLEKEY".into(),
            session_token: None,
        },
        "us-east-1",
        "resource-explorer-2",
    );
    let date = sigv4::amz_date(1_796_042_096);
    let token = fixtures::token("ListViews", 16, 1).into_bytes();
    let mut body_buf = Vec::with_capacity(1024);
    let mut wbuf = Vec::with_capacity(4096);
    time("encode body only", 1, 1, 200_000, || {
        list_views::encode_body(
            &list_views::Input {
                max_results: Some(16),
                next_token: Some(&token),
            },
            &mut body_buf,
        );
        std::hint::black_box(&body_buf);
    });
    time("encode + sign + frame", 1, 1, 200_000, || {
        list_views::encode_body(
            &list_views::Input {
                max_results: Some(16),
                next_token: Some(&token),
            },
            &mut body_buf,
        );
        fastpath::write_request(
            &mut wbuf,
            &list_views::META,
            "resource-explorer-2.us-east-1.amazonaws.com",
            &date,
            &body_buf,
            None,
            &mut signer,
        );
        std::hint::black_box(&wbuf);
    });
    let data = vec![0x61u8; 512];
    time("sha256 512B (ring)", 1, 1, 200_000, || {
        std::hint::black_box(ring::digest::digest(
            &ring::digest::SHA256,
            std::hint::black_box(&data),
        ));
    });
    println!("request bytes: {}", wbuf.len());
    // memcpy floor for the same output size
    let src = vec![7u8; copy.buf.len()];
    let mut dst = Vec::with_capacity(src.len());
    time("memcpy of output size", n, 1000, iters, || {
        dst.clear();
        dst.extend_from_slice(&src);
        std::hint::black_box(&dst);
    });
}

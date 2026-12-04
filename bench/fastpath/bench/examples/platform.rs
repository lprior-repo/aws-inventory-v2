//! Cross-platform decode/encode microbenchmark. Measures every generated
//! operation with the SIMD backend (AVX2 or NEON) and with the portable
//! scanner on the same machine, best of 7 rounds. Prints JSON lines.

use fastpath::copy::CopyBuf;
use fastpath::sigv4::{self, Signer};
use fastpath::{Page, ec2, iam, resource_explorer_2 as rx};
use std::time::Instant;

type Decode =
    fn(&[u8], &mut CopyBuf, &mut Vec<u8>, &[u8], bool) -> Result<Page, fastpath::json::DecodeError>;

fn best<F: FnMut()>(iters: usize, mut f: F) -> f64 {
    for _ in 0..iters / 5 + 1 {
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
    best
}

fn main() {
    let (os, arch) = (std::env::consts::OS, std::env::consts::ARCH);
    let simd_name = if !fastpath::simd_supported() {
        "none"
    } else if arch == "x86_64" {
        "AVX2"
    } else {
        "NEON"
    };
    let cases: [(&str, Decode, Box<dyn Fn(usize, usize) -> String>, usize); 6] = [
        (
            "ListViews",
            rx::list_views::decode_page_with,
            Box::new(fixtures::list_views),
            16,
        ),
        (
            "ListResources",
            rx::list_resources::decode_page_with,
            Box::new(fixtures::list_resources),
            16,
        ),
        (
            "ListResources",
            rx::list_resources::decode_page_with,
            Box::new(fixtures::list_resources),
            1000,
        ),
        (
            "ListRoles",
            iam::list_roles::decode_page_with,
            Box::new(fixtures::list_roles),
            100,
        ),
        (
            "DescribeInstances",
            ec2::describe_instances::decode_page_with,
            Box::new(fixtures::describe_instances),
            16,
        ),
        (
            "DescribeInstances",
            ec2::describe_instances::decode_page_with,
            Box::new(fixtures::describe_instances),
            100,
        ),
    ];
    let prefix = fastpath::copy::row_prefix(1, "us-east-1");
    for (op, decode, body, items) in cases {
        let body = body(items, 1).into_bytes();
        let iters = (20_000_000 / body.len()).clamp(20, 200_000);
        let mut out = CopyBuf::with_capacity(body.len() * 2 + (1 << 20));
        let mut tok = Vec::new();
        let mut ns = [0.0f64; 2];
        for (k, simd) in [(0, true), (1, false)] {
            ns[k] = best(iters, || {
                out.reset();
                std::hint::black_box(
                    decode(&body, &mut out, &mut tok, &prefix, simd).expect("decode"),
                );
            });
        }
        println!(
            "{{\"os\":\"{os}\",\"arch\":\"{arch}\",\"op\":\"{op}\",\"items\":{items},\"page_bytes\":{},\"simd\":\"{simd_name}\",\"simd_us\":{:.2},\"portable_us\":{:.2},\"simd_gbps\":{:.2},\"portable_gbps\":{:.2},\"simd_speedup\":{:.2}}}",
            body.len(),
            ns[0] / 1000.0,
            ns[1] / 1000.0,
            body.len() as f64 / ns[0],
            body.len() as f64 / ns[1],
            ns[1] / ns[0],
        );
    }
    // Request side: encode + SigV4 + framing (no SIMD involved; SHA via ring).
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
    let (mut body, mut wbuf) = (Vec::with_capacity(1024), Vec::with_capacity(4096));
    let ns = best(200_000, || {
        rx::list_views::encode_body(
            &rx::list_views::Input {
                max_results: Some(16),
                next_token: Some(&token),
            },
            &mut body,
        );
        fastpath::write_request(
            &mut wbuf,
            &rx::list_views::META,
            "resource-explorer-2.us-east-1.amazonaws.com",
            &date,
            &body,
            None,
            &mut signer,
        );
        std::hint::black_box(&wbuf);
    });
    println!("{{\"os\":\"{os}\",\"arch\":\"{arch}\",\"op\":\"encode+sign+frame\",\"ns\":{ns:.0}}}");
}

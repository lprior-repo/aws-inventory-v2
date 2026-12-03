//! Variants of the generated ListResources item decoder to attribute cost.
use fastpath::copy::CopyBuf;
use fastpath::json::{Cursor, DecodeError, Span};
use std::time::Instant;

#[inline(always)]
fn item(c: &mut Cursor<'_, false>, out: &mut CopyBuf, mode: u8) -> Result<(), DecodeError> {
    let mut s = [Span::MISSING; 8];
    c.expect(b'{')?;
    if !c.try_close(b'}')? {
        loop {
            match c.key()? {
                b"Arn" => s[0] = c.capture()?,
                b"OwningAccountId" => s[1] = c.capture()?,
                b"Region" => s[2] = c.capture()?,
                b"ResourceType" => s[3] = c.capture()?,
                b"Service" => s[4] = c.capture()?,
                b"CfnResourceType" => s[5] = c.capture()?,
                b"LastReportedAt" => s[6] = c.capture()?,
                b"Properties" => s[7] = c.capture()?,
                _ => c.skip()?,
            }
            if !c.comma_or_close(b'}')? {
                break;
            }
        }
    }
    if mode == 0 {
        std::hint::black_box(&s);
        return Ok(());
    }
    out.begin_row(8);
    let b = c.bytes();
    out.text(b, s[0])?;
    out.text(b, s[1])?;
    out.text(b, s[2])?;
    out.text(b, s[3])?;
    out.text(b, s[4])?;
    out.text(b, s[5])?;
    if mode == 2 {
        out.null();
    } else {
        out.timestamptz_rfc3339(b, s[6])?;
    }
    out.jsonb_raw(b, s[7])?;
    Ok(())
}

fn page(body: &[u8], out: &mut CopyBuf, mode: u8) -> Result<u32, DecodeError> {
    let mut c: Cursor<'_> = Cursor::new(body);
    let mut rows = 0;
    c.expect(b'{')?;
    loop {
        match c.key()? {
            b"Resources" => {
                c.expect(b'[')?;
                if !c.try_close(b']')? {
                    loop {
                        item(&mut c, out, mode)?;
                        rows += 1;
                        if !c.comma_or_close(b']')? {
                            break;
                        }
                    }
                }
            }
            _ => c.skip()?,
        }
        if !c.comma_or_close(b'}')? {
            break;
        }
    }
    Ok(rows)
}

fn main() {
    let body = fixtures::body("ListResources", 1000, 1)
        .unwrap()
        .into_bytes();
    let mut out = CopyBuf::with_capacity(4 << 20);
    for (mode, name) in [
        (0u8, "spans only (no writes)"),
        (2, "writes, no timestamp parse"),
        (1, "full"),
    ] {
        for _ in 0..200 {
            out.reset();
            page(&body, &mut out, mode).unwrap();
        }
        let t = Instant::now();
        let iters = 2000;
        for _ in 0..iters {
            out.reset();
            std::hint::black_box(page(&body, &mut out, mode).unwrap());
        }
        let ns = t.elapsed().as_nanos() as f64 / iters as f64 / 1000.0;
        println!("{name:<28} {ns:>6.1} ns/row");
    }
}

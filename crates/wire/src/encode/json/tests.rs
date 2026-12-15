use aws_smithy_types::{base64, date_time::Format, primitive::Encoder, DateTime};

#[test]
fn verify_reference_outputs() {
    let mut b = Encoder::from(0.1_f32);
    println!("RYU_F32_01=[{}]", b.encode());
    let mut b = Encoder::from(f64::from(0.1_f32));
    println!("RYU_F64_WIDENED=[{}]", b.encode());
    let mut b = Encoder::from(0.5_f64);
    println!("RYU_F64_05=[{}]", b.encode());
    let mut b = Encoder::from(42.0_f64);
    println!("RYU_F64_42=[{}]", b.encode());
    let mut b = Encoder::from(1.0_f64);
    println!("RYU_F64_1=[{}]", b.encode());
    let mut b = Encoder::from(-2.5_f64);
    println!("RYU_F64_NEG=[{}]", b.encode());
    let mut b = Encoder::from(f64::INFINITY);
    println!("RYU_INF=[{}]", b.encode());
    let mut b = Encoder::from(123_i64);
    println!("ITOA=[{}]", b.encode());
    println!("BASE64=[{}]", base64::encode([0x00_u8, 0x01_u8, 0xFF_u8]));
    let dt = DateTime::from_secs_and_nanos(1704067200, 0);
    println!("TS_EPOCH=[{}]", dt.fmt(Format::EpochSeconds).unwrap_or_else(|e| e.to_string()));
    println!("TS_DATE=[{}]", dt.fmt(Format::DateTime).unwrap_or_else(|e| e.to_string()));
    println!("TS_HTTP=[{}]", dt.fmt(Format::HttpDate).unwrap_or_else(|e| e.to_string()));
    let dt2 = DateTime::from_secs_and_nanos(1704067200, 123000000);
    println!("TS_DATE_FRAC=[{}]", dt2.fmt(Format::DateTime).unwrap_or_else(|e| e.to_string()));
    let dt3 = DateTime::from_secs_and_nanos(0, 0);
    println!("TS_EPOCH0=[{}]", dt3.fmt(Format::EpochSeconds).unwrap_or_else(|e| e.to_string()));
    println!("TS_HTTP_EPOCH=[{}]", dt.fmt(Format::DateTimeWithOffset).unwrap_or_else(|e| e.to_string()));
}

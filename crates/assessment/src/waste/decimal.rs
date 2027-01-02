use std::fmt::{self, Write};

#[derive(Clone, Copy)]
pub(super) enum Style {
    Fixed,
    Compact,
    Cents,
    WholeCents,
}

struct Decimal {
    negative: bool,
    whole: u128,
    fraction: u128,
    width: usize,
}

impl Decimal {
    fn micros(amount: i128) -> Self {
        let units = amount.unsigned_abs();
        Self {
            negative: amount < 0,
            whole: units / 1_000_000,
            fraction: units % 1_000_000,
            width: 6,
        }
    }

    fn scaled(amount: i128) -> Self {
        const SCALE: u128 = 10_u128.pow(crate::prices::p01::MONEY_SCALE);
        let units = amount.unsigned_abs();
        Self {
            negative: amount < 0,
            whole: units / SCALE,
            fraction: units % SCALE,
            width: 10,
        }
    }

    fn render<T>(self, style: Style, emit: impl FnOnce(fmt::Arguments<'_>) -> T) -> T {
        let Self {
            negative,
            whole,
            mut fraction,
            mut width,
        } = self;
        let sign = if negative { "-" } else { "" };
        if fraction == 0 {
            match style {
                Style::Compact => return emit(format_args!("{sign}{whole}")),
                Style::Cents | Style::WholeCents => return emit(format_args!("{sign}{whole}.00")),
                Style::Fixed => {}
            }
        }
        trim_trailing_zeros(style, &mut fraction, &mut width);
        if negative {
            emit(format_args!("-{whole}.{fraction:0width$}"))
        } else {
            emit(format_args!("{whole}.{fraction:0width$}"))
        }
    }
}

fn trim_trailing_zeros(style: Style, fraction: &mut u128, width: &mut usize) {
    if !matches!(style, Style::Compact | Style::Cents) {
        return;
    }
    let minimum = if matches!(style, Style::Cents) { 2 } else { 1 };
    for _ in minimum..*width {
        if !fraction.is_multiple_of(10) {
            break;
        }
        *fraction /= 10;
        *width = width.saturating_sub(1);
    }
}

pub(super) fn micros(amount: i128, style: Style) -> String {
    Decimal::micros(amount).render(style, fmt::format)
}
pub(super) fn scaled(amount: i128, style: Style) -> String {
    Decimal::scaled(amount).render(style, fmt::format)
}
pub(super) fn write_micros(out: &mut String, amount: i128, style: Style) -> fmt::Result {
    Decimal::micros(amount).render(style, |args| out.write_fmt(args))
}
pub(super) fn write_scaled(out: &mut String, amount: i128, style: Style) -> fmt::Result {
    Decimal::scaled(amount).render(style, |args| out.write_fmt(args))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reporting_styles_preserve_distinct_zero_and_precision_contracts() {
        for (style, whole, part, subcent) in [
            (Style::Fixed, "2.000000", "2.100000", "0.001200"),
            (Style::Compact, "2", "2.1", "0.0012"),
            (Style::Cents, "2.00", "2.10", "0.0012"),
            (Style::WholeCents, "2.00", "2.100000", "0.001200"),
        ] {
            assert_eq!(micros(2_000_000, style), whole);
            assert_eq!(micros(2_100_000, style), part);
            assert_eq!(micros(1_200, style), subcent);
        }
        assert_eq!(scaled(0, Style::Compact), "0");
        assert_eq!(scaled(125_000_000, Style::Compact), "0.0125");
        assert_eq!(scaled(1, Style::Fixed), "0.0000000001");
        assert_eq!(micros(-1, Style::Compact), "-0.000001");
        assert_eq!(
            micros(i128::MIN, Style::Compact),
            "-170141183460469231731687303715884.105728"
        );
        let mut out = String::from("USD ");
        write_scaled(&mut out, -10_000_000_001, Style::Compact)
            .expect("buffer accepts signed units");
        assert_eq!(out, "USD -1.0000000001");
    }
}

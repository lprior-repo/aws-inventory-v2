use inventory_assessment::finance::cur_line::{
    CurField, CurParseError, RawCurLine, parse_cur_line,
};

const OVERLONG_IDENTITY_BYTES: [u8; 4097] = {
    let mut bytes = [b'x'; 4097];
    bytes[0] = 0xc3;
    bytes[1] = 0xa9;
    bytes
};
const OVERLONG_IDENTITY: &str = match std::str::from_utf8(&OVERLONG_IDENTITY_BYTES) {
    Ok(text) => text,
    Err(_) => panic!("identity fixture must be UTF-8"),
};

fn period_text(year: u16, month: u8) -> [u8; 7] {
    let digit = |value: u16| b"0123456789"[usize::from(value % 10)];
    let month = u16::from(month);
    [
        digit(year / 1000),
        digit(year / 100),
        digit(year / 10),
        digit(year),
        b'-',
        digit(month / 10),
        digit(month),
    ]
}

fn assert_row(raw: &RawCurLine<'_>, expected_period: (u16, u8)) {
    let line = parse_cur_line(raw).expect("generated CUR row must be valid");
    assert_eq!(line.usage_account(), raw.usage_account);
    let period = line.billing_period();
    assert_eq!((period.year(), period.month()), expected_period);
    for (actual, expected) in [
        (line.period(), raw.period),
        (line.payer_account(), raw.payer_account),
        (line.region(), raw.region),
        (line.service(), raw.service),
        (line.usage(), raw.usage),
    ] {
        assert!(std::ptr::eq(actual, expected));
    }
    assert_eq!(
        line.amount().currency().code().as_slice(),
        raw.currency.as_bytes()
    );
    assert_eq!(line.amount().scaled_units(), -12_300_000_001);
}

fn check_period_neighbor(raw: RawCurLine<'_>, (year, month): (u16, u8), choice: u8) {
    let formatted;
    let period = match choice % 8 {
        variant @ 0..=2 => {
            formatted = match variant {
                0 => period_text(year, 13),
                1 => period_text(year, 0),
                _ => period_text(0, month),
            };
            std::str::from_utf8(&formatted).expect("generated period must be ASCII")
        }
        3 => "9999/12",
        4 => "999-012",
        5 => "9999-²",
        6 => "9999-1",
        _ => "",
    };
    let expected = if period.is_empty() {
        CurParseError::EmptyField(CurField::Period)
    } else {
        CurParseError::InvalidPeriod
    };
    assert_eq!(parse_cur_line(&RawCurLine { period, ..raw }), Err(expected));
}

fn replace_identity<'a>(raw: &mut RawCurLine<'a>, slot: u8, value: &'a str) -> CurField {
    let (target, field) = match slot % 5 {
        0 => (&mut raw.payer_account, CurField::PayerAccount),
        1 => {
            raw.usage_account = Some(value);
            return CurField::UsageAccount;
        }
        2 => (&mut raw.region, CurField::Region),
        3 => (&mut raw.service, CurField::Service),
        _ => (&mut raw.usage, CurField::Usage),
    };
    *target = value;
    field
}

fn check_identity_neighbor(mut raw: RawCurLine<'_>, period: (u16, u8), slot: u8, choice: u8) {
    let choice = choice % 5;
    let value = match choice {
        0 => " \u{2003}",
        1 => "open\0service",
        2 => "open\u{85}service",
        3 => "",
        _ => {
            replace_identity(&mut raw, slot, OVERLONG_IDENTITY.split_at(4096).0);
            assert_row(&raw, period);
            OVERLONG_IDENTITY
        }
    };
    let field = replace_identity(&mut raw, slot, value);
    let expected = match choice {
        3 => CurParseError::EmptyField(field),
        4 => CurParseError::FieldTooLong(field),
        _ => CurParseError::InvalidIdentity(field),
    };
    assert_eq!(parse_cur_line(&raw), Err(expected));
}

pub(super) fn check(input: &str) {
    let seed = input.strip_prefix("CUR\0").unwrap_or(input).as_bytes();
    let [
        year_hi,
        year_lo,
        month,
        identities,
        slot,
        identity,
        period,
        currency,
    ] = std::array::from_fn(|index| seed.get(index).copied().unwrap_or_default());
    let year_offset = u16::from(year_hi % 100) * 100 + u16::from(year_lo % 100);
    let expected_period = (9999 - year_offset % 9999, 12 - month % 12);
    let formatted = period_text(expected_period.0, expected_period.1);
    let choose = |bit, first, second| if identities & bit == 0 { first } else { second };
    let raw = RawCurLine {
        payer_account: choose(1, "111122223333", "777788889999"),
        usage_account: Some(choose(2, "444455556666", "222233334444")),
        region: choose(4, "eu-west-1", "eu-central-2"),
        service: choose(8, " Service é ", "New Service 雲"),
        usage: choose(16, "BoxUsage", "DataTransfer 雲"),
        period: std::str::from_utf8(&formatted).expect("generated period must be ASCII"),
        currency: choose(32, "EUR", "GBP"),
        amount: Some("-1.2300000001"),
        resource_id: None,
    };
    assert_row(&raw, expected_period);
    check_period_neighbor(raw, expected_period, period);
    check_identity_neighbor(raw, expected_period, slot, identity);

    let invalid = ["eur", "EU", "EURX", "EU0", "ÉR", "EuR", ""];
    let currency = invalid[usize::from(currency) % invalid.len()];
    assert_eq!(
        parse_cur_line(&RawCurLine { currency, ..raw }),
        Err(CurParseError::InvalidCurrency)
    );
}

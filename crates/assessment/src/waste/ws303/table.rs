use super::Rates;

pub(crate) fn rates() -> Rates {
    Rates {
        noncurrent_per_gib_month: Some(10),
        standard_per_gib_month: Some(23),
        cold_per_gib_month: Some(13),
        authoritative_s3_scope: true,
    }
}

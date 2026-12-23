//! Writes real-shaped AWS Data Exports CUR 2.0 exports: typed Parquet parts
//! (timestamps, doubles, strings, a map column, unprojected columns) and an
//! AWS-style manifest.

use parquet::basic::Compression;
use parquet::data_type::{ByteArray, ByteArrayType, DoubleType, Int64Type};
use parquet::file::properties::WriterProperties;
use parquet::file::writer::SerializedFileWriter;
use parquet::schema::parser::parse_message_type;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

pub const PERIOD: &str = "2026-01";
pub const JAN: i64 = 1_767_225_600_000;
pub const HOUR: i64 = 3_600_000;
pub const PAYER: &str = "123456789012";
pub const ACCOUNT_A: &str = "111111111111";
pub const ACCOUNT_B: &str = "222222222222";

#[derive(Clone, Debug)]
pub struct CurRow {
    pub period_start: Option<i64>,
    pub usage_account: Option<&'static str>,
    pub kind: &'static str,
    pub currency: &'static str,
    pub service: &'static str,
    pub region: Option<&'static str>,
    pub usage_amount: Option<f64>,
    pub cost: Option<f64>,
    pub reservation: Option<&'static str>,
    pub resource: Option<&'static str>,
}

pub fn usage(account: &'static str, cost: f64) -> CurRow {
    CurRow {
        period_start: Some(JAN),
        usage_account: Some(account),
        kind: "Usage",
        currency: "USD",
        service: "AmazonEC2",
        region: Some("us-east-1"),
        usage_amount: Some(1.0),
        cost: Some(cost),
        reservation: None,
        resource: None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Variant {
    /// The documented CUR 2.0 types, millisecond timestamps.
    Documented,
    /// Microsecond timestamps.
    Micros,
    /// The cost column written as a string.
    StringCost,
    /// No line_item_unblended_cost column.
    NoCost,
    /// No optional reservation and resource columns.
    NoOptional,
}

const STRING_COLUMNS: [&str; 7] = [
    "bill_payer_account_id",
    "line_item_usage_account_id",
    "line_item_line_item_type",
    "line_item_currency_code",
    "line_item_usage_type",
    "product_servicecode",
    "product_region_code",
];

fn schema(variant: Variant) -> String {
    let unit = if variant == Variant::Micros {
        "MICROS"
    } else {
        "MILLIS"
    };
    let mut fields = vec![
        "OPTIONAL BYTE_ARRAY identity_line_item_id (STRING);".to_owned(),
        format!("OPTIONAL INT64 bill_billing_period_start_date (TIMESTAMP({unit},true));"),
        format!("OPTIONAL INT64 line_item_usage_start_date (TIMESTAMP({unit},true));"),
        format!("OPTIONAL INT64 line_item_usage_end_date (TIMESTAMP({unit},true));"),
    ];
    fields.extend(STRING_COLUMNS.map(|name| format!("OPTIONAL BYTE_ARRAY {name} (STRING);")));
    fields.push("OPTIONAL DOUBLE line_item_usage_amount;".to_owned());
    match variant {
        Variant::StringCost => {
            fields.push("OPTIONAL BYTE_ARRAY line_item_unblended_cost (STRING);".to_owned())
        }
        Variant::NoCost => {}
        _ => fields.push("OPTIONAL DOUBLE line_item_unblended_cost;".to_owned()),
    }
    fields.push("OPTIONAL DOUBLE line_item_net_unblended_cost;".to_owned());
    if variant != Variant::NoOptional {
        fields.push("OPTIONAL BYTE_ARRAY reservation_reservation_a_r_n (STRING);".to_owned());
        fields.push("OPTIONAL BYTE_ARRAY line_item_resource_id (STRING);".to_owned());
    }
    fields.push(
        "OPTIONAL group product (MAP) { REPEATED group key_value { REQUIRED BYTE_ARRAY key (STRING); OPTIONAL BYTE_ARRAY value (STRING); } }"
            .to_owned(),
    );
    format!("message schema {{ {} }}", fields.join(" "))
}

fn strings(values: &[Option<String>]) -> (Vec<ByteArray>, Vec<i16>) {
    (
        values
            .iter()
            .flatten()
            .map(|value| ByteArray::from(value.as_str()))
            .collect(),
        values
            .iter()
            .map(|value| i16::from(value.is_some()))
            .collect(),
    )
}

/// Writes one SNAPPY Parquet part with `rows`.
pub fn write_part(path: &Path, rows: &[CurRow], variant: Variant) -> Result {
    let schema = Arc::new(parse_message_type(&schema(variant))?);
    let properties = Arc::new(
        WriterProperties::builder()
            .set_compression(Compression::SNAPPY)
            .build(),
    );
    let file = std::fs::File::create(path)?;
    let mut writer = SerializedFileWriter::new(file, schema, properties)?;
    let mut group = writer.next_row_group()?;
    let scale = if variant == Variant::Micros { 1_000 } else { 1 };
    let mut index = 0;
    while let Some(mut column) = group.next_column()? {
        let name = column_name(index, variant);
        index += 1;
        match name.as_str() {
            "bill_billing_period_start_date"
            | "line_item_usage_start_date"
            | "line_item_usage_end_date" => {
                let values: Vec<Option<i64>> = rows
                    .iter()
                    .map(|row| match name.as_str() {
                        "bill_billing_period_start_date" => row.period_start,
                        "line_item_usage_start_date" => Some(JAN + 4 * 24 * HOUR),
                        _ => Some(JAN + 4 * 24 * HOUR + if row.kind == "Usage" { HOUR } else { 0 }),
                    })
                    .map(|value| value.map(|value| value * scale))
                    .collect();
                let present: Vec<i64> = values.iter().flatten().copied().collect();
                let defs: Vec<i16> = values
                    .iter()
                    .map(|value| i16::from(value.is_some()))
                    .collect();
                column
                    .typed::<Int64Type>()
                    .write_batch(&present, Some(&defs), None)?;
            }
            "line_item_usage_amount"
            | "line_item_unblended_cost"
            | "line_item_net_unblended_cost"
                if variant != Variant::StringCost || name != "line_item_unblended_cost" =>
            {
                let values: Vec<Option<f64>> = rows
                    .iter()
                    .map(|row| match name.as_str() {
                        "line_item_usage_amount" => row.usage_amount,
                        "line_item_unblended_cost" => row.cost,
                        _ => None,
                    })
                    .collect();
                let present: Vec<f64> = values.iter().flatten().copied().collect();
                let defs: Vec<i16> = values
                    .iter()
                    .map(|value| i16::from(value.is_some()))
                    .collect();
                column
                    .typed::<DoubleType>()
                    .write_batch(&present, Some(&defs), None)?;
            }
            "key" | "value" => {
                // Empty product maps: defined map, no entries.
                let defs = vec![1i16; rows.len()];
                let reps = vec![0i16; rows.len()];
                column
                    .typed::<ByteArrayType>()
                    .write_batch(&[], Some(&defs), Some(&reps))?;
            }
            _ => {
                let values: Vec<Option<String>> = rows
                    .iter()
                    .enumerate()
                    .map(|(position, row)| string_value(&name, position, row))
                    .collect();
                let (present, defs) = strings(&values);
                column
                    .typed::<ByteArrayType>()
                    .write_batch(&present, Some(&defs), None)?;
            }
        }
        column.close()?;
    }
    group.close()?;
    writer.close()?;
    Ok(())
}

fn column_name(index: usize, variant: Variant) -> String {
    let schema = parse_message_type(&schema(variant)).ok();
    schema
        .map(|schema| parquet::schema::types::SchemaDescriptor::new(Arc::new(schema)))
        .and_then(|descriptor| {
            descriptor
                .columns()
                .get(index)
                .map(|column| column.name().to_owned())
        })
        .unwrap_or_default()
}

fn string_value(name: &str, position: usize, row: &CurRow) -> Option<String> {
    match name {
        "identity_line_item_id" => Some(format!("line-{position}")),
        "bill_payer_account_id" => Some(PAYER.to_owned()),
        "line_item_usage_account_id" => row.usage_account.map(str::to_owned),
        "line_item_line_item_type" => Some(row.kind.to_owned()),
        "line_item_currency_code" => Some(row.currency.to_owned()),
        "line_item_usage_type" => Some("USE1-BoxUsage:m7i.large".to_owned()),
        "product_servicecode" => Some(row.service.to_owned()),
        "product_region_code" => row.region.map(str::to_owned),
        "line_item_unblended_cost" => row.cost.map(|cost| cost.to_string()),
        "reservation_reservation_a_r_n" => row.reservation.map(str::to_owned),
        "line_item_resource_id" => row.resource.map(str::to_owned),
        _ => None,
    }
}

/// An export directory under construction.
pub struct ExportDir {
    pub root: tempfile::TempDir,
}

impl ExportDir {
    pub fn new() -> Result<Self> {
        let root = tempfile::tempdir()?;
        std::fs::create_dir_all(root.path().join(format!("data/BILLING_PERIOD={PERIOD}")))?;
        std::fs::create_dir_all(
            root.path()
                .join(format!("metadata/BILLING_PERIOD={PERIOD}")),
        )?;
        Ok(Self { root })
    }

    pub fn path(&self) -> PathBuf {
        self.root.path().to_path_buf()
    }

    pub fn data(&self, name: &str) -> PathBuf {
        self.root
            .path()
            .join(format!("data/BILLING_PERIOD={PERIOD}/{name}"))
    }

    pub fn uri(name: &str) -> String {
        format!("s3://billing-bucket/cur/cost-export/data/BILLING_PERIOD={PERIOD}/{name}")
    }

    /// Writes `cost-export-Manifest.json` in the AWS layout.
    pub fn manifest(&self, files: &[String], row_count: usize) -> Result {
        self.manifest_named("cost-export-Manifest.json", files, row_count)
    }

    pub fn manifest_named(&self, name: &str, files: &[String], row_count: usize) -> Result {
        let manifest = serde_json::json!({
            "executionId": "6d3b6b2c-0000-4000-8000-000000000001",
            "exportArn": "arn:aws:bcm-data-exports:us-east-1:123456789012:export/cost-export-abc",
            "columns": [
                {"name": "bill_billing_period_start_date", "type": "timestamp"},
                {"name": "line_item_unblended_cost", "type": "double"},
                {"name": "product", "type": "map<string,string>"}
            ],
            "dataFiles": files,
            "additionalOutputFiles": [],
            "additionalInfo": {"rowCount": row_count, "compression": "PARQUET"},
        });
        std::fs::write(
            self.root
                .path()
                .join(format!("metadata/BILLING_PERIOD={PERIOD}/{name}")),
            serde_json::to_vec_pretty(&manifest)?,
        )?;
        Ok(())
    }
}

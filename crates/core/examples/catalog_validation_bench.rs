//! Standalone startup probe. Link this same source against baseline/current
//! release libraries to compare validation without catalog or I/O changes.

use inventory_core::catalog::{Catalog, MAX_CATALOG_BYTES, runtime::RuntimeCatalog};
use sha2::{Digest, Sha256};
use std::{error::Error, fmt::Write as _, fs::File, hint::black_box, io::Read, time::Instant};

type Failure = Box<dyn Error>;

fn read_input(path: &str) -> Result<Vec<u8>, Failure> {
    let limit = u64::try_from(MAX_CATALOG_BYTES)?
        .checked_add(1)
        .ok_or("catalog input bound overflow")?;
    let mut bytes = Vec::new();
    File::open(path)?.take(limit).read_to_end(&mut bytes)?;
    if bytes.len() > MAX_CATALOG_BYTES {
        return Err("catalog input exceeds its bound".into());
    }
    Ok(bytes)
}

fn service_validation(bytes: &[u8], sample: usize, report: bool) -> Result<(), Failure> {
    let catalog = Catalog::borrow(bytes)?;
    let started = Instant::now();
    let mut services = 0usize;
    let mut shapes = 0usize;
    for service in catalog.services()? {
        let service = black_box(service?);
        services = services.checked_add(1).ok_or("service count overflow")?;
        shapes = shapes
            .checked_add(service.shape_count())
            .ok_or("shape count overflow")?;
    }
    let elapsed = started.elapsed().as_nanos();
    if report {
        println!(
            "{{\"sample\":{sample},\"phase\":\"service_validation\",\"elapsed_ns\":{elapsed},\"services\":{services},\"shapes\":{shapes}}}"
        );
    }
    black_box((services, shapes));
    Ok(())
}

fn runtime_validation(bytes: &[u8], sample: usize, report: bool) -> Result<(), Failure> {
    let started = Instant::now();
    let runtime = RuntimeCatalog::from_bytes(black_box(bytes))?;
    let elapsed = started.elapsed().as_nanos();
    let plans = runtime.plans().len();
    let schemas = runtime.schemas().len();
    let relations = runtime.relationships().len();
    if report {
        println!(
            "{{\"sample\":{sample},\"phase\":\"runtime_catalog\",\"elapsed_ns\":{elapsed},\"plans\":{plans},\"schemas\":{schemas},\"relations\":{relations}}}"
        );
    }
    black_box(runtime);
    Ok(())
}

fn bounded_count(value: &str, minimum: usize, maximum: usize) -> Result<usize, Failure> {
    let count = value.parse::<usize>()?;
    if !(minimum..=maximum).contains(&count) {
        return Err("sample/warmup count is outside its bound".into());
    }
    Ok(count)
}

fn catalog_hash(bytes: &[u8]) -> Result<String, Failure> {
    let mut output = String::with_capacity(64);
    for byte in Sha256::digest(bytes) {
        write!(&mut output, "{byte:02x}")?;
    }
    Ok(output)
}

fn main() -> Result<(), Failure> {
    let args = std::env::args().skip(1).take(4).collect::<Vec<_>>();
    if args.len() != 3 {
        return Err("usage: catalog_validation_bench CATALOG SAMPLES WARMUPS".into());
    }
    let path = args.first().ok_or("missing catalog path")?;
    let samples = bounded_count(args.get(1).ok_or("missing samples")?, 1, 31)?;
    let warmups = bounded_count(args.get(2).ok_or("missing warmups")?, 0, 3)?;
    let bytes = read_input(path)?;
    let digest = catalog_hash(&bytes)?;
    println!(
        "{{\"catalog_bytes\":{},\"catalog_sha256\":\"{digest}\",\"samples\":{samples},\"warmups\":{warmups},\"file_io_excluded\":true}}",
        bytes.len()
    );
    for sample in 0..warmups {
        service_validation(&bytes, sample, false)?;
        runtime_validation(&bytes, sample, false)?;
    }
    for sample in 0..samples {
        service_validation(&bytes, sample, true)?;
        runtime_validation(&bytes, sample, true)?;
    }
    Ok(())
}

use criterion::{Criterion, Throughput, criterion_group, criterion_main};
use inventory_sdk_runtime::benchmark_turnstile_8000;

fn benchmark_turnstile(c: &mut Criterion) {
    let runtime = match tokio::runtime::Builder::new_current_thread().build() {
        Ok(runtime) => runtime,
        Err(error) => {
            eprintln!("turnstile benchmark runtime failed: {error}");
            std::process::exit(1);
        }
    };
    let mut group = c.benchmark_group("turnstile");
    group.throughput(Throughput::Elements(8_000));
    group.bench_function("8000_tickets_4000_origins", |bencher| {
        bencher.iter(|| {
            std::hint::black_box(runtime.block_on(benchmark_turnstile_8000()))
        });
    });
    group.finish();
}

criterion_group!(benches, benchmark_turnstile);
criterion_main!(benches);

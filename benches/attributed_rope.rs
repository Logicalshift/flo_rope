//! Timing benchmarks for the performance characteristics in `PERFORMANCE.md`.
//!
//! Run with `cargo bench --bench attributed_rope`. Compare the scaling between
//! input sizes, not just absolute times. Editing keeps the tree AVL-balanced, so
//! templates labelled `automatic` have AVL shape while `rebalanced` templates have
//! been rebuilt into a perfectly balanced tree. Deliberately degenerate trees are
//! constructed only by internal tests with automatic balancing suspended.
//! Construction, rebalancing, and iteration groups protect workloads whose
//! trade-offs differ from random-access performance.

use criterion::{BenchmarkId, Criterion, Throughput};
use flo_rope::{AttributedRope, Rope, RopeMut};
use std::hint::black_box;
use std::iter;
use std::ops::Range;
use std::time::{Duration, Instant};

// Keep the default run short enough to be useful locally. Criterion's command-line
// options can override these values for longer, more precise runs.
const WARM_UP: Duration = Duration::from_millis(250);
const MEASUREMENT: Duration = Duration::from_millis(500);
const SAMPLE_SIZE: usize = 10;

fn cells(count: usize) -> Vec<u64> {
    (0..count).map(|value| value as u64).collect()
}

fn distinct_rope(count: usize) -> AttributedRope<u64, u64> {
    let mut rope = AttributedRope::new();
    for value in 0..count {
        let pos = rope.len();
        rope.replace_attributes(pos..pos, iter::once(value as u64), value as u64 + 1);
    }
    rope
}

fn fragmented_rope(count: usize) -> AttributedRope<u64, u64> {
    let mut rope = distinct_rope(count);
    rope.set_attributes(0..count, 7);
    rope
}

fn sum_cells(rope: &AttributedRope<u64, impl PartialEq + Clone + Default>, count: usize) -> u64 {
    rope.read_cells(0..count).map(|value| *value).sum()
}

fn bench_append_distinct(criterion: &mut Criterion) {
    let mut group = criterion.benchmark_group("edit_append_distinct_runs");

    for count in [500, 1_000, 2_000, 4_000] {
        group.throughput(Throughput::Elements(count as u64));
        group.bench_with_input(
            BenchmarkId::from_parameter(count),
            &count,
            |bencher, &count| {
                bencher.iter_custom(|iterations| {
                    let mut total = Duration::ZERO;

                    for _ in 0..iterations {
                        let mut rope = AttributedRope::<u64, u64>::new();
                        let start = Instant::now();

                        for value in 0..count {
                            let pos = rope.len();
                            rope.replace_attributes(
                                pos..pos,
                                iter::once(value as u64),
                                value as u64 + 1,
                            );
                        }

                        total += start.elapsed();
                        // Setup and destruction are deliberately outside the measured interval.
                        drop(black_box(rope));
                    }

                    total
                });
            },
        );
    }

    group.finish();
}

fn bench_append_same_attribute(criterion: &mut Criterion) {
    let mut group = criterion.benchmark_group("edit_append_same_attribute");

    for count in [100_000, 200_000, 400_000] {
        group.throughput(Throughput::Elements(count as u64));
        group.bench_with_input(
            BenchmarkId::from_parameter(count),
            &count,
            |bencher, &count| {
                bencher.iter_custom(|iterations| {
                    let mut total = Duration::ZERO;

                    for _ in 0..iterations {
                        let mut rope = AttributedRope::<u64, ()>::new();
                        let start = Instant::now();

                        for value in 0..count {
                            let pos = rope.len();
                            rope.replace(pos..pos, iter::once(value as u64));
                        }

                        total += start.elapsed();
                        drop(black_box(rope));
                    }

                    total
                });
            },
        );
    }

    group.finish();
}

enum BenchOp {
    Replace(Range<usize>, Vec<u64>),
    ReplaceAttributes(Range<usize>, Vec<u64>, u64),
    SetAttributes(Range<usize>, u64),
}

fn random_ops(count: usize) -> Vec<BenchOp> {
    let mut random = 0x4d595df4d0f33173u64;
    let mut next_random = move || {
        random = random.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (random >> 32) as usize
    };
    let mut len = 1024usize;
    let mut ops = Vec::with_capacity(count);

    for _ in 0..count {
        let start = next_random() % (len + 1);
        let end = start + next_random() % (len - start + 1);
        match next_random() % 3 {
            0 => {
                let cells = (0..next_random() % 24).map(|_| next_random() as u64).collect::<Vec<_>>();
                len = len - (end - start) + cells.len();
                ops.push(BenchOp::Replace(start..end, cells));
            }
            1 => {
                let cells = (0..next_random() % 24).map(|_| next_random() as u64).collect::<Vec<_>>();
                len = len - (end - start) + cells.len();
                ops.push(BenchOp::ReplaceAttributes(start..end, cells, next_random() as u64 % 11));
            }
            _ => ops.push(BenchOp::SetAttributes(start..end, next_random() as u64 % 11)),
        }
    }

    ops
}

fn bench_random_edits(criterion: &mut Criterion) {
    let ops = random_ops(500);
    let mut template = distinct_rope(1024);
    template.rebalance();

    let mut group = criterion.benchmark_group("edit_random_balanced");
    group.throughput(Throughput::Elements(ops.len() as u64));
    group.bench_function("500_ops", |bencher| {
        bencher.iter_custom(|iterations| {
            let mut total = Duration::ZERO;
            for _ in 0..iterations {
                let mut rope = template.clone();
                let start = Instant::now();
                for op in &ops {
                    match op {
                        BenchOp::Replace(range, cells) => rope.replace(range.clone(), cells.clone()),
                        BenchOp::ReplaceAttributes(range, cells, attribute) => {
                            rope.replace_attributes(range.clone(), cells.clone(), *attribute)
                        }
                        BenchOp::SetAttributes(range, attribute) => rope.set_attributes(range.clone(), *attribute),
                    }
                }
                total += start.elapsed();
                drop(black_box(rope));
            }
            total
        });
    });
    group.finish();
}

fn bench_delete_all(criterion: &mut Criterion) {
    let mut group = criterion.benchmark_group("edit_delete_all");

    for count in [500, 1_000, 2_000] {
        let automatic = distinct_rope(count);
        let mut rebalanced = automatic.clone();
        rebalanced.rebalance();

        group.throughput(Throughput::Elements(count as u64));
        for (name, template) in [("automatic", automatic), ("rebalanced", rebalanced)] {
            group.bench_with_input(
                BenchmarkId::new(name, count),
                &template,
                |bencher, template| {
                    bencher.iter_custom(|iterations| {
                        let mut total = Duration::ZERO;

                        for _ in 0..iterations {
                            // Cloning the template is setup, not part of the deletion timing.
                            let mut rope = template.clone();
                            let start = Instant::now();
                            rope.replace(0..count, iter::empty());
                            total += start.elapsed();
                            drop(black_box(rope));
                        }

                        total
                    });
                },
            );
        }
    }

    group.finish();
}

fn bench_rebalance(criterion: &mut Criterion) {
    const COUNT: usize = 2_000;

    let mut group = criterion.benchmark_group("rebalance");
    group.throughput(Throughput::Elements(COUNT as u64));

    let automatic = distinct_rope(COUNT);
    let mut rebalanced = automatic.clone();
    rebalanced.rebalance();

    for (name, template) in [("automatic", automatic), ("rebalanced", rebalanced)] {
        group.bench_with_input(
            BenchmarkId::new(name, COUNT),
            &template,
            |bencher, template| {
                bencher.iter_custom(|iterations| {
                    let mut total = Duration::ZERO;

                    for _ in 0..iterations {
                        let mut rope = template.clone();
                        let start = Instant::now();
                        rope.rebalance();
                        total += start.elapsed();
                        drop(black_box(rope));
                    }

                    total
                });
            },
        );
    }

    group.finish();
}

fn bench_rebalance_and_compact(criterion: &mut Criterion) {
    const COUNT: usize = 2_000;

    let mut group = criterion.benchmark_group("rebalance_and_compact");
    group.throughput(Throughput::Elements(COUNT as u64));

    let fragmented = fragmented_rope(COUNT);
    let mut compacted = fragmented.clone();
    compacted.rebalance_and_compact();

    for (name, template) in [("fragmented", fragmented), ("already_compacted", compacted)] {
        group.bench_with_input(
            BenchmarkId::new(name, COUNT),
            &template,
            |bencher, template| {
                bencher.iter_custom(|iterations| {
                    let mut total = Duration::ZERO;

                    for _ in 0..iterations {
                        let mut rope = template.clone();
                        let start = Instant::now();
                        rope.rebalance_and_compact();
                        total += start.elapsed();
                        drop(black_box(rope));
                    }

                    total
                });
            },
        );
    }

    group.finish();
}

fn bench_point_reads(criterion: &mut Criterion) {
    const COUNT: usize = 2_000;
    const LOOKUPS: usize = 500;

    let positions = (0..LOOKUPS)
        .map(|index| index.wrapping_mul(7_919) % COUNT)
        .collect::<Vec<_>>();
    let automatic = distinct_rope(COUNT);
    let mut rebalanced = automatic.clone();
    rebalanced.rebalance();

    let mut group = criterion.benchmark_group("read_point");
    group.throughput(Throughput::Elements(LOOKUPS as u64));

    for (name, rope) in [("automatic", automatic), ("rebalanced", rebalanced)] {
        group.bench_with_input(BenchmarkId::new(name, COUNT), &rope, |bencher, rope| {
            bencher.iter(|| {
                let mut checksum = 0;
                for &pos in &positions {
                    checksum += *rope.read_cells(pos..pos + 1).next().unwrap();
                }
                black_box(checksum)
            });
        });
    }

    group.finish();
}

fn bench_full_scans(criterion: &mut Criterion) {
    const COUNT: usize = 4_000;

    let automatic = distinct_rope(COUNT);
    let mut rebalanced = automatic.clone();
    rebalanced.rebalance();

    let mut group = criterion.benchmark_group("read_full_scan_distinct_runs");
    group.throughput(Throughput::Elements(COUNT as u64));

    for (name, rope) in [("automatic", automatic), ("rebalanced", rebalanced)] {
        group.bench_with_input(BenchmarkId::new(name, COUNT), &rope, |bencher, rope| {
            bencher.iter(|| black_box(sum_cells(rope, COUNT)));
        });
    }

    group.finish();
}

fn bench_attribute_extents(criterion: &mut Criterion) {
    let mut group = criterion.benchmark_group("read_attribute_extent");

    for count in [500, 1_000, 2_000, 4_000] {
        // Structural rebalancing preserves the fragments; compaction coalesces them.
        let fragmented = fragmented_rope(count);
        let mut rebalanced = fragmented.clone();
        rebalanced.rebalance();
        let mut compacted = fragmented.clone();
        compacted.rebalance_and_compact();

        for (name, rope) in [
            ("fragmented", fragmented),
            ("rebalanced", rebalanced),
            ("compacted", compacted),
        ] {
            group.bench_with_input(BenchmarkId::new(name, count), &rope, |bencher, rope| {
                bencher.iter(|| {
                    let (attribute, extent) = rope.read_attributes(0);
                    black_box((attribute, extent))
                });
            });
        }
    }

    group.finish();
}

fn bench_bulk_construction(criterion: &mut Criterion) {
    let mut group = criterion.benchmark_group("construction_from_vec");

    for count in [1_000_000, 4_000_000, 16_000_000] {
        group.throughput(Throughput::Elements(count as u64));
        group.bench_with_input(
            BenchmarkId::from_parameter(count),
            &count,
            |bencher, &count| {
                bencher.iter_custom(|iterations| {
                    let mut total = Duration::ZERO;

                    for _ in 0..iterations {
                        // Generating the input is setup. Moving it into the rope is measured.
                        let input = cells(count);
                        let start = Instant::now();
                        let rope = AttributedRope::<u64, ()>::from(input);
                        total += start.elapsed();
                        drop(black_box(rope));
                    }

                    total
                });
            },
        );
    }

    group.finish();
}

fn bench_streaming_construction(criterion: &mut Criterion) {
    let mut group = criterion.benchmark_group("construction_from_stream");

    for count in [1_000_000, 4_000_000, 16_000_000] {
        group.throughput(Throughput::Elements(count as u64));
        group.bench_with_input(
            BenchmarkId::from_parameter(count),
            &count,
            |bencher, &count| {
                bencher.iter_custom(|iterations| {
                    let mut total = Duration::ZERO;

                    for _ in 0..iterations {
                        // Generate cells on demand so no giant input allocation is present.
                        let mut next = 0u64;
                        let count = count as u64;
                        let stream = std::iter::from_fn(move || {
                            if next < count {
                                let value = next;
                                next += 1;
                                Some(value)
                            } else {
                                None
                            }
                        });

                        let start = Instant::now();
                        let rope = AttributedRope::<u64, ()>::from(stream);
                        total += start.elapsed();
                        drop(black_box(rope));
                    }

                    total
                });
            },
        );
    }

    group.finish();
}

fn bench_bulk_insert(criterion: &mut Criterion) {
    let mut group = criterion.benchmark_group("construction_bulk_insert");

    for count in [1_000_000, 4_000_000] {
        group.throughput(Throughput::Elements(count as u64));
        group.bench_with_input(
            BenchmarkId::from_parameter(count),
            &count,
            |bencher, &count| {
                bencher.iter_custom(|iterations| {
                    let mut total = Duration::ZERO;

                    for _ in 0..iterations {
                        let input = cells(count);
                        let mut rope = AttributedRope::<u64, ()>::from(vec![0, 1, 2, 3]);
                        let start = Instant::now();
                        rope.replace(2..2, input);
                        total += start.elapsed();
                        drop(black_box(rope));
                    }

                    total
                });
            },
        );
    }

    group.finish();
}

fn bench_iteration(criterion: &mut Criterion) {
    const COUNT: usize = 1_000_000;

    let input = cells(COUNT);
    let rope = AttributedRope::<u64, ()>::from(input.clone());
    let mut group = criterion.benchmark_group("iteration_u64_sum");
    group.throughput(Throughput::Elements(COUNT as u64));

    group.bench_function("vec_slice", |bencher| {
        bencher.iter(|| black_box(input.iter().copied().sum::<u64>()));
    });
    group.bench_function("rope_inherent", |bencher| {
        bencher.iter(|| black_box(sum_cells(&rope, COUNT)));
    });
    group.bench_function("rope_boxed_trait", |bencher| {
        bencher.iter(|| {
            black_box(
                Rope::read_cells(&rope, 0..COUNT)
                    .map(|value| *value)
                    .sum::<u64>(),
            )
        });
    });

    group.finish();
}

fn main() {
    let mut criterion = Criterion::default()
        .warm_up_time(WARM_UP)
        .measurement_time(MEASUREMENT)
        .sample_size(SAMPLE_SIZE)
        .configure_from_args();

    bench_append_distinct(&mut criterion);
    bench_append_same_attribute(&mut criterion);
    bench_random_edits(&mut criterion);
    bench_delete_all(&mut criterion);
    bench_rebalance(&mut criterion);
    bench_rebalance_and_compact(&mut criterion);
    bench_point_reads(&mut criterion);
    bench_full_scans(&mut criterion);
    bench_attribute_extents(&mut criterion);
    bench_bulk_construction(&mut criterion);
    bench_streaming_construction(&mut criterion);
    bench_bulk_insert(&mut criterion);
    bench_iteration(&mut criterion);

    criterion.final_summary();
}

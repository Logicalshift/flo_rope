//! Allocation benchmarks for `AttributedRope`.
//!
//! Run with `cargo bench --bench rope_memory`. This target intentionally does not
//! use Criterion: its counting allocator would add overhead to timing measurements.
//! Figures are requested bytes, not RSS; allocator metadata and rounding are excluded.

use flo_rope::{AttributedRope, Rope, RopeMut};
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::iter;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

struct TrackingAllocator;

static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for TrackingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let pointer = System.alloc(layout);
        if !pointer.is_null() {
            let new_live = LIVE.fetch_add(layout.size(), Ordering::Relaxed) + layout.size();
            PEAK.fetch_max(new_live, Ordering::Relaxed);
        }
        pointer
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let pointer = System.alloc_zeroed(layout);
        if !pointer.is_null() {
            let new_live = LIVE.fetch_add(layout.size(), Ordering::Relaxed) + layout.size();
            PEAK.fetch_max(new_live, Ordering::Relaxed);
        }
        pointer
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Ordering::Relaxed);
        System.dealloc(pointer, layout);
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let new_pointer = System.realloc(pointer, layout, new_size);
        if !new_pointer.is_null() {
            let new_live = if new_size >= layout.size() {
                let growth = new_size - layout.size();
                LIVE.fetch_add(growth, Ordering::Relaxed) + growth
            } else {
                let reduction = layout.size() - new_size;
                LIVE.fetch_sub(reduction, Ordering::Relaxed) - reduction
            };
            PEAK.fetch_max(new_live, Ordering::Relaxed);
        }
        new_pointer
    }
}

#[global_allocator]
static ALLOCATOR: TrackingAllocator = TrackingAllocator;

fn live() -> usize {
    LIVE.load(Ordering::Relaxed)
}

fn peak() -> usize {
    PEAK.load(Ordering::Relaxed)
}

fn reset_peak() {
    PEAK.store(live(), Ordering::Relaxed);
}

fn mib(bytes: usize) -> f64 {
    bytes as f64 / (1024.0 * 1024.0)
}

fn distinct_rope(count: usize) -> AttributedRope<u64, u64> {
    let mut rope = AttributedRope::new();
    for value in 0..count {
        let pos = rope.len();
        rope.replace_attributes(pos..pos, iter::once(value as u64), value as u64 + 1);
    }
    rope
}

fn retention_report(count: usize) {
    let baseline = live();
    reset_peak();

    let mut rope = distinct_rope(count);
    let built_live = live() - baseline;
    let built_peak = peak() - baseline;

    let start = Instant::now();
    rope.replace(0..count, iter::empty());
    let delete_time = start.elapsed();
    let deleted_live = live() - baseline;

    // Measure additional allocation needed by compaction from the deleted state.
    reset_peak();
    let compaction_baseline = live();
    let start = Instant::now();
    rope.rebalance();
    let rebalance_time = start.elapsed();
    let rebalance_peak = peak() - compaction_baseline;
    let rebalanced_live = live() - baseline;

    println!("\nretention: {count} distinct one-cell runs");
    println!(
        "  built:      live {:>9} B ({:>8.3} MiB), peak {:>9} B ({:>8.3} MiB)",
        built_live,
        mib(built_live),
        built_peak,
        mib(built_peak)
    );
    println!(
        "  deleted:    live {:>9} B ({:>8.3} MiB), {:>6.1}% of built; time {:?}",
        deleted_live,
        mib(deleted_live),
        deleted_live as f64 * 100.0 / built_live as f64,
        delete_time
    );
    println!(
        "  rebalanced: live {:>9} B ({:>8.3} MiB), additional peak {:>9} B; time {:?}",
        rebalanced_live,
        mib(rebalanced_live),
        rebalance_peak,
        rebalance_time
    );

    drop(black_box(rope));
}

fn bulk_construction_report(count: usize) {
    let baseline = live();
    reset_peak();

    let input = (0..count).map(|value| value as u64).collect::<Vec<_>>();
    let start = Instant::now();
    let rope = AttributedRope::<u64, ()>::from(input);
    let construction_time = start.elapsed();

    let final_live = live() - baseline;
    let peak_allocated = peak() - baseline;
    let checksum = rope.read_cells(0..count).map(|value| *value).sum::<u64>();

    println!("\nbulk construction: {count} u64 cells");
    println!(
        "  final live {:>9} B ({:>8.3} MiB), peak {:>9} B ({:>8.3} MiB), peak/final {:.3}x",
        final_live,
        mib(final_live),
        peak_allocated,
        mib(peak_allocated),
        peak_allocated as f64 / final_live as f64
    );
    println!(
        "  construction time {:?}; checksum {}",
        construction_time,
        black_box(checksum)
    );

    drop(black_box(rope));
}

fn streaming_construction_report(count: usize) {
    let baseline = live();
    reset_peak();

    // Generate cells on demand so the input itself requires no giant allocation.
    let mut next = 0u64;
    let count_u64 = count as u64;
    let stream = std::iter::from_fn(move || {
        if next < count_u64 {
            let value = next;
            next += 1;
            Some(value)
        } else {
            None
        }
    });

    let start = Instant::now();
    let rope = AttributedRope::<u64, ()>::from(stream);
    let construction_time = start.elapsed();

    let final_live = live() - baseline;
    let peak_allocated = peak() - baseline;
    let checksum = rope.read_cells(0..count).map(|value| *value).sum::<u64>();

    println!("\nstreaming construction: {count} u64 cells");
    println!(
        "  final live {:>9} B ({:>8.3} MiB), peak {:>9} B ({:>8.3} MiB), peak/final {:.3}x",
        final_live,
        mib(final_live),
        peak_allocated,
        mib(peak_allocated),
        peak_allocated as f64 / final_live as f64
    );
    println!(
        "  construction time {:?}; checksum {}",
        construction_time,
        black_box(checksum)
    );

    drop(black_box(rope));
}

fn main() {
    println!("AttributedRope requested-allocation benchmarks (not RSS)");
    println!(
        "AttributedRope<u64, u64> handle size: {} B",
        std::mem::size_of::<AttributedRope<u64, u64>>()
    );

    retention_report(4_000);
    for count in [1_000_000, 4_000_000] {
        bulk_construction_report(count);
        streaming_construction_report(count);
    }
}

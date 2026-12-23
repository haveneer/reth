#![allow(missing_docs, unreachable_pub)]
//! Changeset offset lookups: [`ChangesetOffsetReader`] (memory-mapped sidecar) against one
//! positional read (`pread`) of the record per lookup, from one thread and from many.

use criterion::{criterion_group, criterion_main, BenchmarkId, Criterion};
use reth_static_file_types::{ChangesetOffset, ChangesetOffsetReader, ChangesetOffsetWriter};
use std::{
    fs::File,
    hint::black_box,
    os::unix::fs::FileExt,
    path::Path,
    thread,
    time::{Duration, Instant},
};

/// Blocks in the sidecar: the default number of blocks per static file.
const BLOCKS: u64 = 500_000;

/// The lookup [`ChangesetOffsetReader`] made before it mapped the sidecar.
struct PreadReader {
    file: File,
    len: u64,
}

impl PreadReader {
    fn get(&self, block_index: u64) -> Option<ChangesetOffset> {
        if block_index >= self.len {
            return None;
        }
        let mut buf = [0u8; 16];
        self.file.read_exact_at(&mut buf, block_index * 16).unwrap();
        Some(ChangesetOffset::new(
            u64::from_le_bytes(buf[..8].try_into().unwrap()),
            u64::from_le_bytes(buf[8..].try_into().unwrap()),
        ))
    }
}

/// A cheap pseudo-random block index, so lookups spread over the whole sidecar.
const fn index(i: u64) -> u64 {
    i.wrapping_mul(0x9E37_79B9_7F4A_7C15) % BLOCKS
}

/// Runs `iters` lookups split over `threads` threads and returns the wall time.
fn run(threads: u64, iters: u64, lookup: impl Fn(u64) -> u64 + Sync) -> Duration {
    let per_thread = iters.div_ceil(threads);
    let start = Instant::now();
    thread::scope(|scope| {
        for t in 0..threads {
            let lookup = &lookup;
            scope.spawn(move || {
                let mut acc = 0u64;
                for i in 0..per_thread {
                    acc = acc.wrapping_add(lookup(t * per_thread + i));
                }
                black_box(acc)
            });
        }
    });
    start.elapsed()
}

fn write_sidecar(path: &Path) {
    let mut writer = ChangesetOffsetWriter::new(path, 0).unwrap();
    let mut offset = 0;
    for block in 0..BLOCKS {
        let num_changes = block % 7 + 1;
        writer.append(&ChangesetOffset::new(offset, num_changes)).unwrap();
        offset += num_changes;
    }
    writer.sync().unwrap();
}

fn changeset_offset_lookups(c: &mut Criterion) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("bench.csoff");
    write_sidecar(&path);

    let mmap = ChangesetOffsetReader::new(&path, BLOCKS).unwrap();
    let pread = PreadReader { file: File::open(&path).unwrap(), len: BLOCKS };

    let mut group = c.benchmark_group("changeset_offset_get");
    for threads in [1, 8, 64] {
        group.bench_with_input(BenchmarkId::new("mmap", threads), &threads, |b, &threads| {
            b.iter_custom(|iters| {
                run(threads, iters, |i| mmap.get(index(i)).unwrap().unwrap().num_changes())
            })
        });
        group.bench_with_input(BenchmarkId::new("pread", threads), &threads, |b, &threads| {
            b.iter_custom(|iters| {
                run(threads, iters, |i| pread.get(index(i)).unwrap().num_changes())
            })
        });
    }
    group.finish();

    // Opening: a jar is reloaded whenever a read-only provider sees a new MDBX commit.
    c.bench_function("changeset_offset_reader_open", |b| {
        b.iter(|| ChangesetOffsetReader::new(&path, BLOCKS).unwrap())
    });
}

criterion_group!(benches, changeset_offset_lookups);
criterion_main!(benches);

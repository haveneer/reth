//! [`RocksDBProvider`] implementation

mod invariants;
mod metrics;
mod provider;

pub use provider::{
    OwnedRocksReadSnapshot, PruneShardOutcome, PrunedIndices, RocksDBBatch, RocksDBBuilder,
    RocksDBIter, RocksDBProvider, RocksDBRawIter, RocksDBStats, RocksDBTableStats,
    RocksReadSnapshot, RocksTx,
};
pub(crate) use provider::{PendingRocksDBBatches, RocksDBWriteCtx};

/// The block cache [`RocksDBBuilder::with_block_cache`] takes, from the `rocksdb` crate reth
/// builds against.
pub use rocksdb::Cache as RocksDBCache;

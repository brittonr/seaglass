//! Out-of-core streaming planner, spill controller, and rolling integrity verifier.

mod batch;
pub mod engine;
pub mod integrity;
pub mod policy;
mod scratch;
pub mod types;

pub use engine::{execute_chunked_parquet_to_parquet, stream_lazy_frame_with_budget};
pub use integrity::{rolling_dataframe_blake3, RollingFrameHasher};
pub use policy::{first_eager_only_operator, plan_out_of_core_execution};
pub use types::{
    LazyStreamRequest, OutOfCoreParquetRunResult, OutOfCorePlan, OutOfCorePlanRequest,
    OutOfCoreStreamResult, OutOfCoreTelemetry, ParquetChunkRunRequest, StreamingMemoryBudget,
};

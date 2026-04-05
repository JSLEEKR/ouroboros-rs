//! 3-stage evaluation pipeline — Mechanical, Semantic, Consensus.

mod consensus;
mod mechanical;
mod pipeline;
mod semantic;

pub use consensus::{ConsensusEvaluator, ConsensusMode, ConsensusResult, Vote};
pub use mechanical::{MechanicalCheck, MechanicalEvaluator, MechanicalResult};
pub use pipeline::{EvalContext, EvalPipeline, PipelineResult, StageOutcome};
pub use semantic::{SemanticEvaluator, SemanticResult};

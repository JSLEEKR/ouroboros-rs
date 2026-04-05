//! Evolutionary loop — Wonder, Reflect, convergence detection.

mod convergence;
mod evloop;
mod reflect;
mod wonder;

pub use convergence::{ConvergenceChecker, ConvergenceSignal};
pub use evloop::{EvolutionaryLoop, LoopStatus};
pub use reflect::{Mutation, MutationType, ReflectEngine};
pub use wonder::{WonderEngine, WonderResult};

//! Socratic interview engine — multi-perspective questioning to crystallize requirements.

mod ambiguity;
mod engine;
mod perspectives;

pub use ambiguity::{AmbiguityScorer, AmbiguityWeights, ComponentScores};
pub use engine::{InterviewEngine, InterviewResult, InterviewState};
pub use perspectives::{Perspective, PerspectiveSelector};

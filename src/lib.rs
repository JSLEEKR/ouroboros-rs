//! ouroboros-rs — Spec-driven evolutionary workflow engine.
//!
//! A Rust reimplementation of [ouroboros](https://github.com/Q00/ouroboros),
//! providing a closed-loop system where specifications co-evolve with code
//! through Socratic questioning, seed crystallization, Double Diamond execution,
//! and multi-stage evaluation.
//!
//! # Architecture
//!
//! The engine follows a pipeline: Interview → Seed → Evolution Loop
//! (Wonder → Reflect → Execute → Evaluate → Converge).
//!
//! # Core Modules
//!
//! - [`interview`] — Socratic interview engine with multi-perspective panel
//! - [`seed`] — Immutable specification seeds with ontology schemas
//! - [`execution`] — Double Diamond execution with AC decomposition
//! - [`evaluation`] — 3-stage pipeline: Mechanical → Semantic → Consensus
//! - [`evolution`] — Evolutionary loop with convergence detection
//! - [`lineage`] — Generation tracking with typed events
//! - [`persistence`] — SQLite event store for session resume
//! - [`llm`] — Provider-agnostic LLM trait
//! - [`config`] — Engine configuration

pub mod config;
pub mod evaluation;
pub mod evolution;
pub mod execution;
pub mod interview;
pub mod lineage;
pub mod llm;
pub mod persistence;
pub mod seed;

// Re-export key types for convenience
pub use config::OuroborosConfig;
pub use evaluation::EvalPipeline;
pub use evolution::EvolutionaryLoop;
pub use interview::InterviewEngine;
pub use lineage::OuroborosEvent;
pub use llm::LlmAdapter;
pub use persistence::SqliteEventStore;
pub use seed::Seed;

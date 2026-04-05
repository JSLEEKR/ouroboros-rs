//! Lineage tracking — generation records, ontology deltas, and typed events.

mod events;
mod types;

pub use events::{OuroborosEvent, EventPayload};
pub use types::{GenerationRecord, GenerationStatus, OntologyDelta, OntologyLineage};

//! Immutable Seed types — the crystallized specification.

mod generator;
mod schema;

pub use generator::SeedGenerator;
pub use schema::{
    AcceptanceCriterion, ExitConditions, OntologyField, OntologySchema, Seed, SeedMetadata,
};

//! Immutable seed schema types.
//!
//! All seed types are immutable (no mutable methods). Mutations create new instances.
//! This mirrors the Python original's Pydantic frozen=True pattern.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// A typed field in the ontology schema.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OntologyField {
    /// Field name.
    pub name: String,
    /// Field type (e.g., "string", "integer", "boolean", "list", "object").
    pub field_type: String,
    /// Human-readable description.
    pub description: String,
}

impl OntologyField {
    pub fn new(name: impl Into<String>, field_type: impl Into<String>, description: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            field_type: field_type.into(),
            description: description.into(),
        }
    }
}

/// The ontology schema — defines the structure of the specification domain.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OntologySchema {
    /// Typed fields in the ontology.
    pub fields: Vec<OntologyField>,
}

impl OntologySchema {
    pub fn new(fields: Vec<OntologyField>) -> Self {
        Self { fields }
    }

    pub fn empty() -> Self {
        Self { fields: vec![] }
    }

    /// Get a field by name.
    pub fn get_field(&self, name: &str) -> Option<&OntologyField> {
        self.fields.iter().find(|f| f.name == name)
    }

    /// Check if a field exists.
    pub fn has_field(&self, name: &str) -> bool {
        self.fields.iter().any(|f| f.name == name)
    }

    /// Count of fields.
    pub fn field_count(&self) -> usize {
        self.fields.len()
    }
}

/// A single acceptance criterion.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AcceptanceCriterion {
    /// Unique identifier.
    pub id: String,
    /// Human-readable description.
    pub description: String,
    /// Priority (1 = highest).
    pub priority: u32,
    /// Whether this criterion is currently passing.
    pub passing: bool,
}

impl AcceptanceCriterion {
    pub fn new(id: impl Into<String>, description: impl Into<String>, priority: u32) -> Self {
        Self {
            id: id.into(),
            description: description.into(),
            priority,
            passing: false,
        }
    }

    /// Create a new criterion with passing status set.
    pub fn with_status(mut self, passing: bool) -> Self {
        self.passing = passing;
        self
    }
}

/// Conditions for exiting the evolutionary loop.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExitConditions {
    /// Minimum evaluation score to accept (0.0 - 1.0).
    pub min_eval_score: f64,
    /// All acceptance criteria must pass.
    pub all_ac_pass: bool,
    /// No regressions from previous generation.
    pub no_regressions: bool,
    /// Validation must pass.
    pub validation_passed: bool,
}

impl Default for ExitConditions {
    fn default() -> Self {
        Self {
            min_eval_score: 0.7,
            all_ac_pass: true,
            no_regressions: true,
            validation_passed: true,
        }
    }
}

/// Metadata about seed creation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SeedMetadata {
    /// Unique seed identifier.
    pub id: String,
    /// Generation number (1-based).
    pub generation: u32,
    /// When the seed was created.
    pub created_at: DateTime<Utc>,
    /// ID of the parent seed (None for generation 1).
    pub parent_id: Option<String>,
}

/// The immutable Seed — a crystallized specification.
///
/// Once created, a Seed cannot be modified. Evolutionary mutations
/// create a NEW Seed with a new generation number and parent reference.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Seed {
    /// The goal statement.
    pub goal: String,
    /// Constraints on the implementation.
    pub constraints: Vec<String>,
    /// Acceptance criteria.
    pub acceptance_criteria: Vec<AcceptanceCriterion>,
    /// The ontology schema.
    pub ontology: OntologySchema,
    /// Evaluation principles.
    pub evaluation_principles: Vec<String>,
    /// Exit conditions for the evolutionary loop.
    pub exit_conditions: ExitConditions,
    /// Seed metadata.
    pub metadata: SeedMetadata,
}

impl Seed {
    /// Create a new generation-1 seed.
    pub fn new(
        goal: impl Into<String>,
        constraints: Vec<String>,
        acceptance_criteria: Vec<AcceptanceCriterion>,
        ontology: OntologySchema,
        evaluation_principles: Vec<String>,
    ) -> Self {
        Self {
            goal: goal.into(),
            constraints,
            acceptance_criteria,
            ontology,
            evaluation_principles,
            exit_conditions: ExitConditions::default(),
            metadata: SeedMetadata {
                id: Uuid::new_v4().to_string(),
                generation: 1,
                created_at: Utc::now(),
                parent_id: None,
            },
        }
    }

    /// Create an evolved seed from this one with mutations applied.
    /// The new seed has generation+1 and references this seed as parent.
    pub fn evolve(
        &self,
        new_goal: Option<String>,
        new_constraints: Option<Vec<String>>,
        new_criteria: Option<Vec<AcceptanceCriterion>>,
        new_ontology: Option<OntologySchema>,
    ) -> Self {
        Self {
            goal: new_goal.unwrap_or_else(|| self.goal.clone()),
            constraints: new_constraints.unwrap_or_else(|| self.constraints.clone()),
            acceptance_criteria: new_criteria
                .unwrap_or_else(|| self.acceptance_criteria.clone()),
            ontology: new_ontology.unwrap_or_else(|| self.ontology.clone()),
            evaluation_principles: self.evaluation_principles.clone(),
            exit_conditions: self.exit_conditions.clone(),
            metadata: SeedMetadata {
                id: Uuid::new_v4().to_string(),
                generation: self.metadata.generation + 1,
                created_at: Utc::now(),
                parent_id: Some(self.metadata.id.clone()),
            },
        }
    }

    /// Check if all acceptance criteria are passing.
    pub fn all_criteria_passing(&self) -> bool {
        self.acceptance_criteria.iter().all(|ac| ac.passing)
    }

    /// Count passing criteria.
    pub fn passing_count(&self) -> usize {
        self.acceptance_criteria.iter().filter(|ac| ac.passing).count()
    }

    /// Total criteria count.
    pub fn criteria_count(&self) -> usize {
        self.acceptance_criteria.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_ontology() -> OntologySchema {
        OntologySchema::new(vec![
            OntologyField::new("name", "string", "The project name"),
            OntologyField::new("version", "integer", "Version number"),
        ])
    }

    fn sample_seed() -> Seed {
        Seed::new(
            "Build a CLI tool",
            vec!["Must be fast".into(), "No external deps".into()],
            vec![
                AcceptanceCriterion::new("AC-1", "Parses arguments", 1),
                AcceptanceCriterion::new("AC-2", "Outputs results", 2),
            ],
            sample_ontology(),
            vec!["Test coverage > 80%".into()],
        )
    }

    #[test]
    fn test_seed_creation() {
        let seed = sample_seed();
        assert_eq!(seed.goal, "Build a CLI tool");
        assert_eq!(seed.constraints.len(), 2);
        assert_eq!(seed.acceptance_criteria.len(), 2);
        assert_eq!(seed.metadata.generation, 1);
        assert!(seed.metadata.parent_id.is_none());
    }

    #[test]
    fn test_seed_immutability_via_evolve() {
        let seed1 = sample_seed();
        let seed2 = seed1.evolve(Some("New goal".into()), None, None, None);

        // Original unchanged
        assert_eq!(seed1.goal, "Build a CLI tool");
        assert_eq!(seed1.metadata.generation, 1);

        // Evolved seed has new values
        assert_eq!(seed2.goal, "New goal");
        assert_eq!(seed2.metadata.generation, 2);
        assert_eq!(seed2.metadata.parent_id.as_deref(), Some(seed1.metadata.id.as_str()));
    }

    #[test]
    fn test_seed_evolve_preserves_unchanged() {
        let seed1 = sample_seed();
        let seed2 = seed1.evolve(None, None, None, None);

        assert_eq!(seed2.goal, seed1.goal);
        assert_eq!(seed2.constraints, seed1.constraints);
        assert_eq!(seed2.acceptance_criteria, seed1.acceptance_criteria);
        assert_eq!(seed2.ontology, seed1.ontology);
    }

    #[test]
    fn test_seed_serialization() {
        let seed = sample_seed();
        let json = serde_json::to_string_pretty(&seed).unwrap();
        let deserialized: Seed = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.goal, seed.goal);
        assert_eq!(deserialized.metadata.generation, seed.metadata.generation);
    }

    #[test]
    fn test_ontology_field_lookup() {
        let schema = sample_ontology();
        assert!(schema.has_field("name"));
        assert!(!schema.has_field("nonexistent"));
        let field = schema.get_field("version").unwrap();
        assert_eq!(field.field_type, "integer");
    }

    #[test]
    fn test_acceptance_criteria_status() {
        let seed = sample_seed();
        assert!(!seed.all_criteria_passing());
        assert_eq!(seed.passing_count(), 0);

        let ac_passing = AcceptanceCriterion::new("AC-1", "Test", 1).with_status(true);
        assert!(ac_passing.passing);
    }

    #[test]
    fn test_ontology_schema_empty() {
        let schema = OntologySchema::empty();
        assert_eq!(schema.field_count(), 0);
        assert!(!schema.has_field("anything"));
    }

    #[test]
    fn test_exit_conditions_default() {
        let ec = ExitConditions::default();
        assert!((ec.min_eval_score - 0.7).abs() < f64::EPSILON);
        assert!(ec.all_ac_pass);
        assert!(ec.no_regressions);
        assert!(ec.validation_passed);
    }

    #[test]
    fn test_seed_multi_generation_chain() {
        let gen1 = sample_seed();
        let gen2 = gen1.evolve(Some("Gen2 goal".into()), None, None, None);
        let gen3 = gen2.evolve(Some("Gen3 goal".into()), None, None, None);

        assert_eq!(gen1.metadata.generation, 1);
        assert_eq!(gen2.metadata.generation, 2);
        assert_eq!(gen3.metadata.generation, 3);
        assert_eq!(gen3.metadata.parent_id.as_deref(), Some(gen2.metadata.id.as_str()));
    }
}

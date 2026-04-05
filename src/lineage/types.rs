//! Core lineage types — generation tracking and ontology delta calculation.

use crate::seed::{OntologyField, OntologySchema, Seed};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Status of a generation in the evolutionary loop.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum GenerationStatus {
    /// Generation is currently being executed.
    InProgress,
    /// Generation completed evaluation successfully.
    Completed,
    /// Generation failed evaluation.
    Failed,
    /// Generation was skipped (convergence detected early).
    Skipped,
}

/// Record of a single generation in the evolutionary loop.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GenerationRecord {
    /// Generation number (1-based).
    pub generation: u32,
    /// The seed used for this generation.
    pub seed_id: String,
    /// Status of this generation.
    pub status: GenerationStatus,
    /// Evaluation score (0.0 - 1.0).
    pub eval_score: Option<f64>,
    /// Number of passing acceptance criteria.
    pub ac_passing: usize,
    /// Total acceptance criteria.
    pub ac_total: usize,
    /// Ontology delta from previous generation.
    pub delta: Option<OntologyDelta>,
    /// When this generation started.
    pub started_at: DateTime<Utc>,
    /// When this generation completed.
    pub completed_at: Option<DateTime<Utc>>,
}

impl GenerationRecord {
    pub fn new(generation: u32, seed_id: String) -> Self {
        Self {
            generation,
            seed_id,
            status: GenerationStatus::InProgress,
            eval_score: None,
            ac_passing: 0,
            ac_total: 0,
            delta: None,
            started_at: Utc::now(),
            completed_at: None,
        }
    }

    pub fn complete(&mut self, score: f64, ac_passing: usize, ac_total: usize) {
        self.eval_score = Some(score);
        self.ac_passing = ac_passing;
        self.ac_total = ac_total;
        self.status = if score >= 0.7 {
            GenerationStatus::Completed
        } else {
            GenerationStatus::Failed
        };
        self.completed_at = Some(Utc::now());
    }
}

/// Represents the difference between two ontology schemas.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OntologyDelta {
    /// Fields added in the new schema.
    pub added: Vec<OntologyField>,
    /// Fields removed from the old schema.
    pub removed: Vec<OntologyField>,
    /// Fields modified (present in both but different).
    pub modified: Vec<(OntologyField, OntologyField)>,
    /// Fields unchanged.
    pub unchanged: Vec<OntologyField>,
}

impl OntologyDelta {
    /// Compute the delta between two ontology schemas.
    pub fn compute(old: &OntologySchema, new: &OntologySchema) -> Self {
        let mut added = Vec::new();
        let mut removed = Vec::new();
        let mut modified = Vec::new();
        let mut unchanged = Vec::new();

        // Find modified and unchanged fields
        for old_field in &old.fields {
            if let Some(new_field) = new.get_field(&old_field.name) {
                if old_field == new_field {
                    unchanged.push(old_field.clone());
                } else {
                    modified.push((old_field.clone(), new_field.clone()));
                }
            } else {
                removed.push(old_field.clone());
            }
        }

        // Find added fields
        for new_field in &new.fields {
            if !old.has_field(&new_field.name) {
                added.push(new_field.clone());
            }
        }

        Self {
            added,
            removed,
            modified,
            unchanged,
        }
    }

    /// Calculate similarity between two schemas (0.0 - 1.0).
    ///
    /// Weighted: name presence (0.5) + type match (0.3) + exact match (0.2)
    pub fn similarity(&self) -> f64 {
        let total_fields = self.added.len()
            + self.removed.len()
            + self.modified.len()
            + self.unchanged.len();

        if total_fields == 0 {
            return 1.0; // Both empty = identical
        }

        let total = total_fields as f64;

        // Name presence: fields that exist in both schemas (modified + unchanged)
        let name_present = (self.modified.len() + self.unchanged.len()) as f64;
        let name_score = name_present / total;

        // Type match: fields with same type (unchanged + modified where type matches)
        let type_matches = self.unchanged.len() as f64
            + self
                .modified
                .iter()
                .filter(|(old, new)| old.field_type == new.field_type)
                .count() as f64;
        let type_score = type_matches / total;

        // Exact match: unchanged fields
        let exact_score = self.unchanged.len() as f64 / total;

        // Weighted combination
        name_score * 0.5 + type_score * 0.3 + exact_score * 0.2
    }

    /// Check if there are no changes.
    pub fn is_empty(&self) -> bool {
        self.added.is_empty() && self.removed.is_empty() && self.modified.is_empty()
    }

    /// Total number of changes.
    pub fn change_count(&self) -> usize {
        self.added.len() + self.removed.len() + self.modified.len()
    }
}

/// Tracks the lineage of ontology evolution across generations.
pub struct OntologyLineage {
    records: Vec<GenerationRecord>,
}

impl OntologyLineage {
    pub fn new() -> Self {
        Self {
            records: Vec::new(),
        }
    }

    /// Add a generation record.
    pub fn add_record(&mut self, record: GenerationRecord) {
        self.records.push(record);
    }

    /// Get all records.
    pub fn records(&self) -> &[GenerationRecord] {
        &self.records
    }

    /// Get the latest generation number.
    pub fn current_generation(&self) -> u32 {
        self.records.last().map(|r| r.generation).unwrap_or(0)
    }

    /// Get the latest evaluation score.
    pub fn latest_score(&self) -> Option<f64> {
        self.records.last().and_then(|r| r.eval_score)
    }

    /// Get scores for the last N generations.
    pub fn recent_scores(&self, n: usize) -> Vec<f64> {
        self.records
            .iter()
            .rev()
            .take(n)
            .filter_map(|r| r.eval_score)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect()
    }

    /// Get deltas for the last N generations.
    pub fn recent_deltas(&self, n: usize) -> Vec<&OntologyDelta> {
        self.records
            .iter()
            .rev()
            .take(n)
            .filter_map(|r| r.delta.as_ref())
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect()
    }

    /// Compute the delta between the two most recent seeds.
    pub fn compute_latest_delta(old_seed: &Seed, new_seed: &Seed) -> OntologyDelta {
        OntologyDelta::compute(&old_seed.ontology, &new_seed.ontology)
    }
}

impl Default for OntologyLineage {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::seed::OntologyField;

    fn schema_abc() -> OntologySchema {
        OntologySchema::new(vec![
            OntologyField::new("a", "string", "Field A"),
            OntologyField::new("b", "integer", "Field B"),
            OntologyField::new("c", "boolean", "Field C"),
        ])
    }

    fn schema_bcd() -> OntologySchema {
        OntologySchema::new(vec![
            OntologyField::new("b", "integer", "Field B"),
            OntologyField::new("c", "string", "Field C modified"),
            OntologyField::new("d", "float", "Field D new"),
        ])
    }

    #[test]
    fn test_delta_compute() {
        let delta = OntologyDelta::compute(&schema_abc(), &schema_bcd());
        assert_eq!(delta.added.len(), 1); // d
        assert_eq!(delta.removed.len(), 1); // a
        assert_eq!(delta.modified.len(), 1); // c (type changed)
        assert_eq!(delta.unchanged.len(), 1); // b
    }

    #[test]
    fn test_delta_identical_schemas() {
        let schema = schema_abc();
        let delta = OntologyDelta::compute(&schema, &schema);
        assert!(delta.is_empty());
        assert_eq!(delta.unchanged.len(), 3);
        assert!((delta.similarity() - 1.0).abs() < f64::EPSILON);
    }

    #[test]
    fn test_delta_completely_different() {
        let old = OntologySchema::new(vec![OntologyField::new("x", "string", "X")]);
        let new = OntologySchema::new(vec![OntologyField::new("y", "integer", "Y")]);
        let delta = OntologyDelta::compute(&old, &new);
        assert_eq!(delta.added.len(), 1);
        assert_eq!(delta.removed.len(), 1);
        assert_eq!(delta.unchanged.len(), 0);
        assert!((delta.similarity() - 0.0).abs() < f64::EPSILON);
    }

    #[test]
    fn test_delta_empty_schemas() {
        let empty = OntologySchema::empty();
        let delta = OntologyDelta::compute(&empty, &empty);
        assert!((delta.similarity() - 1.0).abs() < f64::EPSILON);
    }

    #[test]
    fn test_delta_similarity_partial() {
        let delta = OntologyDelta::compute(&schema_abc(), &schema_bcd());
        let sim = delta.similarity();
        // 4 total fields (a removed, b unchanged, c modified, d added)
        // name_present = 2 (b, c) / 4 = 0.5
        // type_match = 1 (b) + 0 (c type differs) = 1/4 = 0.25
        // exact = 1 (b) / 4 = 0.25
        // sim = 0.5*0.5 + 0.25*0.3 + 0.25*0.2 = 0.25 + 0.075 + 0.05 = 0.375
        assert!((sim - 0.375).abs() < 0.001);
    }

    #[test]
    fn test_delta_change_count() {
        let delta = OntologyDelta::compute(&schema_abc(), &schema_bcd());
        assert_eq!(delta.change_count(), 3); // 1 added + 1 removed + 1 modified
    }

    #[test]
    fn test_lineage_new() {
        let lineage = OntologyLineage::new();
        assert_eq!(lineage.current_generation(), 0);
        assert!(lineage.latest_score().is_none());
    }

    #[test]
    fn test_lineage_add_records() {
        let mut lineage = OntologyLineage::new();
        let mut record1 = GenerationRecord::new(1, "seed-1".into());
        record1.complete(0.6, 2, 3);
        lineage.add_record(record1);

        let mut record2 = GenerationRecord::new(2, "seed-2".into());
        record2.complete(0.8, 3, 3);
        lineage.add_record(record2);

        assert_eq!(lineage.current_generation(), 2);
        assert!((lineage.latest_score().unwrap() - 0.8).abs() < f64::EPSILON);
    }

    #[test]
    fn test_lineage_recent_scores() {
        let mut lineage = OntologyLineage::new();
        for i in 1..=5 {
            let mut rec = GenerationRecord::new(i, format!("seed-{i}"));
            rec.complete(i as f64 * 0.15, i as usize, 5);
            lineage.add_record(rec);
        }

        let recent = lineage.recent_scores(3);
        assert_eq!(recent.len(), 3);
        assert!((recent[0] - 0.45).abs() < f64::EPSILON); // gen 3
    }

    #[test]
    fn test_generation_record_complete() {
        let mut record = GenerationRecord::new(1, "seed-1".into());
        assert_eq!(record.status, GenerationStatus::InProgress);

        record.complete(0.8, 3, 4);
        assert_eq!(record.status, GenerationStatus::Completed);
        assert!(record.completed_at.is_some());

        let mut failed_record = GenerationRecord::new(2, "seed-2".into());
        failed_record.complete(0.5, 1, 4);
        assert_eq!(failed_record.status, GenerationStatus::Failed);
    }

    #[test]
    fn test_delta_serialization() {
        let delta = OntologyDelta::compute(&schema_abc(), &schema_bcd());
        let json = serde_json::to_string(&delta).unwrap();
        let deserialized: OntologyDelta = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.added.len(), delta.added.len());
        assert_eq!(deserialized.removed.len(), delta.removed.len());
    }

    #[test]
    fn test_generation_status_serialization() {
        let status = GenerationStatus::Completed;
        let json = serde_json::to_string(&status).unwrap();
        let deserialized: GenerationStatus = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized, GenerationStatus::Completed);
    }
}

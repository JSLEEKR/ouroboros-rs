//! Configuration module for ouroboros-rs.

use serde::{Deserialize, Serialize};

/// Top-level configuration for the ouroboros engine.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OuroborosConfig {
    /// Maximum number of evolutionary generations.
    pub max_generations: u32,
    /// Ambiguity threshold to proceed from interview to seed generation.
    pub ambiguity_threshold: f64,
    /// Convergence threshold for ontology similarity.
    pub convergence_threshold: f64,
    /// Stagnation window size (consecutive similar generations).
    pub stagnation_window: usize,
    /// Maximum AC decomposition depth.
    pub max_decomposition_depth: u32,
    /// Minimum coverage threshold for mechanical evaluation.
    pub min_coverage: f64,
    /// Consensus vote threshold (fraction of models that must agree).
    pub consensus_threshold: f64,
    /// Number of models for consensus voting.
    pub consensus_model_count: usize,
}

impl Default for OuroborosConfig {
    fn default() -> Self {
        Self {
            max_generations: 30,
            ambiguity_threshold: 0.2,
            convergence_threshold: 0.95,
            stagnation_window: 3,
            max_decomposition_depth: 5,
            min_coverage: 0.7,
            consensus_threshold: 0.67,
            consensus_model_count: 3,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config() {
        let config = OuroborosConfig::default();
        assert_eq!(config.max_generations, 30);
        assert!((config.ambiguity_threshold - 0.2).abs() < f64::EPSILON);
        assert!((config.convergence_threshold - 0.95).abs() < f64::EPSILON);
        assert_eq!(config.stagnation_window, 3);
        assert_eq!(config.max_decomposition_depth, 5);
    }

    #[test]
    fn test_config_serialization() {
        let config = OuroborosConfig::default();
        let json = serde_json::to_string(&config).unwrap();
        let deserialized: OuroborosConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.max_generations, config.max_generations);
        assert!((deserialized.ambiguity_threshold - config.ambiguity_threshold).abs() < f64::EPSILON);
    }

    #[test]
    fn test_config_custom_values() {
        let config = OuroborosConfig {
            max_generations: 10,
            ambiguity_threshold: 0.1,
            convergence_threshold: 0.99,
            stagnation_window: 5,
            max_decomposition_depth: 3,
            min_coverage: 0.8,
            consensus_threshold: 0.75,
            consensus_model_count: 5,
        };
        assert_eq!(config.max_generations, 10);
        assert_eq!(config.consensus_model_count, 5);
    }
}

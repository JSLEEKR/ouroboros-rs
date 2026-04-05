//! Multi-signal convergence detection — stagnation, oscillation, gates.

use crate::lineage::{OntologyDelta, OntologyLineage};
use crate::seed::Seed;
use serde::{Deserialize, Serialize};

/// Signal indicating whether the evolutionary loop should continue or stop.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ConvergenceSignal {
    /// Continue evolving.
    Continue,
    /// Converged — ontology similarity above threshold.
    Converged { similarity: f64 },
    /// Stagnated — no improvement over window.
    Stagnated { window_size: usize },
    /// Oscillating — period-2 cycling detected.
    Oscillating { period: usize },
    /// All exit gates met.
    GatesMet { score: f64 },
    /// Max generations reached.
    MaxGenerations { generation: u32 },
}

impl ConvergenceSignal {
    /// Whether this signal means the loop should stop.
    pub fn should_stop(&self) -> bool {
        !matches!(self, Self::Continue)
    }

    /// Human-readable reason.
    pub fn reason(&self) -> String {
        match self {
            Self::Continue => "Continuing evolution".into(),
            Self::Converged { similarity } => {
                format!("Converged: ontology similarity {similarity:.3}")
            }
            Self::Stagnated { window_size } => {
                format!("Stagnated: no change over {window_size} generations")
            }
            Self::Oscillating { period } => {
                format!("Oscillating: period-{period} cycling detected")
            }
            Self::GatesMet { score } => format!("All gates met: score {score:.3}"),
            Self::MaxGenerations { generation } => {
                format!("Max generations reached: {generation}")
            }
        }
    }
}

/// Checks for convergence across multiple signals.
pub struct ConvergenceChecker {
    /// Similarity threshold for convergence.
    pub similarity_threshold: f64,
    /// Number of consecutive similar generations for stagnation.
    pub stagnation_window: usize,
    /// Maximum number of generations.
    pub max_generations: u32,
    /// Minimum evaluation score gate.
    pub min_eval_score: f64,
}

impl ConvergenceChecker {
    pub fn new(
        similarity_threshold: f64,
        stagnation_window: usize,
        max_generations: u32,
        min_eval_score: f64,
    ) -> Self {
        Self {
            similarity_threshold,
            stagnation_window,
            max_generations,
            min_eval_score,
        }
    }

    pub fn default_config() -> Self {
        Self {
            similarity_threshold: 0.95,
            stagnation_window: 3,
            max_generations: 30,
            min_eval_score: 0.7,
        }
    }

    /// Evaluate all convergence signals and return the most significant one.
    pub fn evaluate(
        &self,
        current_gen: u32,
        lineage: &OntologyLineage,
        current_seed: &Seed,
        previous_seed: Option<&Seed>,
        eval_score: Option<f64>,
        all_ac_pass: bool,
    ) -> ConvergenceSignal {
        // Check max generations
        if current_gen >= self.max_generations {
            return ConvergenceSignal::MaxGenerations {
                generation: current_gen,
            };
        }

        // Check exit gates
        if let Some(score) = eval_score {
            if score >= self.min_eval_score && all_ac_pass {
                return ConvergenceSignal::GatesMet { score };
            }
        }

        // Check ontology convergence
        if let Some(prev) = previous_seed {
            let delta = OntologyDelta::compute(&prev.ontology, &current_seed.ontology);
            let similarity = delta.similarity();
            if similarity >= self.similarity_threshold {
                return ConvergenceSignal::Converged { similarity };
            }
        }

        // Check stagnation (similarity unchanged over window)
        let recent_deltas = lineage.recent_deltas(self.stagnation_window);
        if recent_deltas.len() >= self.stagnation_window {
            let similarities: Vec<f64> = recent_deltas.iter().map(|d| d.similarity()).collect();
            if !similarities.is_empty() {
                let first = similarities[0];
                let all_similar = similarities.iter().all(|&s| (s - first).abs() < 0.01);
                if all_similar {
                    return ConvergenceSignal::Stagnated {
                        window_size: self.stagnation_window,
                    };
                }
            }
        }

        // Check oscillation (A→B→A→B pattern in scores)
        let recent_scores = lineage.recent_scores(4);
        if recent_scores.len() >= 4 {
            let a = recent_scores[0];
            let b = recent_scores[1];
            let c = recent_scores[2];
            let d = recent_scores[3];
            // Pattern: scores alternate between two values
            if (a - c).abs() < 0.02 && (b - d).abs() < 0.02 && (a - b).abs() > 0.05 {
                return ConvergenceSignal::Oscillating { period: 2 };
            }
        }

        ConvergenceSignal::Continue
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lineage::{GenerationRecord, OntologyLineage};
    use crate::seed::{AcceptanceCriterion, OntologyField, OntologySchema, Seed};

    fn make_seed(goal: &str, fields: Vec<OntologyField>) -> Seed {
        Seed::new(
            goal,
            vec![],
            vec![AcceptanceCriterion::new("AC-1", "test", 1)],
            OntologySchema::new(fields),
            vec![],
        )
    }

    #[test]
    fn test_continue_signal() {
        let checker = ConvergenceChecker::default_config();
        let lineage = OntologyLineage::new();
        let seed = make_seed("goal", vec![OntologyField::new("a", "string", "A")]);

        let signal = checker.evaluate(1, &lineage, &seed, None, Some(0.5), false);
        assert_eq!(signal, ConvergenceSignal::Continue);
        assert!(!signal.should_stop());
    }

    #[test]
    fn test_max_generations() {
        let checker = ConvergenceChecker::new(0.95, 3, 30, 0.7);
        let lineage = OntologyLineage::new();
        let seed = make_seed("goal", vec![]);

        let signal = checker.evaluate(30, &lineage, &seed, None, None, false);
        assert!(matches!(signal, ConvergenceSignal::MaxGenerations { .. }));
        assert!(signal.should_stop());
    }

    #[test]
    fn test_gates_met() {
        let checker = ConvergenceChecker::default_config();
        let lineage = OntologyLineage::new();
        let seed = make_seed("goal", vec![]);

        let signal = checker.evaluate(5, &lineage, &seed, None, Some(0.85), true);
        assert!(matches!(signal, ConvergenceSignal::GatesMet { .. }));
    }

    #[test]
    fn test_gates_not_met_low_score() {
        let checker = ConvergenceChecker::default_config();
        let lineage = OntologyLineage::new();
        let seed = make_seed("goal", vec![]);

        let signal = checker.evaluate(5, &lineage, &seed, None, Some(0.5), true);
        assert_eq!(signal, ConvergenceSignal::Continue);
    }

    #[test]
    fn test_gates_not_met_ac_fail() {
        let checker = ConvergenceChecker::default_config();
        let lineage = OntologyLineage::new();
        let seed = make_seed("goal", vec![]);

        let signal = checker.evaluate(5, &lineage, &seed, None, Some(0.9), false);
        assert_eq!(signal, ConvergenceSignal::Continue);
    }

    #[test]
    fn test_convergence_similar_ontology() {
        let checker = ConvergenceChecker::default_config();
        let lineage = OntologyLineage::new();

        let fields = vec![OntologyField::new("a", "string", "A")];
        let seed1 = make_seed("goal", fields.clone());
        let seed2 = make_seed("goal", fields);

        let signal = checker.evaluate(5, &lineage, &seed2, Some(&seed1), Some(0.5), false);
        assert!(matches!(signal, ConvergenceSignal::Converged { .. }));
    }

    #[test]
    fn test_no_convergence_different_ontology() {
        let checker = ConvergenceChecker::default_config();
        let lineage = OntologyLineage::new();

        let seed1 = make_seed("goal", vec![OntologyField::new("a", "string", "A")]);
        let seed2 = make_seed("goal", vec![OntologyField::new("b", "integer", "B")]);

        let signal = checker.evaluate(5, &lineage, &seed2, Some(&seed1), Some(0.5), false);
        assert_eq!(signal, ConvergenceSignal::Continue);
    }

    #[test]
    fn test_oscillation_detection() {
        let checker = ConvergenceChecker::default_config();
        let mut lineage = OntologyLineage::new();

        // Create alternating scores: 0.5, 0.7, 0.5, 0.7
        for (i, score) in [0.5, 0.7, 0.5, 0.7].iter().enumerate() {
            let mut rec = GenerationRecord::new((i + 1) as u32, format!("s{}", i + 1));
            rec.complete(*score, 1, 2);
            lineage.add_record(rec);
        }

        let seed = make_seed("goal", vec![]);
        let signal = checker.evaluate(5, &lineage, &seed, None, Some(0.5), false);
        assert!(matches!(signal, ConvergenceSignal::Oscillating { period: 2 }));
    }

    #[test]
    fn test_convergence_signal_reason() {
        assert!(!ConvergenceSignal::Continue.reason().is_empty());
        assert!(ConvergenceSignal::Converged { similarity: 0.96 }
            .reason()
            .contains("0.960"));
        assert!(ConvergenceSignal::Stagnated { window_size: 3 }
            .reason()
            .contains("3"));
    }

    #[test]
    fn test_convergence_signal_serialization() {
        let signal = ConvergenceSignal::GatesMet { score: 0.85 };
        let json = serde_json::to_string(&signal).unwrap();
        let deserialized: ConvergenceSignal = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized, signal);
    }
}

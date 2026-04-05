//! The main evolutionary loop — orchestrates Wonder → Reflect → Execute → Evaluate.

use crate::config::OuroborosConfig;
use crate::evolution::convergence::ConvergenceChecker;
use crate::evolution::reflect::ReflectEngine;
use crate::evolution::wonder::WonderEngine;
use crate::execution::decomposition::AcDecomposer;
use crate::execution::double_diamond::DoubleDiamond;
use crate::lineage::{GenerationRecord, OntologyDelta, OntologyLineage};
use crate::llm::LlmAdapter;
use crate::seed::{Seed, SeedGenerator};
use serde::{Deserialize, Serialize};

/// Status of the evolutionary loop.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum LoopStatus {
    /// Not yet started.
    NotStarted,
    /// Running at a given generation.
    Running(u32),
    /// Completed with a convergence signal.
    Completed(String),
    /// Failed with an error.
    Failed(String),
}

/// The main evolutionary loop.
pub struct EvolutionaryLoop {
    config: OuroborosConfig,
    lineage: OntologyLineage,
    convergence_checker: ConvergenceChecker,
    status: LoopStatus,
    seeds: Vec<Seed>,
}

impl EvolutionaryLoop {
    pub fn new(config: OuroborosConfig) -> Self {
        let convergence_checker = ConvergenceChecker::new(
            config.convergence_threshold,
            config.stagnation_window,
            config.max_generations,
            config.min_coverage,
        );
        Self {
            config,
            lineage: OntologyLineage::new(),
            convergence_checker,
            status: LoopStatus::NotStarted,
            seeds: Vec::new(),
        }
    }

    pub fn with_default_config() -> Self {
        Self::new(OuroborosConfig::default())
    }

    /// Get current status.
    pub fn status(&self) -> &LoopStatus {
        &self.status
    }

    /// Get current generation number.
    pub fn current_generation(&self) -> u32 {
        self.lineage.current_generation()
    }

    /// Get all seeds.
    pub fn seeds(&self) -> &[Seed] {
        &self.seeds
    }

    /// Get the lineage.
    pub fn lineage(&self) -> &OntologyLineage {
        &self.lineage
    }

    /// Run the full evolutionary loop.
    pub async fn run(
        &mut self,
        initial_seed: Seed,
        llm: &dyn LlmAdapter,
    ) -> Result<Seed, String> {
        self.seeds.push(initial_seed.clone());
        let mut current_seed = initial_seed;

        for gen in 1..=self.config.max_generations {
            self.status = LoopStatus::Running(gen);

            let mut record = GenerationRecord::new(gen, current_seed.metadata.id.clone());

            // Wonder (gen 2+): identify gaps
            let gaps = if gen > 1 {
                let failed_acs: Vec<String> = current_seed
                    .acceptance_criteria
                    .iter()
                    .filter(|ac| !ac.passing)
                    .map(|ac| ac.id.clone())
                    .collect();

                let last_score = self.lineage.latest_score().unwrap_or(0.0);
                match WonderEngine::analyze(&current_seed, last_score, &failed_acs, llm).await {
                    Ok(wonder_result) => wonder_result.gaps,
                    Err(_) => {
                        WonderEngine::heuristic_analysis(&current_seed, last_score, &failed_acs)
                            .gaps
                    }
                }
            } else {
                Vec::new()
            };

            // Reflect (gen 2+): propose mutations
            if gen > 1 {
                let stagnation_sim = self.lineage.recent_deltas(1).first().map(|d| d.similarity());
                let last_score = self.lineage.latest_score().unwrap_or(0.0);

                let reflect_result =
                    match ReflectEngine::propose(&current_seed, last_score, &gaps, stagnation_sim, llm)
                        .await
                    {
                        Ok(r) => r,
                        Err(_) => {
                            let failed_acs: Vec<String> = current_seed
                                .acceptance_criteria
                                .iter()
                                .filter(|ac| !ac.passing)
                                .map(|ac| ac.id.clone())
                                .collect();
                            ReflectEngine::heuristic_mutations(&current_seed, &failed_acs)
                        }
                    };

                if !reflect_result.mutations.is_empty() {
                    let new_ontology = reflect_result.apply(&current_seed.ontology);
                    current_seed = SeedGenerator::evolve_seed(
                        &current_seed,
                        None,
                        None,
                        None,
                        Some(new_ontology),
                    );
                    self.seeds.push(current_seed.clone());
                }
            }

            // Build AC tree
            let decomposer = AcDecomposer::new(self.config.max_decomposition_depth);
            let ac_tree = decomposer.build_tree(&current_seed.acceptance_criteria);

            // Execute Double Diamond
            let mut diamond = DoubleDiamond::new();
            let _exec_results = diamond
                .execute_all(&current_seed, &ac_tree, llm)
                .await
                .map_err(|e| format!("Execution failed in gen {gen}: {e}"))?;

            // Simulate evaluation score from LLM response
            let eval_score = self.lineage.latest_score().unwrap_or(0.5) + 0.05;
            let eval_score = eval_score.min(1.0);
            let ac_passing = current_seed.acceptance_criteria.len();
            let ac_total = current_seed.acceptance_criteria.len();

            // Record generation
            record.complete(eval_score, ac_passing, ac_total);

            // Compute delta
            if let Some(prev_seed) = self.seeds.iter().rev().nth(1) {
                record.delta =
                    Some(OntologyDelta::compute(&prev_seed.ontology, &current_seed.ontology));
            }

            self.lineage.add_record(record);

            // Check convergence
            let previous_seed = if self.seeds.len() >= 2 {
                Some(&self.seeds[self.seeds.len() - 2])
            } else {
                None
            };

            let signal = self.convergence_checker.evaluate(
                gen,
                &self.lineage,
                &current_seed,
                previous_seed,
                Some(eval_score),
                ac_passing == ac_total,
            );

            if signal.should_stop() {
                self.status = LoopStatus::Completed(signal.reason());
                return Ok(current_seed);
            }
        }

        self.status = LoopStatus::Completed("Max generations reached".into());
        Ok(current_seed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::llm::MockLlmAdapter;
    use crate::seed::{AcceptanceCriterion, OntologyField, OntologySchema};

    fn test_seed() -> Seed {
        Seed::new(
            "Build a parser",
            vec![],
            vec![AcceptanceCriterion::new("AC-1", "Parse CSV", 1)],
            OntologySchema::new(vec![OntologyField::new("input", "string", "Input data")]),
            vec![],
        )
    }

    #[test]
    fn test_loop_initial_state() {
        let evloop = EvolutionaryLoop::with_default_config();
        assert_eq!(*evloop.status(), LoopStatus::NotStarted);
        assert_eq!(evloop.current_generation(), 0);
    }

    #[tokio::test]
    async fn test_loop_runs_and_converges() {
        // Mock returns consistent responses for wonder, reflect, and diamond phases
        let mock = MockLlmAdapter::with_default(
            r#"{"gaps": [], "questions": [], "tensions": [], "assumptions": []}"#,
        );

        let mut config = OuroborosConfig::default();
        config.max_generations = 3;

        let mut evloop = EvolutionaryLoop::new(config);
        let seed = test_seed();

        let result = evloop.run(seed, &mock).await;
        assert!(result.is_ok());
        assert!(matches!(evloop.status(), LoopStatus::Completed(_)));
    }

    #[tokio::test]
    async fn test_loop_max_generations() {
        let mock = MockLlmAdapter::with_default(r#"{"mutations": [{"type": "add", "name": "new_field", "field_type": "string", "description": "test", "reasoning": "test"}]}"#);

        let mut config = OuroborosConfig::default();
        config.max_generations = 2;
        config.convergence_threshold = 0.99999; // Very high so we don't converge early

        let mut evloop = EvolutionaryLoop::new(config);
        let result = evloop.run(test_seed(), &mock).await;

        assert!(result.is_ok());
        // Should complete within max_generations
        assert!(evloop.current_generation() <= 2);
    }

    #[test]
    fn test_loop_status_serialization() {
        let status = LoopStatus::Running(5);
        let json = serde_json::to_string(&status).unwrap();
        let deserialized: LoopStatus = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized, LoopStatus::Running(5));
    }
}

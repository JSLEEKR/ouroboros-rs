//! Evaluation pipeline — orchestrates the 3-stage evaluation.

use crate::evaluation::consensus::{ConsensusEvaluator, ConsensusResult};
use crate::evaluation::mechanical::{MechanicalCheck, MechanicalEvaluator, MechanicalResult};
use crate::evaluation::semantic::{SemanticEvaluator, SemanticResult};
use crate::llm::LlmAdapter;
use crate::seed::Seed;
use serde::{Deserialize, Serialize};

/// Context for evaluation.
#[derive(Debug, Clone)]
pub struct EvalContext {
    /// The seed being evaluated against.
    pub seed: Seed,
    /// Artifacts to evaluate (source code, test output, etc.).
    pub artifacts: String,
    /// Pre-built mechanical checks (if running without shell).
    pub mechanical_checks: Option<Vec<MechanicalCheck>>,
    /// Minimum coverage threshold.
    pub min_coverage: f64,
    /// Number of consensus models.
    pub consensus_model_count: usize,
    /// Consensus vote threshold.
    pub consensus_threshold: f64,
}

impl EvalContext {
    pub fn new(seed: Seed, artifacts: impl Into<String>) -> Self {
        Self {
            seed,
            artifacts: artifacts.into(),
            mechanical_checks: None,
            min_coverage: 0.7,
            consensus_model_count: 3,
            consensus_threshold: 0.67,
        }
    }

    pub fn with_checks(mut self, checks: Vec<MechanicalCheck>) -> Self {
        self.mechanical_checks = Some(checks);
        self
    }
}

/// Outcome of a single pipeline stage.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum StageOutcome {
    /// Stage passed.
    Passed,
    /// Stage failed — pipeline should halt.
    Failed(String),
    /// Stage skipped.
    Skipped(String),
}

/// Complete pipeline result.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PipelineResult {
    /// Mechanical evaluation result.
    pub mechanical: Option<MechanicalResult>,
    /// Semantic evaluation result.
    pub semantic: Option<SemanticResult>,
    /// Consensus evaluation result.
    pub consensus: Option<ConsensusResult>,
    /// Stage outcomes.
    pub stage_outcomes: Vec<(String, StageOutcome)>,
    /// Overall pass/fail.
    pub passed: bool,
    /// Final composite score (0.0 - 1.0).
    pub score: f64,
}

impl PipelineResult {
    /// Get a human-readable summary.
    pub fn summary(&self) -> String {
        let mechanical_status = self
            .mechanical
            .as_ref()
            .map(|m| {
                if m.passed {
                    "PASS".to_string()
                } else {
                    format!("FAIL ({} failures)", m.failures().len())
                }
            })
            .unwrap_or_else(|| "SKIP".into());

        let semantic_status = self
            .semantic
            .as_ref()
            .map(|s| format!("score={:.2}", s.score))
            .unwrap_or_else(|| "SKIP".into());

        let consensus_status = self
            .consensus
            .as_ref()
            .map(|c| {
                if c.approved {
                    "APPROVED".to_string()
                } else {
                    "REJECTED".to_string()
                }
            })
            .unwrap_or_else(|| "SKIP".into());

        format!(
            "Pipeline: {} (score={:.2})\n  Mechanical: {}\n  Semantic: {}\n  Consensus: {}",
            if self.passed { "PASS" } else { "FAIL" },
            self.score,
            mechanical_status,
            semantic_status,
            consensus_status,
        )
    }
}

/// The 3-stage evaluation pipeline.
pub struct EvalPipeline;

impl EvalPipeline {
    /// Run the full pipeline: Mechanical -> Semantic -> Consensus.
    ///
    /// Early termination: if Mechanical fails, Semantic and Consensus are skipped.
    pub async fn run(
        ctx: &EvalContext,
        llm: &dyn LlmAdapter,
    ) -> Result<PipelineResult, String> {
        let mut result = PipelineResult {
            mechanical: None,
            semantic: None,
            consensus: None,
            stage_outcomes: Vec::new(),
            passed: false,
            score: 0.0,
        };

        // Stage 1: Mechanical
        let mechanical = if let Some(checks) = &ctx.mechanical_checks {
            let evaluator = MechanicalEvaluator::new(ctx.min_coverage);
            evaluator.evaluate_with_results(checks.clone())
        } else {
            // No checks configured — skip
            result
                .stage_outcomes
                .push(("mechanical".into(), StageOutcome::Skipped("No checks configured".into())));
            // Continue to semantic without mechanical gate
            MechanicalResult::from_checks(vec![], ctx.min_coverage)
        };

        let mech_passed = mechanical.passed;
        result.mechanical = Some(mechanical);

        if !mech_passed && ctx.mechanical_checks.is_some() {
            result
                .stage_outcomes
                .push(("mechanical".into(), StageOutcome::Failed("Mechanical checks failed".into())));
            return Ok(result);
        }

        result
            .stage_outcomes
            .push(("mechanical".into(), StageOutcome::Passed));

        // Stage 2: Semantic
        let semantic = SemanticEvaluator::evaluate(&ctx.seed, &ctx.artifacts, llm)
            .await
            .map_err(|e| format!("Semantic evaluation failed: {e}"))?;

        let semantic_score = semantic.score;
        result.semantic = Some(semantic);
        result
            .stage_outcomes
            .push(("semantic".into(), StageOutcome::Passed));

        // Stage 3: Consensus
        let consensus = ConsensusEvaluator::vote(
            &ctx.seed,
            &ctx.artifacts,
            semantic_score,
            llm,
            ctx.consensus_model_count,
            ctx.consensus_threshold,
        )
        .await
        .map_err(|e| format!("Consensus evaluation failed: {e}"))?;

        let consensus_approved = consensus.approved;
        result.consensus = Some(consensus);
        result.stage_outcomes.push((
            "consensus".into(),
            if consensus_approved {
                StageOutcome::Passed
            } else {
                StageOutcome::Failed("Consensus not reached".into())
            },
        ));

        // Compute final score and pass/fail
        result.score = semantic_score;
        result.passed = mech_passed && semantic_score >= 0.7 && consensus_approved;

        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::seed::{AcceptanceCriterion, OntologySchema, Seed};

    fn test_seed() -> Seed {
        Seed::new(
            "Build a parser",
            vec![],
            vec![AcceptanceCriterion::new("AC-1", "Parse CSV", 1)],
            OntologySchema::empty(),
            vec![],
        )
    }

    fn passing_checks() -> Vec<MechanicalCheck> {
        vec![
            MechanicalCheck::new("lint", "lint").pass("ok", 10),
            MechanicalCheck::new("test", "test").pass("ok", 20),
        ]
    }

    fn failing_checks() -> Vec<MechanicalCheck> {
        vec![
            MechanicalCheck::new("lint", "lint").pass("ok", 10),
            MechanicalCheck::new("test", "test").fail("3 failures", 20),
        ]
    }

    #[tokio::test]
    async fn test_pipeline_full_pass() {
        let mock = crate::llm::MockLlmAdapter::new();
        // Semantic
        mock.queue_response(r#"{"score": 0.85, "ac_compliance": [{"ac_id": "AC-1", "compliant": true, "reasoning": "OK", "confidence": 0.9}], "drift_detected": false, "gaming_signals": [], "issues": []}"#);
        // Consensus (3 votes)
        for _ in 0..3 {
            mock.queue_response(r#"{"approved": true, "reasoning": "Good", "confidence": 0.8}"#);
        }

        let ctx = EvalContext::new(test_seed(), "artifacts").with_checks(passing_checks());
        let result = EvalPipeline::run(&ctx, &mock).await.unwrap();

        assert!(result.passed);
        assert!((result.score - 0.85).abs() < f64::EPSILON);
    }

    #[tokio::test]
    async fn test_pipeline_mechanical_failure_halts() {
        let mock = crate::llm::MockLlmAdapter::with_default("should not be called");
        let ctx = EvalContext::new(test_seed(), "artifacts").with_checks(failing_checks());
        let result = EvalPipeline::run(&ctx, &mock).await.unwrap();

        assert!(!result.passed);
        assert!(result.semantic.is_none()); // skipped
        assert!(result.consensus.is_none()); // skipped
        assert_eq!(mock.call_count(), 0); // LLM not called
    }

    #[tokio::test]
    async fn test_pipeline_consensus_rejection() {
        let mock = crate::llm::MockLlmAdapter::new();
        // Semantic
        mock.queue_response(r#"{"score": 0.75, "ac_compliance": [], "drift_detected": false, "gaming_signals": [], "issues": []}"#);
        // Consensus - all reject
        for _ in 0..3 {
            mock.queue_response(r#"{"approved": false, "reasoning": "Bad", "confidence": 0.8}"#);
        }

        let ctx = EvalContext::new(test_seed(), "artifacts").with_checks(passing_checks());
        let result = EvalPipeline::run(&ctx, &mock).await.unwrap();

        assert!(!result.passed);
    }

    #[tokio::test]
    async fn test_pipeline_no_mechanical_checks() {
        let mock = crate::llm::MockLlmAdapter::new();
        mock.queue_response(r#"{"score": 0.9, "ac_compliance": [], "drift_detected": false, "gaming_signals": [], "issues": []}"#);
        for _ in 0..3 {
            mock.queue_response(r#"{"approved": true, "reasoning": "Good", "confidence": 0.9}"#);
        }

        let ctx = EvalContext::new(test_seed(), "artifacts");
        let result = EvalPipeline::run(&ctx, &mock).await.unwrap();

        assert!(result.passed);
    }

    #[test]
    fn test_pipeline_result_summary() {
        let result = PipelineResult {
            mechanical: Some(MechanicalResult::from_checks(passing_checks(), 0.7)),
            semantic: Some(crate::evaluation::SemanticResult {
                score: 0.85,
                ac_compliance: vec![],
                drift_detected: false,
                gaming_signals: vec![],
                issues: vec![],
            }),
            consensus: Some(ConsensusResult {
                mode: crate::evaluation::ConsensusMode::Voting { model_count: 3, threshold: 0.67 },
                votes: vec![],
                approved: true,
                summary: "ok".into(),
            }),
            stage_outcomes: vec![],
            passed: true,
            score: 0.85,
        };
        let summary = result.summary();
        assert!(summary.contains("PASS"));
        assert!(summary.contains("0.85"));
    }

    #[test]
    fn test_eval_context_builder() {
        let ctx = EvalContext::new(test_seed(), "artifacts")
            .with_checks(passing_checks());
        assert!(ctx.mechanical_checks.is_some());
        assert_eq!(ctx.mechanical_checks.unwrap().len(), 2);
    }
}

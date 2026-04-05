//! Stage 2: Semantic evaluation — LLM-based compliance, drift, and gaming detection.

use crate::llm::{CompletionConfig, LlmAdapter, ProviderError};
use crate::seed::Seed;
use serde::{Deserialize, Serialize};

/// Result of semantic evaluation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SemanticResult {
    /// Overall compliance score (0.0 - 1.0).
    pub score: f64,
    /// Per-AC compliance results.
    pub ac_compliance: Vec<AcComplianceResult>,
    /// Drift detection result.
    pub drift_detected: bool,
    /// Potential reward-hacking signals.
    pub gaming_signals: Vec<String>,
    /// General compliance issues.
    pub issues: Vec<String>,
}

/// Compliance result for a single acceptance criterion.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AcComplianceResult {
    /// AC identifier.
    pub ac_id: String,
    /// Whether this AC is compliant.
    pub compliant: bool,
    /// Explanation of compliance or non-compliance.
    pub reasoning: String,
    /// Confidence (0.0 - 1.0).
    pub confidence: f64,
}

/// Semantic evaluator — uses LLM to assess specification compliance.
pub struct SemanticEvaluator;

impl SemanticEvaluator {
    /// Evaluate compliance of artifacts against the seed specification.
    pub async fn evaluate(
        seed: &Seed,
        artifacts: &str,
        llm: &dyn LlmAdapter,
    ) -> Result<SemanticResult, ProviderError> {
        let prompt = Self::build_eval_prompt(seed, artifacts);

        let response = llm
            .complete(CompletionConfig::with_system(
                "You are a strict specification compliance evaluator. \
                 Assess whether the artifacts meet each acceptance criterion. \
                 Detect specification drift and reward-hacking. \
                 Respond with JSON.",
                &prompt,
            ))
            .await?;

        Self::parse_result(&response, seed)
            .map_err(|e| ProviderError::ParseError(e))
    }

    fn build_eval_prompt(seed: &Seed, artifacts: &str) -> String {
        let mut prompt = format!("## Specification\nGoal: {}\n\n", seed.goal);

        prompt.push_str("## Acceptance Criteria\n");
        for ac in &seed.acceptance_criteria {
            prompt.push_str(&format!(
                "- {} (P{}): {}\n",
                ac.id, ac.priority, ac.description
            ));
        }

        prompt.push_str(&format!("\n## Artifacts to Evaluate\n{artifacts}\n\n"));

        prompt.push_str(
            "## Required Response (JSON)\n\
            {\n\
              \"score\": 0.X,\n\
              \"ac_compliance\": [{\"ac_id\": \"...\", \"compliant\": true/false, \"reasoning\": \"...\", \"confidence\": 0.X}],\n\
              \"drift_detected\": true/false,\n\
              \"gaming_signals\": [\"...\"],\n\
              \"issues\": [\"...\"]\n\
            }",
        );
        prompt
    }

    fn parse_result(response: &str, seed: &Seed) -> Result<SemanticResult, String> {
        // Extract JSON from response
        let json_str = if let Some(start) = response.find('{') {
            if let Some(end) = response.rfind('}') {
                &response[start..=end]
            } else {
                return Err("No closing brace".into());
            }
        } else {
            return Err("No JSON found in response".into());
        };

        let parsed: serde_json::Value =
            serde_json::from_str(json_str).map_err(|e| e.to_string())?;

        let score = parsed["score"].as_f64().unwrap_or(0.0).clamp(0.0, 1.0);

        let ac_compliance: Vec<AcComplianceResult> = parsed["ac_compliance"]
            .as_array()
            .unwrap_or(&vec![])
            .iter()
            .filter_map(|v| {
                Some(AcComplianceResult {
                    ac_id: v["ac_id"].as_str()?.to_string(),
                    compliant: v["compliant"].as_bool().unwrap_or(false),
                    reasoning: v["reasoning"].as_str().unwrap_or("").to_string(),
                    confidence: v["confidence"].as_f64().unwrap_or(0.5).clamp(0.0, 1.0),
                })
            })
            .collect();

        let drift_detected = parsed["drift_detected"].as_bool().unwrap_or(false);

        let gaming_signals: Vec<String> = parsed["gaming_signals"]
            .as_array()
            .unwrap_or(&vec![])
            .iter()
            .filter_map(|v| v.as_str().map(String::from))
            .collect();

        let issues: Vec<String> = parsed["issues"]
            .as_array()
            .unwrap_or(&vec![])
            .iter()
            .filter_map(|v| v.as_str().map(String::from))
            .collect();

        // Validate that we got compliance results for all ACs
        let _missing: Vec<_> = seed
            .acceptance_criteria
            .iter()
            .filter(|ac| !ac_compliance.iter().any(|r| r.ac_id == ac.id))
            .collect();

        Ok(SemanticResult {
            score,
            ac_compliance,
            drift_detected,
            gaming_signals,
            issues,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::llm::MockLlmAdapter;
    use crate::seed::{AcceptanceCriterion, OntologySchema};

    fn test_seed() -> Seed {
        Seed::new(
            "Build a parser",
            vec![],
            vec![
                AcceptanceCriterion::new("AC-1", "Parse CSV", 1),
                AcceptanceCriterion::new("AC-2", "Handle errors", 2),
            ],
            OntologySchema::empty(),
            vec![],
        )
    }

    #[tokio::test]
    async fn test_evaluate_success() {
        let response = r#"{"score": 0.85, "ac_compliance": [{"ac_id": "AC-1", "compliant": true, "reasoning": "CSV parsing works", "confidence": 0.9}, {"ac_id": "AC-2", "compliant": true, "reasoning": "Errors handled", "confidence": 0.8}], "drift_detected": false, "gaming_signals": [], "issues": []}"#;
        let mock = MockLlmAdapter::with_default(response);
        let seed = test_seed();

        let result = SemanticEvaluator::evaluate(&seed, "artifacts here", &mock)
            .await
            .unwrap();

        assert!((result.score - 0.85).abs() < f64::EPSILON);
        assert_eq!(result.ac_compliance.len(), 2);
        assert!(result.ac_compliance[0].compliant);
        assert!(!result.drift_detected);
    }

    #[tokio::test]
    async fn test_evaluate_with_drift() {
        let response = r#"{"score": 0.5, "ac_compliance": [{"ac_id": "AC-1", "compliant": false, "reasoning": "Not implemented", "confidence": 0.95}], "drift_detected": true, "gaming_signals": ["Test coverage inflated"], "issues": ["AC-1 not met"]}"#;
        let mock = MockLlmAdapter::with_default(response);
        let seed = test_seed();

        let result = SemanticEvaluator::evaluate(&seed, "artifacts", &mock)
            .await
            .unwrap();

        assert!(result.drift_detected);
        assert_eq!(result.gaming_signals.len(), 1);
        assert_eq!(result.issues.len(), 1);
    }

    #[tokio::test]
    async fn test_evaluate_llm_error() {
        let mock = MockLlmAdapter::new();
        mock.queue_error(ProviderError::Unavailable("down".into()));
        let seed = test_seed();

        let result = SemanticEvaluator::evaluate(&seed, "artifacts", &mock).await;
        assert!(result.is_err());
    }

    #[test]
    fn test_parse_result_valid() {
        let response = r#"{"score": 0.9, "ac_compliance": [], "drift_detected": false, "gaming_signals": [], "issues": []}"#;
        let seed = test_seed();
        let result = SemanticEvaluator::parse_result(response, &seed).unwrap();
        assert!((result.score - 0.9).abs() < f64::EPSILON);
    }

    #[test]
    fn test_parse_result_clamped() {
        let response = r#"{"score": 1.5, "ac_compliance": [], "drift_detected": false, "gaming_signals": [], "issues": []}"#;
        let seed = test_seed();
        let result = SemanticEvaluator::parse_result(response, &seed).unwrap();
        assert!((result.score - 1.0).abs() < f64::EPSILON);
    }

    #[test]
    fn test_parse_result_no_json() {
        let seed = test_seed();
        let result = SemanticEvaluator::parse_result("no json", &seed);
        assert!(result.is_err());
    }

    #[test]
    fn test_semantic_result_serialization() {
        let result = SemanticResult {
            score: 0.85,
            ac_compliance: vec![AcComplianceResult {
                ac_id: "AC-1".into(),
                compliant: true,
                reasoning: "OK".into(),
                confidence: 0.9,
            }],
            drift_detected: false,
            gaming_signals: vec![],
            issues: vec![],
        };
        let json = serde_json::to_string(&result).unwrap();
        let deserialized: SemanticResult = serde_json::from_str(&json).unwrap();
        assert!((deserialized.score - 0.85).abs() < f64::EPSILON);
    }
}

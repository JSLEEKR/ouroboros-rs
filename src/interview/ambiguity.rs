//! Weighted ambiguity scoring — determines if interview has enough clarity.

use crate::llm::{CompletionConfig, LlmAdapter, ProviderError};
use serde::{Deserialize, Serialize};

/// Weights for different ambiguity components.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AmbiguityWeights {
    /// Weight for goal clarity (default 0.40).
    pub goal: f64,
    /// Weight for constraints clarity (default 0.30).
    pub constraints: f64,
    /// Weight for criteria clarity (default 0.30).
    pub criteria: f64,
    /// Weight for context clarity (brownfield only, default 0.0).
    pub context: f64,
}

impl AmbiguityWeights {
    /// Greenfield weights: goal 40%, constraints 30%, criteria 30%.
    pub fn greenfield() -> Self {
        Self {
            goal: 0.40,
            constraints: 0.30,
            criteria: 0.30,
            context: 0.0,
        }
    }

    /// Brownfield weights: goal 35%, constraints 25%, criteria 25%, context 15%.
    pub fn brownfield() -> Self {
        Self {
            goal: 0.35,
            constraints: 0.25,
            criteria: 0.25,
            context: 0.15,
        }
    }

    /// Validate that weights sum to 1.0 (within epsilon).
    pub fn is_valid(&self) -> bool {
        let sum = self.goal + self.constraints + self.criteria + self.context;
        (sum - 1.0).abs() < 0.001
    }
}

/// Scores for each ambiguity component (0.0 = ambiguous, 1.0 = crystal clear).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComponentScores {
    pub goal: f64,
    pub constraints: f64,
    pub criteria: f64,
    pub context: f64,
}

impl ComponentScores {
    /// Create with only greenfield components.
    pub fn greenfield(goal: f64, constraints: f64, criteria: f64) -> Self {
        Self {
            goal: goal.clamp(0.0, 1.0),
            constraints: constraints.clamp(0.0, 1.0),
            criteria: criteria.clamp(0.0, 1.0),
            context: 0.0,
        }
    }

    /// Create with all components including context (brownfield).
    pub fn brownfield(goal: f64, constraints: f64, criteria: f64, context: f64) -> Self {
        Self {
            goal: goal.clamp(0.0, 1.0),
            constraints: constraints.clamp(0.0, 1.0),
            criteria: criteria.clamp(0.0, 1.0),
            context: context.clamp(0.0, 1.0),
        }
    }
}

/// Computes the weighted ambiguity score.
pub struct AmbiguityScorer {
    weights: AmbiguityWeights,
}

impl AmbiguityScorer {
    pub fn new(weights: AmbiguityWeights) -> Self {
        Self { weights }
    }

    pub fn greenfield() -> Self {
        Self::new(AmbiguityWeights::greenfield())
    }

    pub fn brownfield() -> Self {
        Self::new(AmbiguityWeights::brownfield())
    }

    /// Compute ambiguity score from component scores.
    /// Returns a value between 0.0 (no ambiguity) and 1.0 (fully ambiguous).
    ///
    /// Formula: ambiguity = 1.0 - weighted_sum(component_scores)
    pub fn compute(&self, scores: &ComponentScores) -> f64 {
        let weighted_sum = scores.goal * self.weights.goal
            + scores.constraints * self.weights.constraints
            + scores.criteria * self.weights.criteria
            + scores.context * self.weights.context;

        (1.0 - weighted_sum).clamp(0.0, 1.0)
    }

    /// Check if ambiguity is below the given threshold (ready to proceed).
    pub fn is_clear(&self, scores: &ComponentScores, threshold: f64) -> bool {
        self.compute(scores) <= threshold
    }

    /// Score interview transcript using LLM.
    pub async fn score_with_llm(
        &self,
        transcript: &str,
        llm: &dyn LlmAdapter,
    ) -> Result<ComponentScores, ProviderError> {
        let prompt = format!(
            "Analyze this interview transcript and score each component from 0.0 (ambiguous) to 1.0 (clear).\n\n\
            Transcript:\n{transcript}\n\n\
            Respond with JSON: {{\"goal\": 0.X, \"constraints\": 0.X, \"criteria\": 0.X}}"
        );

        let response = llm
            .complete(CompletionConfig::with_system(
                "You are a requirements clarity assessor. Score each dimension precisely.",
                &prompt,
            ))
            .await?;

        Self::parse_scores(&response)
            .map_err(|e| ProviderError::ParseError(e.to_string()))
    }

    fn parse_scores(response: &str) -> Result<ComponentScores, String> {
        // Try to find JSON in response
        let json_str = if let Some(start) = response.find('{') {
            if let Some(end) = response.rfind('}') {
                &response[start..=end]
            } else {
                return Err("No closing brace found".into());
            }
        } else {
            return Err("No JSON object found in response".into());
        };

        let parsed: serde_json::Value =
            serde_json::from_str(json_str).map_err(|e| format!("JSON parse error: {e}"))?;

        let goal = parsed["goal"].as_f64().unwrap_or(0.0);
        let constraints = parsed["constraints"].as_f64().unwrap_or(0.0);
        let criteria = parsed["criteria"].as_f64().unwrap_or(0.0);
        let context = parsed["context"].as_f64().unwrap_or(0.0);

        Ok(ComponentScores {
            goal: goal.clamp(0.0, 1.0),
            constraints: constraints.clamp(0.0, 1.0),
            criteria: criteria.clamp(0.0, 1.0),
            context: context.clamp(0.0, 1.0),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::llm::MockLlmAdapter;

    #[test]
    fn test_greenfield_weights_valid() {
        assert!(AmbiguityWeights::greenfield().is_valid());
    }

    #[test]
    fn test_brownfield_weights_valid() {
        assert!(AmbiguityWeights::brownfield().is_valid());
    }

    #[test]
    fn test_perfect_clarity_zero_ambiguity() {
        let scorer = AmbiguityScorer::greenfield();
        let scores = ComponentScores::greenfield(1.0, 1.0, 1.0);
        let ambiguity = scorer.compute(&scores);
        assert!((ambiguity - 0.0).abs() < f64::EPSILON);
    }

    #[test]
    fn test_zero_clarity_full_ambiguity() {
        let scorer = AmbiguityScorer::greenfield();
        let scores = ComponentScores::greenfield(0.0, 0.0, 0.0);
        let ambiguity = scorer.compute(&scores);
        assert!((ambiguity - 1.0).abs() < f64::EPSILON);
    }

    #[test]
    fn test_partial_clarity() {
        let scorer = AmbiguityScorer::greenfield();
        let scores = ComponentScores::greenfield(0.8, 0.6, 0.7);
        let ambiguity = scorer.compute(&scores);
        // 1.0 - (0.8*0.4 + 0.6*0.3 + 0.7*0.3)
        // = 1.0 - (0.32 + 0.18 + 0.21)
        // = 1.0 - 0.71 = 0.29
        assert!((ambiguity - 0.29).abs() < 0.001);
    }

    #[test]
    fn test_brownfield_scoring() {
        let scorer = AmbiguityScorer::brownfield();
        let scores = ComponentScores::brownfield(0.9, 0.8, 0.7, 0.6);
        let ambiguity = scorer.compute(&scores);
        // 1.0 - (0.9*0.35 + 0.8*0.25 + 0.7*0.25 + 0.6*0.15)
        // = 1.0 - (0.315 + 0.2 + 0.175 + 0.09)
        // = 1.0 - 0.78 = 0.22
        assert!((ambiguity - 0.22).abs() < 0.001);
    }

    #[test]
    fn test_is_clear_below_threshold() {
        let scorer = AmbiguityScorer::greenfield();
        let scores = ComponentScores::greenfield(0.9, 0.9, 0.9);
        assert!(scorer.is_clear(&scores, 0.2));
    }

    #[test]
    fn test_is_not_clear_above_threshold() {
        let scorer = AmbiguityScorer::greenfield();
        let scores = ComponentScores::greenfield(0.5, 0.5, 0.5);
        assert!(!scorer.is_clear(&scores, 0.2));
    }

    #[test]
    fn test_scores_clamped() {
        let scores = ComponentScores::greenfield(1.5, -0.5, 0.5);
        assert!((scores.goal - 1.0).abs() < f64::EPSILON);
        assert!((scores.constraints - 0.0).abs() < f64::EPSILON);
    }

    #[test]
    fn test_ambiguity_clamped() {
        let scorer = AmbiguityScorer::greenfield();
        // Even with out-of-range component values, result is clamped
        let scores = ComponentScores {
            goal: 2.0,
            constraints: 2.0,
            criteria: 2.0,
            context: 0.0,
        };
        let ambiguity = scorer.compute(&scores);
        assert!(ambiguity >= 0.0);
        assert!(ambiguity <= 1.0);
    }

    #[tokio::test]
    async fn test_score_with_llm() {
        let mock = MockLlmAdapter::with_default(r#"{"goal": 0.9, "constraints": 0.7, "criteria": 0.8}"#);
        let scorer = AmbiguityScorer::greenfield();
        let result = scorer.score_with_llm("Q: What?\nA: A tool.", &mock).await;
        let scores = result.unwrap();
        assert!((scores.goal - 0.9).abs() < f64::EPSILON);
        assert!((scores.constraints - 0.7).abs() < f64::EPSILON);
    }

    #[tokio::test]
    async fn test_score_with_llm_error() {
        let mock = MockLlmAdapter::new();
        mock.queue_error(ProviderError::Unavailable("down".into()));
        let scorer = AmbiguityScorer::greenfield();
        let result = scorer.score_with_llm("transcript", &mock).await;
        assert!(result.is_err());
    }

    #[test]
    fn test_parse_scores_wrapped_text() {
        let response = "Here are the scores: {\"goal\": 0.85, \"constraints\": 0.7, \"criteria\": 0.6}";
        let scores = AmbiguityScorer::parse_scores(response).unwrap();
        assert!((scores.goal - 0.85).abs() < f64::EPSILON);
    }

    #[test]
    fn test_parse_scores_no_json() {
        let result = AmbiguityScorer::parse_scores("no json here");
        assert!(result.is_err());
    }
}

//! Wonder engine — Socratic gap analysis between generations.

use crate::llm::{CompletionConfig, LlmAdapter, ProviderError};
use crate::seed::Seed;
use serde::{Deserialize, Serialize};

/// Result of the Wonder analysis.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WonderResult {
    /// Gaps found in the current ontology.
    pub gaps: Vec<String>,
    /// Questions to explore in the next generation.
    pub questions: Vec<String>,
    /// Tensions between different parts of the specification.
    pub tensions: Vec<String>,
    /// Untested assumptions.
    pub assumptions: Vec<String>,
}

impl WonderResult {
    pub fn empty() -> Self {
        Self {
            gaps: Vec::new(),
            questions: Vec::new(),
            tensions: Vec::new(),
            assumptions: Vec::new(),
        }
    }

    /// Total number of findings.
    pub fn total_findings(&self) -> usize {
        self.gaps.len() + self.questions.len() + self.tensions.len() + self.assumptions.len()
    }

    /// Check if no issues were found.
    pub fn is_clean(&self) -> bool {
        self.total_findings() == 0
    }
}

/// The Wonder engine — analyzes gaps between evaluation results and specification.
pub struct WonderEngine;

impl WonderEngine {
    /// Analyze gaps using LLM.
    pub async fn analyze(
        current_seed: &Seed,
        eval_score: f64,
        failed_acs: &[String],
        llm: &dyn LlmAdapter,
    ) -> Result<WonderResult, ProviderError> {
        let prompt = Self::build_prompt(current_seed, eval_score, failed_acs);

        let response = llm
            .complete(CompletionConfig::with_system(
                "You are a Socratic analyst. Identify gaps, tensions, and untested assumptions \
                 in the specification. Focus only on issues relevant to the stated goal. \
                 Be specific and actionable.",
                &prompt,
            ))
            .await?;

        Ok(Self::parse_result(&response))
    }

    /// Heuristic fallback when LLM is unavailable.
    pub fn heuristic_analysis(
        current_seed: &Seed,
        eval_score: f64,
        failed_acs: &[String],
    ) -> WonderResult {
        let mut result = WonderResult::empty();

        // Gap: low score
        if eval_score < 0.5 {
            result.gaps.push(format!(
                "Evaluation score is low ({:.2}). Consider revising the approach.",
                eval_score
            ));
        }

        // Gap: failed ACs
        for ac in failed_acs {
            result
                .gaps
                .push(format!("Acceptance criterion '{}' failed.", ac));
            result
                .questions
                .push(format!("Why did '{}' fail? Is it achievable?", ac));
        }

        // Tension: many constraints
        if current_seed.constraints.len() > 5 {
            result.tensions.push(
                "Many constraints may conflict. Consider prioritizing.".into(),
            );
        }

        // Assumption: empty ontology
        if current_seed.ontology.field_count() == 0 {
            result
                .assumptions
                .push("Ontology has no fields. The domain model may be underspecified.".into());
        }

        // Assumption: no evaluation principles
        if current_seed.evaluation_principles.is_empty() {
            result
                .assumptions
                .push("No evaluation principles defined.".into());
        }

        result
    }

    fn build_prompt(seed: &Seed, eval_score: f64, failed_acs: &[String]) -> String {
        let mut prompt = format!(
            "Analyze this specification for gaps and tensions.\n\n\
             Goal: {}\nEval Score: {:.2}\n\n",
            seed.goal, eval_score
        );

        if !failed_acs.is_empty() {
            prompt.push_str("Failed Acceptance Criteria:\n");
            for ac in failed_acs {
                prompt.push_str(&format!("- {ac}\n"));
            }
            prompt.push('\n');
        }

        prompt.push_str("Ontology Fields:\n");
        for field in &seed.ontology.fields {
            prompt.push_str(&format!("- {} ({}): {}\n", field.name, field.field_type, field.description));
        }

        prompt.push_str(
            "\n\nRespond with JSON:\n\
            {\"gaps\": [...], \"questions\": [...], \"tensions\": [...], \"assumptions\": [...]}\n",
        );
        prompt
    }

    fn parse_result(response: &str) -> WonderResult {
        let json_str = match (response.find('{'), response.rfind('}')) {
            (Some(start), Some(end)) => &response[start..=end],
            _ => return WonderResult::empty(),
        };

        let parsed: serde_json::Value = match serde_json::from_str(json_str) {
            Ok(v) => v,
            Err(_) => return WonderResult::empty(),
        };

        let extract = |key: &str| -> Vec<String> {
            parsed[key]
                .as_array()
                .unwrap_or(&vec![])
                .iter()
                .filter_map(|v| v.as_str().map(String::from))
                .collect()
        };

        WonderResult {
            gaps: extract("gaps"),
            questions: extract("questions"),
            tensions: extract("tensions"),
            assumptions: extract("assumptions"),
        }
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
            vec!["Must be fast".into()],
            vec![AcceptanceCriterion::new("AC-1", "Parse CSV", 1)],
            OntologySchema::new(vec![OntologyField::new("input", "string", "Input data")]),
            vec!["Performance matters".into()],
        )
    }

    #[tokio::test]
    async fn test_wonder_analyze() {
        let mock = MockLlmAdapter::with_default(
            r#"{"gaps": ["Missing error handling spec"], "questions": ["What about malformed input?"], "tensions": ["Speed vs. correctness"], "assumptions": ["Input is always UTF-8"]}"#,
        );

        let result = WonderEngine::analyze(&test_seed(), 0.6, &["AC-1".into()], &mock)
            .await
            .unwrap();

        assert_eq!(result.gaps.len(), 1);
        assert_eq!(result.questions.len(), 1);
        assert_eq!(result.tensions.len(), 1);
        assert_eq!(result.assumptions.len(), 1);
        assert_eq!(result.total_findings(), 4);
    }

    #[tokio::test]
    async fn test_wonder_analyze_empty_response() {
        let mock = MockLlmAdapter::with_default("no json here");
        let result = WonderEngine::analyze(&test_seed(), 0.8, &[], &mock)
            .await
            .unwrap();
        assert!(result.is_clean());
    }

    #[test]
    fn test_heuristic_low_score() {
        let result = WonderEngine::heuristic_analysis(&test_seed(), 0.3, &[]);
        assert!(!result.gaps.is_empty());
        assert!(result.gaps[0].contains("low"));
    }

    #[test]
    fn test_heuristic_failed_acs() {
        let result = WonderEngine::heuristic_analysis(&test_seed(), 0.8, &["AC-1".into()]);
        assert!(!result.gaps.is_empty());
        assert!(!result.questions.is_empty());
    }

    #[test]
    fn test_heuristic_empty_ontology() {
        let seed = Seed::new(
            "goal",
            vec![],
            vec![],
            OntologySchema::empty(),
            vec![],
        );
        let result = WonderEngine::heuristic_analysis(&seed, 0.8, &[]);
        assert!(result.assumptions.iter().any(|a| a.contains("no fields")));
    }

    #[test]
    fn test_heuristic_many_constraints() {
        let seed = Seed::new(
            "goal",
            vec!["c1".into(), "c2".into(), "c3".into(), "c4".into(), "c5".into(), "c6".into()],
            vec![],
            OntologySchema::new(vec![OntologyField::new("f", "s", "d")]),
            vec!["p".into()],
        );
        let result = WonderEngine::heuristic_analysis(&seed, 0.8, &[]);
        assert!(result.tensions.iter().any(|t| t.contains("conflict")));
    }

    #[test]
    fn test_wonder_result_empty() {
        let result = WonderResult::empty();
        assert!(result.is_clean());
        assert_eq!(result.total_findings(), 0);
    }

    #[test]
    fn test_wonder_result_serialization() {
        let result = WonderResult {
            gaps: vec!["gap1".into()],
            questions: vec![],
            tensions: vec![],
            assumptions: vec!["assumption1".into()],
        };
        let json = serde_json::to_string(&result).unwrap();
        let deserialized: WonderResult = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.gaps.len(), 1);
    }
}

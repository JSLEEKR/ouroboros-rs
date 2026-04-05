//! Seed generation — transforms interview results into immutable Seeds.

use crate::interview::InterviewResult;
use crate::llm::{CompletionConfig, LlmAdapter, ProviderError};
use crate::seed::schema::*;

/// Error during seed generation.
#[derive(Debug, Clone)]
pub enum SeedGenError {
    /// LLM failed to generate seed.
    LlmError(ProviderError),
    /// Response could not be parsed into a seed.
    ParseError(String),
    /// Interview data is insufficient.
    InsufficientData(String),
}

impl std::fmt::Display for SeedGenError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::LlmError(e) => write!(f, "LLM error during seed generation: {e}"),
            Self::ParseError(msg) => write!(f, "Failed to parse seed: {msg}"),
            Self::InsufficientData(msg) => write!(f, "Insufficient interview data: {msg}"),
        }
    }
}

/// Generates Seeds from interview results or evolutionary mutations.
pub struct SeedGenerator;

impl SeedGenerator {
    /// Generate a seed from interview results using LLM extraction.
    pub async fn from_interview(
        interview: &InterviewResult,
        llm: &dyn LlmAdapter,
    ) -> Result<Seed, SeedGenError> {
        if interview.answers.is_empty() {
            return Err(SeedGenError::InsufficientData(
                "No interview answers provided".into(),
            ));
        }

        let prompt = Self::build_extraction_prompt(interview);
        let response = llm
            .complete(CompletionConfig::with_system(
                "You are a requirements engineer. Extract a structured specification seed from the interview transcript. Respond with valid JSON.",
                &prompt,
            ))
            .await
            .map_err(SeedGenError::LlmError)?;

        Self::parse_seed_response(&response, 1)
    }

    /// Generate an evolved seed from reflect mutations.
    pub fn evolve_seed(
        current: &Seed,
        new_goal: Option<String>,
        new_constraints: Option<Vec<String>>,
        new_criteria: Option<Vec<AcceptanceCriterion>>,
        new_ontology: Option<OntologySchema>,
    ) -> Seed {
        current.evolve(new_goal, new_constraints, new_criteria, new_ontology)
    }

    fn build_extraction_prompt(interview: &InterviewResult) -> String {
        let mut prompt = String::from("Extract a structured specification from this interview:\n\n");
        for (i, (q, a)) in interview
            .questions
            .iter()
            .zip(interview.answers.iter())
            .enumerate()
        {
            prompt.push_str(&format!("Q{}: {}\nA{}: {}\n\n", i + 1, q, i + 1, a));
        }
        prompt.push_str(
            "\nRespond with JSON: {\"goal\": \"...\", \"constraints\": [...], \"acceptance_criteria\": [{\"id\": \"AC-N\", \"description\": \"...\", \"priority\": N}], \"ontology_fields\": [{\"name\": \"...\", \"type\": \"...\", \"description\": \"...\"}], \"evaluation_principles\": [...]}",
        );
        prompt
    }

    fn parse_seed_response(response: &str, generation: u32) -> Result<Seed, SeedGenError> {
        // Try to extract JSON from the response (may be wrapped in markdown)
        let json_str = Self::extract_json(response)?;

        let parsed: serde_json::Value =
            serde_json::from_str(&json_str).map_err(|e| SeedGenError::ParseError(e.to_string()))?;

        let goal = parsed["goal"]
            .as_str()
            .ok_or_else(|| SeedGenError::ParseError("Missing 'goal' field".into()))?
            .to_string();

        let constraints: Vec<String> = parsed["constraints"]
            .as_array()
            .unwrap_or(&vec![])
            .iter()
            .filter_map(|v| v.as_str().map(String::from))
            .collect();

        let criteria: Vec<AcceptanceCriterion> = parsed["acceptance_criteria"]
            .as_array()
            .unwrap_or(&vec![])
            .iter()
            .filter_map(|v| {
                let id = v["id"].as_str()?;
                let desc = v["description"].as_str()?;
                let priority = v["priority"].as_u64().unwrap_or(1) as u32;
                Some(AcceptanceCriterion::new(id, desc, priority))
            })
            .collect();

        let ontology_fields: Vec<OntologyField> = parsed["ontology_fields"]
            .as_array()
            .unwrap_or(&vec![])
            .iter()
            .filter_map(|v| {
                let name = v["name"].as_str()?;
                let ft = v["type"].as_str().unwrap_or("string");
                let desc = v["description"].as_str().unwrap_or("");
                Some(OntologyField::new(name, ft, desc))
            })
            .collect();

        let principles: Vec<String> = parsed["evaluation_principles"]
            .as_array()
            .unwrap_or(&vec![])
            .iter()
            .filter_map(|v| v.as_str().map(String::from))
            .collect();

        let mut seed = Seed::new(
            goal,
            constraints,
            criteria,
            OntologySchema::new(ontology_fields),
            principles,
        );
        // Override generation if needed (for evolved seeds parsed from LLM)
        if generation > 1 {
            seed.metadata.generation = generation;
        }
        Ok(seed)
    }

    fn extract_json(response: &str) -> Result<String, SeedGenError> {
        // Try raw parse first
        if serde_json::from_str::<serde_json::Value>(response).is_ok() {
            return Ok(response.to_string());
        }
        // Try to find JSON in markdown code block
        if let Some(start) = response.find("```json") {
            if let Some(end) = response[start + 7..].find("```") {
                let json = response[start + 7..start + 7 + end].trim();
                return Ok(json.to_string());
            }
        }
        // Try to find bare JSON object
        if let Some(start) = response.find('{') {
            if let Some(end) = response.rfind('}') {
                let json = &response[start..=end];
                if serde_json::from_str::<serde_json::Value>(json).is_ok() {
                    return Ok(json.to_string());
                }
            }
        }
        Err(SeedGenError::ParseError(
            "Could not extract JSON from response".into(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::llm::MockLlmAdapter;

    fn mock_interview() -> InterviewResult {
        InterviewResult {
            questions: vec![
                "What is your project about?".into(),
                "What constraints do you have?".into(),
            ],
            answers: vec![
                "A CLI tool for parsing logs".into(),
                "Must handle files up to 1GB, no external services".into(),
            ],
            ambiguity_score: 0.15,
        }
    }

    #[tokio::test]
    async fn test_seed_from_interview() {
        let mock = MockLlmAdapter::with_default(
            r#"{"goal": "Parse log files efficiently", "constraints": ["Handle up to 1GB"], "acceptance_criteria": [{"id": "AC-1", "description": "Parse standard log format", "priority": 1}], "ontology_fields": [{"name": "log_entry", "type": "object", "description": "A single log entry"}], "evaluation_principles": ["Performance matters"]}"#,
        );

        let result = SeedGenerator::from_interview(&mock_interview(), &mock).await;
        let seed = result.unwrap();
        assert_eq!(seed.goal, "Parse log files efficiently");
        assert_eq!(seed.constraints.len(), 1);
        assert_eq!(seed.acceptance_criteria.len(), 1);
        assert_eq!(seed.ontology.field_count(), 1);
        assert_eq!(seed.metadata.generation, 1);
    }

    #[tokio::test]
    async fn test_seed_from_interview_empty_answers() {
        let mock = MockLlmAdapter::with_default("{}");
        let interview = InterviewResult {
            questions: vec![],
            answers: vec![],
            ambiguity_score: 1.0,
        };
        let result = SeedGenerator::from_interview(&interview, &mock).await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_seed_from_interview_llm_error() {
        let mock = MockLlmAdapter::new();
        mock.queue_error(ProviderError::Unavailable("down".into()));

        let result = SeedGenerator::from_interview(&mock_interview(), &mock).await;
        assert!(result.is_err());
    }

    #[test]
    fn test_parse_seed_response_markdown_wrapped() {
        let response = r#"Here is the seed:
```json
{"goal": "Test", "constraints": [], "acceptance_criteria": [], "ontology_fields": [], "evaluation_principles": []}
```
"#;
        let result = SeedGenerator::parse_seed_response(response, 1);
        assert!(result.is_ok());
        assert_eq!(result.unwrap().goal, "Test");
    }

    #[test]
    fn test_parse_seed_response_bare_json() {
        let response = r#"The extracted seed is: {"goal": "Test2", "constraints": ["fast"], "acceptance_criteria": [{"id": "AC-1", "description": "works", "priority": 1}], "ontology_fields": [], "evaluation_principles": []}"#;
        let result = SeedGenerator::parse_seed_response(response, 1);
        assert!(result.is_ok());
        assert_eq!(result.unwrap().goal, "Test2");
    }

    #[test]
    fn test_parse_seed_response_invalid() {
        let result = SeedGenerator::parse_seed_response("not json at all", 1);
        assert!(result.is_err());
    }

    #[test]
    fn test_evolve_seed() {
        let seed1 = Seed::new(
            "Original",
            vec!["c1".into()],
            vec![AcceptanceCriterion::new("AC-1", "test", 1)],
            OntologySchema::empty(),
            vec![],
        );
        let seed2 = SeedGenerator::evolve_seed(
            &seed1,
            Some("Evolved".into()),
            None,
            None,
            Some(OntologySchema::new(vec![OntologyField::new(
                "new_field", "string", "added",
            )])),
        );

        assert_eq!(seed2.goal, "Evolved");
        assert_eq!(seed2.constraints, seed1.constraints); // unchanged
        assert_eq!(seed2.ontology.field_count(), 1);
        assert_eq!(seed2.metadata.generation, 2);
    }

    #[test]
    fn test_extract_json_raw() {
        let result = SeedGenerator::extract_json(r#"{"key": "value"}"#);
        assert!(result.is_ok());
    }

    #[test]
    fn test_extract_json_no_json() {
        let result = SeedGenerator::extract_json("just plain text");
        assert!(result.is_err());
    }
}

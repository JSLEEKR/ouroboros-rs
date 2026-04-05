//! Reflect engine — proposes ontology mutations based on evaluation feedback.

use crate::llm::{CompletionConfig, LlmAdapter, ProviderError};
use crate::seed::{OntologyField, OntologySchema, Seed};
use serde::{Deserialize, Serialize};

/// Type of ontology mutation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum MutationType {
    /// Add a new field to the ontology.
    Add,
    /// Modify an existing field.
    Modify,
    /// Remove a field from the ontology.
    Remove,
}

/// A proposed mutation to the ontology.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Mutation {
    /// Type of mutation.
    pub mutation_type: MutationType,
    /// The field being affected.
    pub field: OntologyField,
    /// Reasoning for this mutation.
    pub reasoning: String,
}

/// Result of the Reflect analysis.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReflectResult {
    /// Proposed mutations.
    pub mutations: Vec<Mutation>,
    /// Whether any mutations were forced due to stagnation.
    pub forced: bool,
}

impl ReflectResult {
    pub fn empty() -> Self {
        Self {
            mutations: Vec::new(),
            forced: false,
        }
    }

    /// Apply mutations to produce a new ontology schema.
    pub fn apply(&self, current: &OntologySchema) -> OntologySchema {
        let mut fields = current.fields.clone();

        for mutation in &self.mutations {
            match mutation.mutation_type {
                MutationType::Add => {
                    if !fields.iter().any(|f| f.name == mutation.field.name) {
                        fields.push(mutation.field.clone());
                    }
                }
                MutationType::Modify => {
                    if let Some(existing) = fields.iter_mut().find(|f| f.name == mutation.field.name) {
                        *existing = mutation.field.clone();
                    }
                }
                MutationType::Remove => {
                    fields.retain(|f| f.name != mutation.field.name);
                }
            }
        }

        OntologySchema::new(fields)
    }

    /// Count mutations by type.
    pub fn count_by_type(&self, mt: &MutationType) -> usize {
        self.mutations.iter().filter(|m| &m.mutation_type == mt).count()
    }
}

/// The Reflect engine — proposes ontology mutations.
pub struct ReflectEngine;

impl ReflectEngine {
    /// Propose mutations using LLM based on wonder results and evaluation feedback.
    pub async fn propose(
        current_seed: &Seed,
        eval_score: f64,
        gaps: &[String],
        stagnation_similarity: Option<f64>,
        llm: &dyn LlmAdapter,
    ) -> Result<ReflectResult, ProviderError> {
        let is_stagnating = stagnation_similarity.map(|s| s >= 0.99).unwrap_or(false);

        let prompt = Self::build_prompt(current_seed, eval_score, gaps, is_stagnating);

        let response = llm
            .complete(CompletionConfig::with_system(
                "You are an ontology evolution expert. Propose minimal, targeted mutations \
                 to the specification ontology based on evaluation feedback. \
                 Each mutation must have a clear rationale.",
                &prompt,
            ))
            .await?;

        let mut result = Self::parse_result(&response);
        result.forced = is_stagnating;

        // If stagnating and no mutations proposed, force one
        if is_stagnating && result.mutations.is_empty() {
            result.mutations.push(Mutation {
                mutation_type: MutationType::Add,
                field: OntologyField::new(
                    "exploration_seed",
                    "string",
                    "Auto-added field to break stagnation",
                ),
                reasoning: "Forced mutation to break stagnation cycle".into(),
            });
        }

        Ok(result)
    }

    /// Simple heuristic-based mutations when LLM is unavailable.
    pub fn heuristic_mutations(
        current_seed: &Seed,
        failed_acs: &[String],
    ) -> ReflectResult {
        let mut mutations = Vec::new();

        // For each failed AC, suggest an ontology field
        for (i, ac_id) in failed_acs.iter().enumerate() {
            if let Some(ac) = current_seed.acceptance_criteria.iter().find(|a| &a.id == ac_id) {
                mutations.push(Mutation {
                    mutation_type: MutationType::Add,
                    field: OntologyField::new(
                        format!("fix_field_{}", i + 1),
                        "string",
                        format!("Added to address failed AC: {}", ac.description),
                    ),
                    reasoning: format!("AC '{}' failed, adding supporting ontology field", ac_id),
                });
            }
        }

        ReflectResult {
            mutations,
            forced: false,
        }
    }

    fn build_prompt(
        seed: &Seed,
        eval_score: f64,
        gaps: &[String],
        is_stagnating: bool,
    ) -> String {
        let mut prompt = format!(
            "Current ontology (generation {}):\n",
            seed.metadata.generation
        );
        for field in &seed.ontology.fields {
            prompt.push_str(&format!(
                "- {} ({}): {}\n",
                field.name, field.field_type, field.description
            ));
        }

        prompt.push_str(&format!("\nEval score: {eval_score:.2}\n"));

        if !gaps.is_empty() {
            prompt.push_str("\nIdentified gaps:\n");
            for gap in gaps {
                prompt.push_str(&format!("- {gap}\n"));
            }
        }

        if is_stagnating {
            prompt.push_str(
                "\nWARNING: The ontology has stagnated. You MUST propose at least one mutation.\n",
            );
        }

        prompt.push_str(
            "\nPropose mutations. Respond with JSON:\n\
            {\"mutations\": [{\"type\": \"add|modify|remove\", \"name\": \"...\", \"field_type\": \"...\", \"description\": \"...\", \"reasoning\": \"...\"}]}\n",
        );
        prompt
    }

    fn parse_result(response: &str) -> ReflectResult {
        let json_str = match (response.find('{'), response.rfind('}')) {
            (Some(start), Some(end)) => &response[start..=end],
            _ => return ReflectResult::empty(),
        };

        let parsed: serde_json::Value = match serde_json::from_str(json_str) {
            Ok(v) => v,
            Err(_) => return ReflectResult::empty(),
        };

        let mutations: Vec<Mutation> = parsed["mutations"]
            .as_array()
            .unwrap_or(&vec![])
            .iter()
            .filter_map(|v| {
                let mutation_type = match v["type"].as_str()? {
                    "add" => MutationType::Add,
                    "modify" => MutationType::Modify,
                    "remove" => MutationType::Remove,
                    _ => return None,
                };
                let name = v["name"].as_str()?;
                let ft = v["field_type"].as_str().unwrap_or("string");
                let desc = v["description"].as_str().unwrap_or("");
                let reasoning = v["reasoning"].as_str().unwrap_or("").to_string();

                Some(Mutation {
                    mutation_type,
                    field: OntologyField::new(name, ft, desc),
                    reasoning,
                })
            })
            .collect();

        ReflectResult {
            mutations,
            forced: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::llm::MockLlmAdapter;
    use crate::seed::AcceptanceCriterion;

    fn test_seed() -> Seed {
        Seed::new(
            "Build a parser",
            vec![],
            vec![AcceptanceCriterion::new("AC-1", "Parse CSV", 1)],
            OntologySchema::new(vec![OntologyField::new("input", "string", "Input")]),
            vec![],
        )
    }

    #[tokio::test]
    async fn test_propose_mutations() {
        let mock = MockLlmAdapter::with_default(
            r#"{"mutations": [{"type": "add", "name": "output_format", "field_type": "string", "description": "Output format", "reasoning": "Need output spec"}]}"#,
        );

        let result = ReflectEngine::propose(&test_seed(), 0.6, &["Missing output spec".into()], None, &mock)
            .await
            .unwrap();

        assert_eq!(result.mutations.len(), 1);
        assert_eq!(result.mutations[0].mutation_type, MutationType::Add);
        assert!(!result.forced);
    }

    #[tokio::test]
    async fn test_propose_stagnation_forced() {
        let mock = MockLlmAdapter::with_default(r#"{"mutations": []}"#);

        let result = ReflectEngine::propose(&test_seed(), 0.7, &[], Some(0.99), &mock)
            .await
            .unwrap();

        assert!(result.forced);
        assert!(!result.mutations.is_empty()); // At least one forced mutation
    }

    #[tokio::test]
    async fn test_propose_llm_error() {
        let mock = MockLlmAdapter::new();
        mock.queue_error(ProviderError::Unavailable("down".into()));

        let result = ReflectEngine::propose(&test_seed(), 0.5, &[], None, &mock).await;
        assert!(result.is_err());
    }

    #[test]
    fn test_heuristic_mutations() {
        let seed = test_seed();
        let result = ReflectEngine::heuristic_mutations(&seed, &["AC-1".into()]);
        assert_eq!(result.mutations.len(), 1);
        assert_eq!(result.mutations[0].mutation_type, MutationType::Add);
    }

    #[test]
    fn test_apply_add_mutation() {
        let schema = OntologySchema::new(vec![OntologyField::new("a", "string", "A")]);
        let result = ReflectResult {
            mutations: vec![Mutation {
                mutation_type: MutationType::Add,
                field: OntologyField::new("b", "integer", "B"),
                reasoning: "needed".into(),
            }],
            forced: false,
        };
        let new_schema = result.apply(&schema);
        assert_eq!(new_schema.field_count(), 2);
        assert!(new_schema.has_field("b"));
    }

    #[test]
    fn test_apply_modify_mutation() {
        let schema = OntologySchema::new(vec![OntologyField::new("a", "string", "Old desc")]);
        let result = ReflectResult {
            mutations: vec![Mutation {
                mutation_type: MutationType::Modify,
                field: OntologyField::new("a", "integer", "New desc"),
                reasoning: "type change".into(),
            }],
            forced: false,
        };
        let new_schema = result.apply(&schema);
        assert_eq!(new_schema.field_count(), 1);
        assert_eq!(new_schema.get_field("a").unwrap().field_type, "integer");
    }

    #[test]
    fn test_apply_remove_mutation() {
        let schema = OntologySchema::new(vec![
            OntologyField::new("a", "string", "A"),
            OntologyField::new("b", "string", "B"),
        ]);
        let result = ReflectResult {
            mutations: vec![Mutation {
                mutation_type: MutationType::Remove,
                field: OntologyField::new("a", "", ""),
                reasoning: "not needed".into(),
            }],
            forced: false,
        };
        let new_schema = result.apply(&schema);
        assert_eq!(new_schema.field_count(), 1);
        assert!(!new_schema.has_field("a"));
    }

    #[test]
    fn test_apply_duplicate_add() {
        let schema = OntologySchema::new(vec![OntologyField::new("a", "string", "A")]);
        let result = ReflectResult {
            mutations: vec![Mutation {
                mutation_type: MutationType::Add,
                field: OntologyField::new("a", "integer", "Dup"),
                reasoning: "dup".into(),
            }],
            forced: false,
        };
        let new_schema = result.apply(&schema);
        assert_eq!(new_schema.field_count(), 1); // No duplicate added
    }

    #[test]
    fn test_count_by_type() {
        let result = ReflectResult {
            mutations: vec![
                Mutation { mutation_type: MutationType::Add, field: OntologyField::new("a", "s", "d"), reasoning: "r".into() },
                Mutation { mutation_type: MutationType::Add, field: OntologyField::new("b", "s", "d"), reasoning: "r".into() },
                Mutation { mutation_type: MutationType::Remove, field: OntologyField::new("c", "s", "d"), reasoning: "r".into() },
            ],
            forced: false,
        };
        assert_eq!(result.count_by_type(&MutationType::Add), 2);
        assert_eq!(result.count_by_type(&MutationType::Remove), 1);
        assert_eq!(result.count_by_type(&MutationType::Modify), 0);
    }

    #[test]
    fn test_mutation_serialization() {
        let mutation = Mutation {
            mutation_type: MutationType::Modify,
            field: OntologyField::new("test", "string", "desc"),
            reasoning: "because".into(),
        };
        let json = serde_json::to_string(&mutation).unwrap();
        let deserialized: Mutation = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.mutation_type, MutationType::Modify);
    }
}

//! Stage 3: Consensus evaluation — multi-model voting or deliberative consensus.

use crate::llm::{CompletionConfig, LlmAdapter, ProviderError};
use crate::seed::Seed;
use serde::{Deserialize, Serialize};

/// Consensus evaluation mode.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ConsensusMode {
    /// Simple majority voting among multiple models.
    Voting {
        /// Number of models to query.
        model_count: usize,
        /// Fraction of votes needed to approve (e.g., 0.67 = 2/3).
        threshold: f64,
    },
    /// Deliberative consensus: advocate + devil's advocate + judge.
    Deliberative,
}

/// A single vote from a model.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Vote {
    /// Identifier for the voting model.
    pub model_id: String,
    /// Whether this model approves.
    pub approved: bool,
    /// Reasoning for the vote.
    pub reasoning: String,
    /// Confidence in the vote (0.0 - 1.0).
    pub confidence: f64,
}

/// Result of consensus evaluation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConsensusResult {
    /// The mode used.
    pub mode: ConsensusMode,
    /// All votes cast.
    pub votes: Vec<Vote>,
    /// Overall approval decision.
    pub approved: bool,
    /// Summary reasoning.
    pub summary: String,
}

impl ConsensusResult {
    /// Count of approving votes.
    pub fn votes_for(&self) -> usize {
        self.votes.iter().filter(|v| v.approved).count()
    }

    /// Count of rejecting votes.
    pub fn votes_against(&self) -> usize {
        self.votes.iter().filter(|v| !v.approved).count()
    }

    /// Average confidence across all votes.
    pub fn average_confidence(&self) -> f64 {
        if self.votes.is_empty() {
            return 0.0;
        }
        self.votes.iter().map(|v| v.confidence).sum::<f64>() / self.votes.len() as f64
    }
}

/// Consensus evaluator.
pub struct ConsensusEvaluator;

impl ConsensusEvaluator {
    /// Run voting-based consensus.
    pub async fn vote(
        seed: &Seed,
        artifacts: &str,
        eval_score: f64,
        llm: &dyn LlmAdapter,
        model_count: usize,
        threshold: f64,
    ) -> Result<ConsensusResult, ProviderError> {
        let mut votes = Vec::new();

        for i in 0..model_count {
            let prompt = format!(
                "You are reviewer #{} of {}. Evaluate whether this implementation meets the spec.\n\n\
                 Goal: {}\nEval Score: {:.2}\nArtifacts:\n{}\n\n\
                 Respond with JSON: {{\"approved\": true/false, \"reasoning\": \"...\", \"confidence\": 0.X}}",
                i + 1,
                model_count,
                seed.goal,
                eval_score,
                artifacts
            );

            let response = llm
                .complete(CompletionConfig::with_system(
                    "You are a strict code reviewer. Be honest about quality.",
                    &prompt,
                ))
                .await?;

            let vote = Self::parse_vote(&response, &format!("model-{}", i + 1));
            votes.push(vote);
        }

        let approved_count = votes.iter().filter(|v| v.approved).count();
        let approved = approved_count as f64 / model_count as f64 >= threshold;

        let summary = format!(
            "{}/{} models approved (threshold: {:.0}%)",
            approved_count,
            model_count,
            threshold * 100.0
        );

        Ok(ConsensusResult {
            mode: ConsensusMode::Voting {
                model_count,
                threshold,
            },
            votes,
            approved,
            summary,
        })
    }

    /// Run deliberative consensus (advocate + devil's advocate + judge).
    pub async fn deliberate(
        seed: &Seed,
        artifacts: &str,
        eval_score: f64,
        llm: &dyn LlmAdapter,
    ) -> Result<ConsensusResult, ProviderError> {
        // Advocate
        let advocate_prompt = format!(
            "You are the ADVOCATE. Argue in FAVOR of this implementation.\n\n\
             Goal: {}\nScore: {:.2}\nArtifacts:\n{}\n\n\
             Make the strongest case for approval. Respond with JSON: {{\"approved\": true/false, \"reasoning\": \"...\", \"confidence\": 0.X}}",
            seed.goal, eval_score, artifacts
        );
        let advocate_response = llm
            .complete(CompletionConfig::with_system(
                "You are a supportive advocate. Find strengths and argue for approval.",
                &advocate_prompt,
            ))
            .await?;
        let advocate_vote = Self::parse_vote(&advocate_response, "advocate");

        // Devil's advocate
        let devils_prompt = format!(
            "You are the DEVIL'S ADVOCATE. Find every flaw and argue AGAINST approval.\n\n\
             Goal: {}\nScore: {:.2}\nArtifacts:\n{}\n\n\
             Make the strongest case for rejection. Respond with JSON: {{\"approved\": true/false, \"reasoning\": \"...\", \"confidence\": 0.X}}",
            seed.goal, eval_score, artifacts
        );
        let devils_response = llm
            .complete(CompletionConfig::with_system(
                "You are a critical devil's advocate. Find every weakness and flaw.",
                &devils_prompt,
            ))
            .await?;
        let devils_vote = Self::parse_vote(&devils_response, "devils-advocate");

        // Judge
        let judge_prompt = format!(
            "You are the JUDGE. Consider both the advocate and devil's advocate arguments.\n\n\
             Advocate says: {}\nDevil's Advocate says: {}\n\n\
             Goal: {}\nScore: {:.2}\n\n\
             Make the final decision. Respond with JSON: {{\"approved\": true/false, \"reasoning\": \"...\", \"confidence\": 0.X}}",
            advocate_vote.reasoning, devils_vote.reasoning, seed.goal, eval_score
        );
        let judge_response = llm
            .complete(CompletionConfig::with_system(
                "You are an impartial judge. Weigh both arguments and decide.",
                &judge_prompt,
            ))
            .await?;
        let judge_vote = Self::parse_vote(&judge_response, "judge");

        let approved = judge_vote.approved;
        let summary = format!(
            "Deliberative consensus: advocate={}, devil's advocate={}, judge={}",
            if advocate_vote.approved {
                "approve"
            } else {
                "reject"
            },
            if devils_vote.approved {
                "approve"
            } else {
                "reject"
            },
            if judge_vote.approved {
                "approve"
            } else {
                "reject"
            },
        );

        Ok(ConsensusResult {
            mode: ConsensusMode::Deliberative,
            votes: vec![advocate_vote, devils_vote, judge_vote],
            approved,
            summary,
        })
    }

    fn parse_vote(response: &str, model_id: &str) -> Vote {
        let default_vote = Vote {
            model_id: model_id.to_string(),
            approved: false,
            reasoning: "Could not parse response".into(),
            confidence: 0.0,
        };

        let json_str = match (response.find('{'), response.rfind('}')) {
            (Some(start), Some(end)) => &response[start..=end],
            _ => return default_vote,
        };

        let parsed: serde_json::Value = match serde_json::from_str(json_str) {
            Ok(v) => v,
            Err(_) => return default_vote,
        };

        Vote {
            model_id: model_id.to_string(),
            approved: parsed["approved"].as_bool().unwrap_or(false),
            reasoning: parsed["reasoning"]
                .as_str()
                .unwrap_or("No reasoning provided")
                .to_string(),
            confidence: parsed["confidence"]
                .as_f64()
                .unwrap_or(0.5)
                .clamp(0.0, 1.0),
        }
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
            vec![AcceptanceCriterion::new("AC-1", "Parse CSV", 1)],
            OntologySchema::empty(),
            vec![],
        )
    }

    #[tokio::test]
    async fn test_voting_approval() {
        let mock = MockLlmAdapter::with_default(
            r#"{"approved": true, "reasoning": "Looks good", "confidence": 0.9}"#,
        );
        let seed = test_seed();

        let result = ConsensusEvaluator::vote(&seed, "artifacts", 0.85, &mock, 3, 0.67)
            .await
            .unwrap();

        assert!(result.approved);
        assert_eq!(result.votes_for(), 3);
        assert_eq!(result.votes_against(), 0);
    }

    #[tokio::test]
    async fn test_voting_rejection() {
        let mock = MockLlmAdapter::with_default(
            r#"{"approved": false, "reasoning": "Not good enough", "confidence": 0.8}"#,
        );
        let seed = test_seed();

        let result = ConsensusEvaluator::vote(&seed, "artifacts", 0.5, &mock, 3, 0.67)
            .await
            .unwrap();

        assert!(!result.approved);
        assert_eq!(result.votes_against(), 3);
    }

    #[tokio::test]
    async fn test_voting_mixed() {
        let mock = MockLlmAdapter::new();
        mock.queue_response(
            r#"{"approved": true, "reasoning": "Good", "confidence": 0.8}"#,
        );
        mock.queue_response(
            r#"{"approved": false, "reasoning": "Bad", "confidence": 0.7}"#,
        );
        mock.queue_response(
            r#"{"approved": true, "reasoning": "Acceptable", "confidence": 0.6}"#,
        );

        let seed = test_seed();
        let result = ConsensusEvaluator::vote(&seed, "artifacts", 0.7, &mock, 3, 0.66)
            .await
            .unwrap();

        assert!(result.approved); // 2/3 = 0.667 >= 0.66
        assert_eq!(result.votes_for(), 2);
    }

    #[tokio::test]
    async fn test_deliberative() {
        let mock = MockLlmAdapter::new();
        // Advocate
        mock.queue_response(r#"{"approved": true, "reasoning": "Strong implementation", "confidence": 0.9}"#);
        // Devil's advocate
        mock.queue_response(r#"{"approved": false, "reasoning": "Missing edge cases", "confidence": 0.7}"#);
        // Judge
        mock.queue_response(r#"{"approved": true, "reasoning": "Despite flaws, meets spec", "confidence": 0.8}"#);

        let seed = test_seed();
        let result = ConsensusEvaluator::deliberate(&seed, "artifacts", 0.8, &mock)
            .await
            .unwrap();

        assert!(result.approved);
        assert_eq!(result.votes.len(), 3);
        assert_eq!(result.mode, ConsensusMode::Deliberative);
    }

    #[test]
    fn test_parse_vote_valid() {
        let response = r#"{"approved": true, "reasoning": "Good work", "confidence": 0.85}"#;
        let vote = ConsensusEvaluator::parse_vote(response, "test");
        assert!(vote.approved);
        assert!((vote.confidence - 0.85).abs() < f64::EPSILON);
    }

    #[test]
    fn test_parse_vote_invalid() {
        let vote = ConsensusEvaluator::parse_vote("not json", "test");
        assert!(!vote.approved);
        assert!((vote.confidence - 0.0).abs() < f64::EPSILON);
    }

    #[test]
    fn test_consensus_result_stats() {
        let result = ConsensusResult {
            mode: ConsensusMode::Voting {
                model_count: 3,
                threshold: 0.67,
            },
            votes: vec![
                Vote { model_id: "m1".into(), approved: true, reasoning: "ok".into(), confidence: 0.8 },
                Vote { model_id: "m2".into(), approved: false, reasoning: "no".into(), confidence: 0.6 },
                Vote { model_id: "m3".into(), approved: true, reasoning: "ok".into(), confidence: 0.9 },
            ],
            approved: true,
            summary: "test".into(),
        };
        assert_eq!(result.votes_for(), 2);
        assert_eq!(result.votes_against(), 1);
        assert!((result.average_confidence() - 0.7666666).abs() < 0.001);
    }

    #[test]
    fn test_consensus_result_serialization() {
        let result = ConsensusResult {
            mode: ConsensusMode::Deliberative,
            votes: vec![],
            approved: true,
            summary: "ok".into(),
        };
        let json = serde_json::to_string(&result).unwrap();
        let deserialized: ConsensusResult = serde_json::from_str(&json).unwrap();
        assert!(deserialized.approved);
    }
}

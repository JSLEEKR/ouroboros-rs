//! Socratic interview engine — manages the multi-round, multi-perspective interview.

use crate::interview::ambiguity::{AmbiguityScorer, ComponentScores};
use crate::interview::perspectives::{Perspective, PerspectiveSelector};
use crate::llm::{CompletionConfig, LlmAdapter, ProviderError};
use serde::{Deserialize, Serialize};

/// The state of the interview.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum InterviewState {
    /// Not yet started.
    NotStarted,
    /// Currently in a round (0-indexed round number).
    InProgress(usize),
    /// Ambiguity threshold met — ready for seed generation.
    ReadyForSeed,
    /// Manually stopped by user.
    Stopped,
}

/// The result of a completed interview.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InterviewResult {
    /// Questions asked during the interview.
    pub questions: Vec<String>,
    /// User answers to each question.
    pub answers: Vec<String>,
    /// Final ambiguity score.
    pub ambiguity_score: f64,
}

/// A single interview round record.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InterviewRound {
    /// The round number (0-indexed).
    pub round: usize,
    /// The perspective used.
    pub perspective: Perspective,
    /// The question generated.
    pub question: String,
    /// The user's answer.
    pub answer: String,
    /// Ambiguity score after this round.
    pub ambiguity_after: Option<f64>,
}

/// The Socratic interview engine.
pub struct InterviewEngine {
    state: InterviewState,
    rounds: Vec<InterviewRound>,
    scorer: AmbiguityScorer,
    ambiguity_threshold: f64,
    current_ambiguity: f64,
}

impl InterviewEngine {
    /// Create a new interview engine with default settings.
    pub fn new(ambiguity_threshold: f64) -> Self {
        Self {
            state: InterviewState::NotStarted,
            rounds: Vec::new(),
            scorer: AmbiguityScorer::greenfield(),
            ambiguity_threshold,
            current_ambiguity: 1.0,
        }
    }

    /// Create for brownfield (existing codebase) projects.
    pub fn brownfield(ambiguity_threshold: f64) -> Self {
        Self {
            state: InterviewState::NotStarted,
            rounds: Vec::new(),
            scorer: AmbiguityScorer::brownfield(),
            ambiguity_threshold,
            current_ambiguity: 1.0,
        }
    }

    /// Get current state.
    pub fn state(&self) -> &InterviewState {
        &self.state
    }

    /// Get current round number.
    pub fn current_round(&self) -> usize {
        match &self.state {
            InterviewState::InProgress(r) => *r,
            _ => self.rounds.len(),
        }
    }

    /// Get current ambiguity score.
    pub fn ambiguity(&self) -> f64 {
        self.current_ambiguity
    }

    /// Get all completed rounds.
    pub fn rounds(&self) -> &[InterviewRound] {
        &self.rounds
    }

    /// Generate the next question using LLM and the current perspective.
    pub async fn generate_question(
        &mut self,
        llm: &dyn LlmAdapter,
        initial_prompt: Option<&str>,
    ) -> Result<String, ProviderError> {
        let round = self.rounds.len();
        self.state = InterviewState::InProgress(round);

        let perspective = PerspectiveSelector::select(round);
        let context = self.build_context(initial_prompt);

        let prompt = format!(
            "Based on the interview so far, ask ONE focused question from the {} perspective.\n\n\
             Context:\n{}\n\n\
             Ask a single, clear question. Do not number it or add preamble.",
            perspective.label(),
            context
        );

        let question = llm
            .complete(CompletionConfig::with_system(
                perspective.system_prompt(),
                &prompt,
            ))
            .await?;

        Ok(question.trim().to_string())
    }

    /// Record an answer and update ambiguity score.
    pub async fn record_answer(
        &mut self,
        question: &str,
        answer: &str,
        llm: &dyn LlmAdapter,
    ) -> Result<f64, ProviderError> {
        let round = self.rounds.len();
        let perspective = PerspectiveSelector::select(round);

        // Score ambiguity with LLM
        let transcript = self.build_transcript_with(question, answer);
        let scores = self.scorer.score_with_llm(&transcript, llm).await?;
        let ambiguity = self.scorer.compute(&scores);
        self.current_ambiguity = ambiguity;

        self.rounds.push(InterviewRound {
            round,
            perspective,
            question: question.to_string(),
            answer: answer.to_string(),
            ambiguity_after: Some(ambiguity),
        });

        // Check if we've reached clarity
        if ambiguity <= self.ambiguity_threshold {
            self.state = InterviewState::ReadyForSeed;
        } else {
            self.state = InterviewState::InProgress(round + 1);
        }

        Ok(ambiguity)
    }

    /// Record an answer with pre-computed scores (for testing or offline mode).
    pub fn record_answer_with_scores(
        &mut self,
        question: &str,
        answer: &str,
        scores: &ComponentScores,
    ) -> f64 {
        let round = self.rounds.len();
        let perspective = PerspectiveSelector::select(round);
        let ambiguity = self.scorer.compute(scores);
        self.current_ambiguity = ambiguity;

        self.rounds.push(InterviewRound {
            round,
            perspective,
            question: question.to_string(),
            answer: answer.to_string(),
            ambiguity_after: Some(ambiguity),
        });

        if ambiguity <= self.ambiguity_threshold {
            self.state = InterviewState::ReadyForSeed;
        } else {
            self.state = InterviewState::InProgress(round + 1);
        }

        ambiguity
    }

    /// Stop the interview manually.
    pub fn stop(&mut self) {
        self.state = InterviewState::Stopped;
    }

    /// Check if the interview is ready for seed generation.
    pub fn is_ready(&self) -> bool {
        matches!(self.state, InterviewState::ReadyForSeed)
    }

    /// Extract the interview result for seed generation.
    pub fn result(&self) -> InterviewResult {
        InterviewResult {
            questions: self.rounds.iter().map(|r| r.question.clone()).collect(),
            answers: self.rounds.iter().map(|r| r.answer.clone()).collect(),
            ambiguity_score: self.current_ambiguity,
        }
    }

    fn build_context(&self, initial_prompt: Option<&str>) -> String {
        let mut ctx = String::new();
        if let Some(prompt) = initial_prompt {
            ctx.push_str(&format!("Initial request: {prompt}\n\n"));
        }
        for round in &self.rounds {
            ctx.push_str(&format!("Q: {}\nA: {}\n\n", round.question, round.answer));
        }
        if ctx.is_empty() {
            ctx.push_str("(No prior context — this is the first question)");
        }
        ctx
    }

    fn build_transcript_with(&self, question: &str, answer: &str) -> String {
        let mut transcript = String::new();
        for round in &self.rounds {
            transcript.push_str(&format!("Q: {}\nA: {}\n\n", round.question, round.answer));
        }
        transcript.push_str(&format!("Q: {question}\nA: {answer}\n"));
        transcript
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::interview::ambiguity::ComponentScores;

    #[test]
    fn test_engine_initial_state() {
        let engine = InterviewEngine::new(0.2);
        assert_eq!(*engine.state(), InterviewState::NotStarted);
        assert_eq!(engine.current_round(), 0);
        assert!((engine.ambiguity() - 1.0).abs() < f64::EPSILON);
        assert!(!engine.is_ready());
    }

    #[test]
    fn test_record_answer_with_scores() {
        let mut engine = InterviewEngine::new(0.2);
        let scores = ComponentScores::greenfield(0.5, 0.5, 0.5);
        let ambiguity = engine.record_answer_with_scores("What?", "A tool", &scores);
        assert!(ambiguity > 0.2);
        assert!(!engine.is_ready());
        assert_eq!(engine.rounds().len(), 1);
    }

    #[test]
    fn test_engine_reaches_ready_state() {
        let mut engine = InterviewEngine::new(0.2);
        let clear_scores = ComponentScores::greenfield(0.95, 0.90, 0.85);
        engine.record_answer_with_scores("Q1", "A1", &clear_scores);
        assert!(engine.is_ready());
        assert_eq!(*engine.state(), InterviewState::ReadyForSeed);
    }

    #[test]
    fn test_engine_multiple_rounds() {
        let mut engine = InterviewEngine::new(0.2);

        let vague = ComponentScores::greenfield(0.3, 0.2, 0.1);
        engine.record_answer_with_scores("Q1", "A1", &vague);
        assert!(!engine.is_ready());

        let better = ComponentScores::greenfield(0.6, 0.5, 0.5);
        engine.record_answer_with_scores("Q2", "A2", &better);
        assert!(!engine.is_ready());

        let clear = ComponentScores::greenfield(0.95, 0.90, 0.90);
        engine.record_answer_with_scores("Q3", "A3", &clear);
        assert!(engine.is_ready());

        assert_eq!(engine.rounds().len(), 3);
    }

    #[test]
    fn test_engine_stop() {
        let mut engine = InterviewEngine::new(0.2);
        engine.stop();
        assert_eq!(*engine.state(), InterviewState::Stopped);
    }

    #[test]
    fn test_engine_result() {
        let mut engine = InterviewEngine::new(0.2);
        let scores = ComponentScores::greenfield(0.9, 0.9, 0.9);
        engine.record_answer_with_scores("Q1", "A1", &scores);

        let result = engine.result();
        assert_eq!(result.questions, vec!["Q1"]);
        assert_eq!(result.answers, vec!["A1"]);
    }

    #[test]
    fn test_brownfield_engine() {
        let engine = InterviewEngine::brownfield(0.2);
        assert_eq!(*engine.state(), InterviewState::NotStarted);
    }

    #[tokio::test]
    async fn test_generate_question() {
        let mock = crate::llm::MockLlmAdapter::with_default("What problem are you solving?");
        let mut engine = InterviewEngine::new(0.2);
        let q = engine.generate_question(&mock, Some("Build a CLI")).await.unwrap();
        assert_eq!(q, "What problem are you solving?");
        assert!(matches!(engine.state(), InterviewState::InProgress(0)));
    }

    #[tokio::test]
    async fn test_record_answer_with_llm() {
        let mock = crate::llm::MockLlmAdapter::with_default(
            r#"{"goal": 0.95, "constraints": 0.9, "criteria": 0.9}"#,
        );
        let mut engine = InterviewEngine::new(0.2);
        let ambiguity = engine.record_answer(&"What?", "A log parser", &mock).await.unwrap();
        assert!(ambiguity <= 0.2);
        assert!(engine.is_ready());
    }

    #[test]
    fn test_perspective_changes_per_round() {
        let mut engine = InterviewEngine::new(0.5);
        let high_ambiguity = ComponentScores::greenfield(0.3, 0.3, 0.3);

        // Record multiple rounds and check perspectives change
        for i in 0..6 {
            engine.record_answer_with_scores(&format!("Q{i}"), &format!("A{i}"), &high_ambiguity);
        }
        let perspectives: Vec<_> = engine.rounds().iter().map(|r| r.perspective.clone()).collect();
        // Should have variety — not all the same
        assert!(perspectives.windows(2).any(|w| w[0] != w[1]));
    }

    #[test]
    fn test_interview_state_serialization() {
        let state = InterviewState::InProgress(3);
        let json = serde_json::to_string(&state).unwrap();
        let deserialized: InterviewState = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized, InterviewState::InProgress(3));
    }
}

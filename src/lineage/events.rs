//! Typed event definitions — no dict[str, Any], every event has a typed payload.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Typed event payloads — each variant carries its specific data.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum EventPayload {
    /// Interview started.
    InterviewStarted {
        is_brownfield: bool,
    },
    /// A question was asked during interview.
    QuestionAsked {
        round: usize,
        perspective: String,
        question: String,
    },
    /// An answer was recorded.
    AnswerRecorded {
        round: usize,
        answer: String,
        ambiguity_score: f64,
    },
    /// Interview completed.
    InterviewCompleted {
        total_rounds: usize,
        final_ambiguity: f64,
    },
    /// Seed was generated/crystallized.
    SeedGenerated {
        seed_id: String,
        generation: u32,
        goal: String,
        ac_count: usize,
        ontology_field_count: usize,
    },
    /// Seed evolved from previous generation.
    SeedEvolved {
        seed_id: String,
        parent_id: String,
        generation: u32,
        fields_added: usize,
        fields_removed: usize,
        fields_modified: usize,
    },
    /// Generation started.
    GenerationStarted {
        generation: u32,
        seed_id: String,
    },
    /// Wonder analysis completed.
    WonderCompleted {
        generation: u32,
        gaps_found: usize,
        questions: Vec<String>,
    },
    /// Reflect mutations proposed.
    ReflectCompleted {
        generation: u32,
        mutations_proposed: usize,
        mutation_types: Vec<String>,
    },
    /// Double Diamond phase transition.
    DiamondPhaseChanged {
        generation: u32,
        phase: String,
    },
    /// AC decomposed into children.
    AcDecomposed {
        ac_id: String,
        children_count: usize,
        depth: u32,
    },
    /// Mechanical evaluation completed.
    MechanicalEvalCompleted {
        generation: u32,
        passed: bool,
        checks_passed: usize,
        checks_total: usize,
    },
    /// Semantic evaluation completed.
    SemanticEvalCompleted {
        generation: u32,
        score: f64,
        compliance_issues: Vec<String>,
    },
    /// Consensus evaluation completed.
    ConsensusEvalCompleted {
        generation: u32,
        approved: bool,
        votes_for: usize,
        votes_against: usize,
    },
    /// Generation completed.
    GenerationCompleted {
        generation: u32,
        eval_score: f64,
        ac_passing: usize,
        ac_total: usize,
    },
    /// Convergence detected — loop should stop.
    ConvergenceDetected {
        generation: u32,
        reason: String,
        similarity: f64,
    },
    /// Stagnation detected.
    StagnationDetected {
        generation: u32,
        window_size: usize,
    },
    /// Oscillation detected.
    OscillationDetected {
        generation: u32,
        period: usize,
    },
}

/// A single event in the event stream.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OuroborosEvent {
    /// Unique event identifier.
    pub id: String,
    /// When the event occurred.
    pub timestamp: DateTime<Utc>,
    /// Session identifier.
    pub session_id: String,
    /// The typed payload.
    pub payload: EventPayload,
}

impl OuroborosEvent {
    /// Create a new event with the given payload.
    pub fn new(session_id: &str, payload: EventPayload) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            timestamp: Utc::now(),
            session_id: session_id.to_string(),
            payload,
        }
    }

    /// Get a human-readable event type name.
    pub fn event_type(&self) -> &'static str {
        match &self.payload {
            EventPayload::InterviewStarted { .. } => "interview.started",
            EventPayload::QuestionAsked { .. } => "interview.question",
            EventPayload::AnswerRecorded { .. } => "interview.answer",
            EventPayload::InterviewCompleted { .. } => "interview.completed",
            EventPayload::SeedGenerated { .. } => "seed.generated",
            EventPayload::SeedEvolved { .. } => "seed.evolved",
            EventPayload::GenerationStarted { .. } => "generation.started",
            EventPayload::WonderCompleted { .. } => "evolution.wonder",
            EventPayload::ReflectCompleted { .. } => "evolution.reflect",
            EventPayload::DiamondPhaseChanged { .. } => "execution.phase",
            EventPayload::AcDecomposed { .. } => "execution.decomposed",
            EventPayload::MechanicalEvalCompleted { .. } => "eval.mechanical",
            EventPayload::SemanticEvalCompleted { .. } => "eval.semantic",
            EventPayload::ConsensusEvalCompleted { .. } => "eval.consensus",
            EventPayload::GenerationCompleted { .. } => "generation.completed",
            EventPayload::ConvergenceDetected { .. } => "convergence.detected",
            EventPayload::StagnationDetected { .. } => "convergence.stagnation",
            EventPayload::OscillationDetected { .. } => "convergence.oscillation",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_event_creation() {
        let event = OuroborosEvent::new(
            "session-1",
            EventPayload::InterviewStarted {
                is_brownfield: false,
            },
        );
        assert_eq!(event.session_id, "session-1");
        assert_eq!(event.event_type(), "interview.started");
        assert!(!event.id.is_empty());
    }

    #[test]
    fn test_event_types() {
        let events = vec![
            EventPayload::InterviewStarted { is_brownfield: false },
            EventPayload::QuestionAsked { round: 0, perspective: "Researcher".into(), question: "Q".into() },
            EventPayload::AnswerRecorded { round: 0, answer: "A".into(), ambiguity_score: 0.5 },
            EventPayload::InterviewCompleted { total_rounds: 3, final_ambiguity: 0.15 },
            EventPayload::SeedGenerated { seed_id: "s1".into(), generation: 1, goal: "g".into(), ac_count: 2, ontology_field_count: 3 },
            EventPayload::SeedEvolved { seed_id: "s2".into(), parent_id: "s1".into(), generation: 2, fields_added: 1, fields_removed: 0, fields_modified: 1 },
            EventPayload::GenerationStarted { generation: 1, seed_id: "s1".into() },
            EventPayload::WonderCompleted { generation: 2, gaps_found: 3, questions: vec!["q".into()] },
            EventPayload::ReflectCompleted { generation: 2, mutations_proposed: 2, mutation_types: vec!["add".into()] },
            EventPayload::DiamondPhaseChanged { generation: 1, phase: "Discover".into() },
            EventPayload::AcDecomposed { ac_id: "AC-1".into(), children_count: 3, depth: 1 },
            EventPayload::MechanicalEvalCompleted { generation: 1, passed: true, checks_passed: 4, checks_total: 4 },
            EventPayload::SemanticEvalCompleted { generation: 1, score: 0.85, compliance_issues: vec![] },
            EventPayload::ConsensusEvalCompleted { generation: 1, approved: true, votes_for: 2, votes_against: 1 },
            EventPayload::GenerationCompleted { generation: 1, eval_score: 0.85, ac_passing: 3, ac_total: 3 },
            EventPayload::ConvergenceDetected { generation: 5, reason: "similarity".into(), similarity: 0.96 },
            EventPayload::StagnationDetected { generation: 5, window_size: 3 },
            EventPayload::OscillationDetected { generation: 6, period: 2 },
        ];

        for payload in events {
            let event = OuroborosEvent::new("session", payload);
            assert!(!event.event_type().is_empty());
        }
    }

    #[test]
    fn test_event_serialization() {
        let event = OuroborosEvent::new(
            "s1",
            EventPayload::GenerationCompleted {
                generation: 3,
                eval_score: 0.85,
                ac_passing: 4,
                ac_total: 5,
            },
        );
        let json = serde_json::to_string(&event).unwrap();
        let deserialized: OuroborosEvent = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.session_id, "s1");
        assert_eq!(deserialized.event_type(), "generation.completed");
    }

    #[test]
    fn test_event_unique_ids() {
        let e1 = OuroborosEvent::new("s", EventPayload::InterviewStarted { is_brownfield: false });
        let e2 = OuroborosEvent::new("s", EventPayload::InterviewStarted { is_brownfield: false });
        assert_ne!(e1.id, e2.id);
    }
}

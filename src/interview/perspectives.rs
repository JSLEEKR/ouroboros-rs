//! Interview perspectives — 5 internal perspectives that rotate based on round.

use serde::{Deserialize, Serialize};

/// The five interview perspectives, each focusing on a different aspect.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Perspective {
    /// Explores the problem space broadly, asking "what if" questions.
    Researcher,
    /// Cuts complexity, asks "do we really need this?"
    Simplifier,
    /// Focuses on technical architecture and system design.
    Architect,
    /// Ensures all stakeholders and edge cases are considered.
    BreadthKeeper,
    /// Drives toward closure and actionable specification.
    SeedCloser,
}

impl Perspective {
    /// Get the system prompt for this perspective.
    pub fn system_prompt(&self) -> &'static str {
        match self {
            Self::Researcher => {
                "You are a curious researcher. Ask probing questions to explore \
                 the problem space. Challenge assumptions. Ask 'what if' and 'why' \
                 questions. Look for hidden requirements and unstated assumptions."
            }
            Self::Simplifier => {
                "You are a simplifier. Your job is to cut unnecessary complexity. \
                 Ask 'do we really need this?' and 'what's the simplest version?' \
                 Challenge feature creep and over-engineering."
            }
            Self::Architect => {
                "You are a systems architect. Focus on technical feasibility, \
                 system boundaries, data flow, and integration points. Ask about \
                 scalability, reliability, and performance constraints."
            }
            Self::BreadthKeeper => {
                "You are a breadth keeper. Ensure all stakeholders are considered. \
                 Ask about edge cases, error scenarios, accessibility, and \
                 internationalization. Look for blind spots."
            }
            Self::SeedCloser => {
                "You are a seed closer. Drive toward a concrete, actionable \
                 specification. Ask for specific acceptance criteria, measurable \
                 goals, and clear constraints. Summarize what's been decided."
            }
        }
    }

    /// Get a brief label for display.
    pub fn label(&self) -> &'static str {
        match self {
            Self::Researcher => "Researcher",
            Self::Simplifier => "Simplifier",
            Self::Architect => "Architect",
            Self::BreadthKeeper => "Breadth Keeper",
            Self::SeedCloser => "Seed Closer",
        }
    }
}

/// Selects the appropriate perspective based on interview round.
pub struct PerspectiveSelector;

impl PerspectiveSelector {
    /// Select the perspective for a given round (0-indexed).
    ///
    /// - Rounds 0-1: Researcher (exploration)
    /// - Rounds 2-3: Architect (architecture)
    /// - Rounds 4: BreadthKeeper (coverage)
    /// - Rounds 5+: SeedCloser (closure)
    ///
    /// Simplifier is injected every 3rd round starting from round 2.
    pub fn select(round: usize) -> Perspective {
        // Simplifier injection every 3 rounds
        if round >= 2 && round % 3 == 2 {
            return Perspective::Simplifier;
        }

        match round {
            0..=1 => Perspective::Researcher,
            2..=3 => Perspective::Architect,
            4 => Perspective::BreadthKeeper,
            _ => Perspective::SeedCloser,
        }
    }

    /// Get all perspectives in their natural order.
    pub fn all() -> Vec<Perspective> {
        vec![
            Perspective::Researcher,
            Perspective::Simplifier,
            Perspective::Architect,
            Perspective::BreadthKeeper,
            Perspective::SeedCloser,
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_perspective_labels() {
        assert_eq!(Perspective::Researcher.label(), "Researcher");
        assert_eq!(Perspective::Simplifier.label(), "Simplifier");
        assert_eq!(Perspective::Architect.label(), "Architect");
        assert_eq!(Perspective::BreadthKeeper.label(), "Breadth Keeper");
        assert_eq!(Perspective::SeedCloser.label(), "Seed Closer");
    }

    #[test]
    fn test_perspective_system_prompts_not_empty() {
        for p in PerspectiveSelector::all() {
            assert!(!p.system_prompt().is_empty());
        }
    }

    #[test]
    fn test_selector_early_rounds_researcher() {
        assert_eq!(PerspectiveSelector::select(0), Perspective::Researcher);
        assert_eq!(PerspectiveSelector::select(1), Perspective::Researcher);
    }

    #[test]
    fn test_selector_mid_rounds_architect() {
        // Round 2 is divisible by 3 remainder 2, so Simplifier injected
        assert_eq!(PerspectiveSelector::select(2), Perspective::Simplifier);
        assert_eq!(PerspectiveSelector::select(3), Perspective::Architect);
    }

    #[test]
    fn test_selector_breadth_keeper() {
        assert_eq!(PerspectiveSelector::select(4), Perspective::BreadthKeeper);
    }

    #[test]
    fn test_selector_late_rounds_closer() {
        assert_eq!(PerspectiveSelector::select(6), Perspective::SeedCloser);
        assert_eq!(PerspectiveSelector::select(7), Perspective::SeedCloser);
    }

    #[test]
    fn test_simplifier_injection() {
        // Round 5 = 5 % 3 == 2 → Simplifier
        assert_eq!(PerspectiveSelector::select(5), Perspective::Simplifier);
        // Round 8 = 8 % 3 == 2 → Simplifier
        assert_eq!(PerspectiveSelector::select(8), Perspective::Simplifier);
    }

    #[test]
    fn test_all_perspectives() {
        let all = PerspectiveSelector::all();
        assert_eq!(all.len(), 5);
    }

    #[test]
    fn test_perspective_serialization() {
        let p = Perspective::Architect;
        let json = serde_json::to_string(&p).unwrap();
        let deserialized: Perspective = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized, Perspective::Architect);
    }
}

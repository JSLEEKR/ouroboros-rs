//! Double Diamond execution — 4-phase Discover→Define→Design→Deliver cycle.

use crate::execution::ac_tree::{AcStatus, AcTree};
use crate::execution::topo_sort::{ExecutionLevel, TopoSort};
use crate::llm::{CompletionConfig, LlmAdapter, ProviderError};
use crate::seed::Seed;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// The four phases of the Double Diamond process.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum DiamondPhase {
    /// Diverge: explore the problem space broadly.
    Discover,
    /// Converge: define the specific problem to solve.
    Define,
    /// Diverge: explore solution approaches.
    Design,
    /// Converge: deliver the implementation.
    Deliver,
}

impl DiamondPhase {
    /// Get the next phase, or None if at Deliver.
    pub fn next(&self) -> Option<DiamondPhase> {
        match self {
            Self::Discover => Some(Self::Define),
            Self::Define => Some(Self::Design),
            Self::Design => Some(Self::Deliver),
            Self::Deliver => None,
        }
    }

    /// Get the system prompt for this phase.
    pub fn system_prompt(&self) -> &'static str {
        match self {
            Self::Discover => {
                "DISCOVER phase: Explore the problem space broadly. Identify all \
                 relevant requirements, constraints, and stakeholders. Cast a wide net."
            }
            Self::Define => {
                "DEFINE phase: Converge on the specific problem definition. Prioritize \
                 requirements, define acceptance criteria, and establish clear boundaries."
            }
            Self::Design => {
                "DESIGN phase: Explore solution approaches broadly. Consider multiple \
                 architectures, patterns, and trade-offs. Generate alternatives."
            }
            Self::Deliver => {
                "DELIVER phase: Converge on the final implementation. Execute the chosen \
                 design, verify against acceptance criteria, and produce artifacts."
            }
        }
    }

    /// Whether this is a divergent (exploring) or convergent (focusing) phase.
    pub fn is_divergent(&self) -> bool {
        matches!(self, Self::Discover | Self::Design)
    }

    /// All phases in order.
    pub fn all() -> Vec<DiamondPhase> {
        vec![Self::Discover, Self::Define, Self::Design, Self::Deliver]
    }
}

/// Result of executing a single phase.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PhaseResult {
    pub phase: DiamondPhase,
    pub output: String,
    pub artifacts: Vec<String>,
    pub ac_statuses: HashMap<String, bool>,
}

/// The Double Diamond execution engine.
pub struct DoubleDiamond {
    current_phase: DiamondPhase,
    results: Vec<PhaseResult>,
    stagnation_window: Vec<f64>,
    max_stagnation_window: usize,
}

impl DoubleDiamond {
    pub fn new() -> Self {
        Self {
            current_phase: DiamondPhase::Discover,
            results: Vec::new(),
            stagnation_window: Vec::new(),
            max_stagnation_window: 10,
        }
    }

    /// Get current phase.
    pub fn current_phase(&self) -> &DiamondPhase {
        &self.current_phase
    }

    /// Get all results so far.
    pub fn results(&self) -> &[PhaseResult] {
        &self.results
    }

    /// Execute a single phase using LLM.
    pub async fn execute_phase(
        &mut self,
        seed: &Seed,
        ac_tree: &AcTree,
        llm: &dyn LlmAdapter,
    ) -> Result<PhaseResult, ProviderError> {
        let phase = self.current_phase.clone();
        let prompt = self.build_phase_prompt(seed, ac_tree);

        let output = llm
            .complete(CompletionConfig::with_system(phase.system_prompt(), &prompt))
            .await?;

        let result = PhaseResult {
            phase: phase.clone(),
            output,
            artifacts: Vec::new(),
            ac_statuses: HashMap::new(),
        };

        self.results.push(result.clone());

        // Advance to next phase
        if let Some(next) = phase.next() {
            self.current_phase = next;
        }

        Ok(result)
    }

    /// Execute all four phases sequentially.
    pub async fn execute_all(
        &mut self,
        seed: &Seed,
        ac_tree: &AcTree,
        llm: &dyn LlmAdapter,
    ) -> Result<Vec<PhaseResult>, ProviderError> {
        let mut all_results = Vec::new();
        for _ in 0..4 {
            let result = self.execute_phase(seed, ac_tree, llm).await?;
            all_results.push(result);
        }
        Ok(all_results)
    }

    /// Compute execution levels from an AC tree for parallel execution.
    pub fn compute_execution_levels(ac_tree: &AcTree) -> Result<Vec<ExecutionLevel>, String> {
        let leaves = ac_tree.leaves();
        let node_ids: Vec<String> = leaves.iter().map(|n| n.id.clone()).collect();
        let mut deps: HashMap<String, Vec<String>> = HashMap::new();

        for leaf in &leaves {
            if !leaf.dependencies.is_empty() {
                deps.insert(leaf.id.clone(), leaf.dependencies.clone());
            }
        }

        TopoSort::compute_levels(&node_ids, &deps)
    }

    /// Track a progress score for stagnation detection.
    pub fn record_progress(&mut self, score: f64) {
        self.stagnation_window.push(score);
        if self.stagnation_window.len() > self.max_stagnation_window {
            self.stagnation_window.remove(0);
        }
    }

    /// Detect stagnation (no improvement over recent window).
    pub fn is_stagnating(&self, window: usize) -> bool {
        if self.stagnation_window.len() < window {
            return false;
        }
        let recent: &[f64] =
            &self.stagnation_window[self.stagnation_window.len() - window..];
        if recent.is_empty() {
            return false;
        }
        let first = recent[0];
        recent.iter().all(|&s| (s - first).abs() < 0.01)
    }

    /// Check if all phases are complete.
    pub fn is_complete(&self) -> bool {
        self.results.len() >= 4
    }

    fn build_phase_prompt(&self, seed: &Seed, ac_tree: &AcTree) -> String {
        let mut prompt = format!("Goal: {}\n\n", seed.goal);

        if !seed.constraints.is_empty() {
            prompt.push_str("Constraints:\n");
            for c in &seed.constraints {
                prompt.push_str(&format!("- {c}\n"));
            }
            prompt.push('\n');
        }

        prompt.push_str("Acceptance Criteria:\n");
        for ac in ac_tree.leaves() {
            let status = match ac.status {
                AcStatus::Passed => "[PASS]",
                AcStatus::Failed => "[FAIL]",
                AcStatus::InProgress => "[WIP]",
                _ => "[TODO]",
            };
            prompt.push_str(&format!("- {} {} {}\n", status, ac.id, ac.description));
        }

        if !self.results.is_empty() {
            prompt.push_str("\nPrevious phase outputs:\n");
            for r in &self.results {
                prompt.push_str(&format!("[{:?}]: {}\n", r.phase, &r.output[..r.output.len().min(200)]));
            }
        }

        prompt
    }
}

impl Default for DoubleDiamond {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::execution::ac_tree::AcNode;
    use crate::llm::MockLlmAdapter;
    use crate::seed::{AcceptanceCriterion, OntologySchema, Seed};

    fn test_seed() -> Seed {
        Seed::new(
            "Build a parser",
            vec!["Must be fast".into()],
            vec![AcceptanceCriterion::new("AC-1", "Parse input", 1)],
            OntologySchema::empty(),
            vec![],
        )
    }

    fn test_tree() -> AcTree {
        let mut tree = AcTree::new();
        tree.add_root(AcNode::root("AC-1", "Parse input", 1));
        tree
    }

    #[test]
    fn test_phase_order() {
        assert_eq!(DiamondPhase::Discover.next(), Some(DiamondPhase::Define));
        assert_eq!(DiamondPhase::Define.next(), Some(DiamondPhase::Design));
        assert_eq!(DiamondPhase::Design.next(), Some(DiamondPhase::Deliver));
        assert_eq!(DiamondPhase::Deliver.next(), None);
    }

    #[test]
    fn test_phase_divergence() {
        assert!(DiamondPhase::Discover.is_divergent());
        assert!(!DiamondPhase::Define.is_divergent());
        assert!(DiamondPhase::Design.is_divergent());
        assert!(!DiamondPhase::Deliver.is_divergent());
    }

    #[test]
    fn test_all_phases() {
        let phases = DiamondPhase::all();
        assert_eq!(phases.len(), 4);
    }

    #[test]
    fn test_diamond_initial_state() {
        let dd = DoubleDiamond::new();
        assert_eq!(*dd.current_phase(), DiamondPhase::Discover);
        assert!(!dd.is_complete());
    }

    #[tokio::test]
    async fn test_execute_phase() {
        let mock = MockLlmAdapter::with_default("Phase output");
        let mut dd = DoubleDiamond::new();
        let seed = test_seed();
        let tree = test_tree();

        let result = dd.execute_phase(&seed, &tree, &mock).await.unwrap();
        assert_eq!(result.phase, DiamondPhase::Discover);
        assert_eq!(*dd.current_phase(), DiamondPhase::Define);
    }

    #[tokio::test]
    async fn test_execute_all_phases() {
        let mock = MockLlmAdapter::with_default("Phase output");
        let mut dd = DoubleDiamond::new();
        let seed = test_seed();
        let tree = test_tree();

        let results = dd.execute_all(&seed, &tree, &mock).await.unwrap();
        assert_eq!(results.len(), 4);
        assert!(dd.is_complete());
    }

    #[test]
    fn test_stagnation_detection() {
        let mut dd = DoubleDiamond::new();
        dd.record_progress(0.5);
        dd.record_progress(0.5);
        dd.record_progress(0.5);
        assert!(dd.is_stagnating(3));
    }

    #[test]
    fn test_no_stagnation() {
        let mut dd = DoubleDiamond::new();
        dd.record_progress(0.5);
        dd.record_progress(0.6);
        dd.record_progress(0.7);
        assert!(!dd.is_stagnating(3));
    }

    #[test]
    fn test_stagnation_not_enough_data() {
        let mut dd = DoubleDiamond::new();
        dd.record_progress(0.5);
        assert!(!dd.is_stagnating(3));
    }

    #[test]
    fn test_execution_levels_no_deps() {
        let mut tree = AcTree::new();
        tree.add_root(AcNode::root("A", "Task A", 1));
        tree.add_root(AcNode::root("B", "Task B", 2));

        let levels = DoubleDiamond::compute_execution_levels(&tree).unwrap();
        assert_eq!(levels.len(), 1);
        assert_eq!(levels[0].node_ids.len(), 2);
    }

    #[test]
    fn test_execution_levels_with_deps() {
        let mut tree = AcTree::new();
        let mut node_b = AcNode::root("B", "Task B", 2);
        node_b.add_dependency("A");
        tree.add_root(AcNode::root("A", "Task A", 1));
        tree.add_root(node_b);

        let levels = DoubleDiamond::compute_execution_levels(&tree).unwrap();
        assert_eq!(levels.len(), 2);
    }

    #[test]
    fn test_phase_serialization() {
        let phase = DiamondPhase::Design;
        let json = serde_json::to_string(&phase).unwrap();
        let deserialized: DiamondPhase = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized, DiamondPhase::Design);
    }
}

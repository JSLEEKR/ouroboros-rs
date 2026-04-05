//! Stage 1: Mechanical evaluation — lint, build, test, coverage checks.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// A single mechanical check.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MechanicalCheck {
    /// Name of the check (e.g., "lint", "build", "test", "coverage").
    pub name: String,
    /// The command to run.
    pub command: String,
    /// Whether this check passed.
    pub passed: bool,
    /// Output from the check.
    pub output: String,
    /// Duration in milliseconds.
    pub duration_ms: u64,
}

impl MechanicalCheck {
    pub fn new(name: impl Into<String>, command: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            command: command.into(),
            passed: false,
            output: String::new(),
            duration_ms: 0,
        }
    }

    /// Mark as passed.
    pub fn pass(mut self, output: impl Into<String>, duration_ms: u64) -> Self {
        self.passed = true;
        self.output = output.into();
        self.duration_ms = duration_ms;
        self
    }

    /// Mark as failed.
    pub fn fail(mut self, output: impl Into<String>, duration_ms: u64) -> Self {
        self.passed = false;
        self.output = output.into();
        self.duration_ms = duration_ms;
        self
    }
}

/// Result of the mechanical evaluation stage.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MechanicalResult {
    /// All checks that were run.
    pub checks: Vec<MechanicalCheck>,
    /// Overall pass/fail.
    pub passed: bool,
    /// Coverage percentage (if measured).
    pub coverage: Option<f64>,
    /// Total duration in milliseconds.
    pub total_duration_ms: u64,
}

impl MechanicalResult {
    pub fn from_checks(checks: Vec<MechanicalCheck>, min_coverage: f64) -> Self {
        let all_passed = checks.iter().all(|c| c.passed);
        let total_duration = checks.iter().map(|c| c.duration_ms).sum();

        // Extract coverage from checks
        let coverage = checks
            .iter()
            .find(|c| c.name == "coverage")
            .and_then(|c| {
                c.output
                    .lines()
                    .find_map(|line| {
                        // Try to parse a percentage from the output
                        line.trim()
                            .trim_end_matches('%')
                            .parse::<f64>()
                            .ok()
                            .map(|v| v / 100.0)
                    })
            });

        let coverage_ok = coverage.map(|c| c >= min_coverage).unwrap_or(true);

        Self {
            checks,
            passed: all_passed && coverage_ok,
            coverage,
            total_duration_ms: total_duration,
        }
    }

    /// Get checks that failed.
    pub fn failures(&self) -> Vec<&MechanicalCheck> {
        self.checks.iter().filter(|c| !c.passed).collect()
    }

    /// Count of passed checks.
    pub fn passed_count(&self) -> usize {
        self.checks.iter().filter(|c| c.passed).count()
    }
}

/// Mechanical evaluator — runs lint, build, test, and coverage checks.
pub struct MechanicalEvaluator {
    min_coverage: f64,
    checks_config: HashMap<String, String>,
}

impl MechanicalEvaluator {
    pub fn new(min_coverage: f64) -> Self {
        Self {
            min_coverage,
            checks_config: HashMap::new(),
        }
    }

    /// Configure a check to run.
    pub fn add_check(&mut self, name: impl Into<String>, command: impl Into<String>) {
        self.checks_config.insert(name.into(), command.into());
    }

    /// Default configuration for Rust projects.
    pub fn rust_defaults(min_coverage: f64) -> Self {
        let mut evaluator = Self::new(min_coverage);
        evaluator.add_check("lint", "cargo clippy -- -D warnings");
        evaluator.add_check("build", "cargo build");
        evaluator.add_check("test", "cargo test");
        evaluator.add_check("format", "cargo fmt --check");
        evaluator
    }

    /// Evaluate with pre-built check results (for testing without shell execution).
    pub fn evaluate_with_results(&self, checks: Vec<MechanicalCheck>) -> MechanicalResult {
        MechanicalResult::from_checks(checks, self.min_coverage)
    }

    /// Get configured check names.
    pub fn check_names(&self) -> Vec<String> {
        self.checks_config.keys().cloned().collect()
    }

    /// Get minimum coverage threshold.
    pub fn min_coverage(&self) -> f64 {
        self.min_coverage
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_check_pass() {
        let check = MechanicalCheck::new("lint", "cargo clippy").pass("All good", 100);
        assert!(check.passed);
        assert_eq!(check.duration_ms, 100);
    }

    #[test]
    fn test_check_fail() {
        let check = MechanicalCheck::new("test", "cargo test").fail("3 tests failed", 500);
        assert!(!check.passed);
        assert_eq!(check.output, "3 tests failed");
    }

    #[test]
    fn test_result_all_pass() {
        let checks = vec![
            MechanicalCheck::new("lint", "lint").pass("ok", 10),
            MechanicalCheck::new("build", "build").pass("ok", 20),
            MechanicalCheck::new("test", "test").pass("ok", 30),
        ];
        let result = MechanicalResult::from_checks(checks, 0.7);
        assert!(result.passed);
        assert_eq!(result.passed_count(), 3);
        assert_eq!(result.total_duration_ms, 60);
    }

    #[test]
    fn test_result_one_failure() {
        let checks = vec![
            MechanicalCheck::new("lint", "lint").pass("ok", 10),
            MechanicalCheck::new("test", "test").fail("error", 20),
        ];
        let result = MechanicalResult::from_checks(checks, 0.7);
        assert!(!result.passed);
        assert_eq!(result.failures().len(), 1);
    }

    #[test]
    fn test_result_coverage_pass() {
        let checks = vec![
            MechanicalCheck::new("test", "test").pass("ok", 10),
            MechanicalCheck::new("coverage", "coverage").pass("85%", 10),
        ];
        let result = MechanicalResult::from_checks(checks, 0.7);
        assert!(result.passed);
        assert!((result.coverage.unwrap() - 0.85).abs() < f64::EPSILON);
    }

    #[test]
    fn test_result_coverage_fail() {
        let checks = vec![
            MechanicalCheck::new("test", "test").pass("ok", 10),
            MechanicalCheck::new("coverage", "coverage").pass("50%", 10),
        ];
        let result = MechanicalResult::from_checks(checks, 0.7);
        assert!(!result.passed); // Coverage below threshold
    }

    #[test]
    fn test_evaluator_rust_defaults() {
        let evaluator = MechanicalEvaluator::rust_defaults(0.7);
        let names = evaluator.check_names();
        assert!(names.contains(&"lint".to_string()));
        assert!(names.contains(&"build".to_string()));
        assert!(names.contains(&"test".to_string()));
    }

    #[test]
    fn test_evaluator_custom_check() {
        let mut evaluator = MechanicalEvaluator::new(0.8);
        evaluator.add_check("mycheck", "run mycheck");
        assert!(evaluator.check_names().contains(&"mycheck".to_string()));
    }

    #[test]
    fn test_evaluator_evaluate_with_results() {
        let evaluator = MechanicalEvaluator::new(0.7);
        let checks = vec![MechanicalCheck::new("test", "test").pass("ok", 10)];
        let result = evaluator.evaluate_with_results(checks);
        assert!(result.passed);
    }

    #[test]
    fn test_check_serialization() {
        let check = MechanicalCheck::new("lint", "cmd").pass("ok", 42);
        let json = serde_json::to_string(&check).unwrap();
        let deserialized: MechanicalCheck = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.name, "lint");
        assert!(deserialized.passed);
    }
}

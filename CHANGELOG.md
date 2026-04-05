# Changelog

All notable changes to this project will be documented in this file.

## [1.0.0] - 2026-04-04

### Added
- Socratic interview engine with multi-perspective panel (Researcher, Simplifier, Architect, BreadthKeeper, SeedCloser)
- Weighted ambiguity scoring with configurable thresholds (greenfield/brownfield modes)
- Immutable Seed specification with ontology schema, acceptance criteria, and exit conditions
- Seed generation from interview transcripts via LLM extraction
- Seed evolution with generation tracking and parent references
- OntologyDelta computation with weighted similarity (name 0.5, type 0.3, exact 0.2)
- Double Diamond execution engine (Discover, Define, Design, Deliver)
- AC decomposition into hierarchical tree with max depth 5 and 2-5 children per node
- Topological sort (Kahn's algorithm) for parallel execution level computation
- 3-stage evaluation pipeline: Mechanical (lint/build/test/coverage), Semantic (LLM compliance/drift/gaming), Consensus (voting or deliberative)
- Wonder engine for Socratic gap analysis with heuristic fallback
- Reflect engine for ontology mutation proposals with stagnation-breaking forced mutations
- Multi-signal convergence detection: ontology similarity, stagnation window, oscillation, exit gates, max generations
- Evolutionary loop orchestrating Wonder, Reflect, Execute, Evaluate cycles (up to 30 generations)
- Typed event system with 18 event variants (no untyped dict payloads)
- SQLite event store with session-based storage and replay
- LlmAdapter trait for provider-agnostic LLM integration
- MockLlmAdapter for comprehensive testing without LLM
- CLI with interview, evolve, evaluate, config, and info subcommands
- 199 tests covering all modules

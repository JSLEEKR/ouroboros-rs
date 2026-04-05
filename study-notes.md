# Study Notes: ouroboros

**Repo:** https://github.com/Q00/ouroboros
**Stars:** 1,889 | **Language:** Python 3.12+ | **License:** MIT
**Studied:** 2026-04-04

---

## Architecture

### Directory Structure (src/ouroboros/)

```
src/ouroboros/
├── agents/           # 21 agent persona definitions (markdown) + loader
├── bigbang/          # Interview engine, ambiguity scoring, seed generation
│   ├── interview.py        # Socratic interview state machine
│   ├── ambiguity.py        # Weighted ambiguity scoring (0-1 scale)
│   ├── seed_generator.py   # Interview → immutable Seed conversion
│   ├── brownfield.py       # Existing codebase detection
│   ├── explore.py          # Codebase exploration
│   ├── question_classifier.py
│   ├── pm_interview.py     # Product management interview
│   ├── pm_document.py      # PM document generation
│   ├── pm_seed.py          # PM seed generation
│   └── pm_completion.py    # PM completion logic
├── cli/              # Typer CLI entry point
├── codex/            # Codex CLI runtime adapter
├── config/           # Configuration management
├── core/             # Core domain types (19 files)
│   ├── seed.py             # Immutable Seed schema (Pydantic frozen models)
│   ├── lineage.py          # OntologyLineage: generation tracking, OntologyDelta
│   ├── ac_tree.py          # Acceptance Criteria tree (hierarchical decomposition)
│   ├── ontology_questions.py  # 5 ontological question types
│   ├── ontology_aspect.py  # AOP-style ontological analysis
│   ├── types.py            # Result[T,E] monad, type aliases
│   ├── context.py          # Execution context
│   ├── security.py         # Input validation
│   ├── git_workflow.py     # Git operations
│   └── ...                 # file_lock, retry, ttl_cache, json_utils, text
├── evaluation/       # 3-stage evaluation pipeline
│   ├── pipeline.py         # Stage orchestrator (Mechanical → Semantic → Consensus)
│   ├── mechanical.py       # Stage 1: lint/build/test/coverage checks
│   ├── semantic.py         # Stage 2: LLM-based AC compliance + drift detection
│   ├── consensus.py        # Stage 3: Multi-model voting OR deliberative consensus
│   ├── trigger.py          # Consensus trigger logic
│   ├── models.py           # Evaluation data models
│   └── artifact_collector.py, verification_artifacts.py, languages.py, json_utils.py
├── events/           # Event sourcing (base, decomposition, evaluation, interview, lineage, ontology)
├── evolution/        # Evolutionary loop
│   ├── loop.py             # EvolutionaryLoop orchestrator (up to 30 generations)
│   ├── convergence.py      # Multi-signal convergence detection
│   ├── wonder.py           # Socratic gap identification between generations
│   ├── reflect.py          # Ontology mutation proposal engine
│   ├── projector.py        # Event → lineage state projection
│   └── regression.py       # AC regression detection
├── execution/        # Task execution
│   ├── double_diamond.py   # 4-phase Discover→Define→Design→Deliver cycle
│   ├── decomposition.py    # AC decomposition (2-5 children, max depth 5)
│   ├── atomicity.py        # AC atomicity checking
│   └── subagent.py         # SubAgent isolation for parallel ACs
├── mcp/              # MCP server integration
├── observability/    # Structured logging, metrics
├── orchestrator/     # Runtime coordination (23 files)
│   ├── runner.py           # Main execution loop (message streaming)
│   ├── coordinator.py      # High-level workflow coordination
│   ├── parallel_executor.py  # Parallel AC execution
│   ├── session.py          # Session management with resume support
│   ├── control_plane.py    # Execution control
│   └── ...                 # adapters, capabilities, heartbeat, policies
├── persistence/      # SQLite event store, migrations, checkpoints
├── plugin/           # Claude Code plugin system
├── pm/               # Product management workflows
├── providers/        # LLM provider adapters (Claude, Codex, LiteLLM)
├── resilience/       # Stagnation detection, retry strategies
├── routing/          # Model routing logic
├── secondary/        # Secondary features
├── strategies/       # Devil's advocate strategy
├── tui/              # Terminal UI (Textual-based)
└── verification/     # Additional verification logic
```

### Data Flow

```
User Input
    ↓
[BigBang: Interview Engine]
    ↓ Socratic Q&A rounds (multi-perspective panel)
    ↓ Ambiguity scoring (weighted: goal 40%, constraints 30%, criteria 30%)
    ↓ Gate: ambiguity ≤ 0.2
    ↓
[BigBang: Seed Generator]
    ↓ LLM extracts structured requirements → immutable Seed
    ↓
[Evolution: Loop] ─── Generation 1..30 ──────────────────────┐
    │                                                          │
    ├─ [Wonder Engine] (Gen 2+)                                │
    │   └─ Identify gaps, tensions in current ontology         │
    │                                                          │
    ├─ [Reflect Engine]                                        │
    │   └─ Propose ontology mutations (add/modify/remove)      │
    │                                                          │
    ├─ [Seed Generator] (evolve from reflect)                  │
    │   └─ Apply mutations → new immutable Seed                │
    │                                                          │
    ├─ [Execution: Double Diamond]                             │
    │   ├─ Discover (diverge) → Define (converge)              │
    │   ├─ AC Decomposition (recursive, max depth 5)           │
    │   ├─ Design (diverge) → Deliver (converge)               │
    │   └─ Parallel execution via topological sort             │
    │                                                          │
    ├─ [Evaluation Pipeline]                                   │
    │   ├─ Stage 1: Mechanical (lint, build, test, coverage≥0.7)│
    │   ├─ Stage 2: Semantic (LLM: compliance, drift, gaming)  │
    │   └─ Stage 3: Consensus (multi-model vote OR deliberative)│
    │                                                          │
    ├─ [Convergence Check]                                     │
    │   ├─ Ontology similarity ≥ 0.95?                         │
    │   ├─ Stagnation detection (3-gen window)?                │
    │   ├─ Oscillation detection (A→B→A)?                      │
    │   └─ Gates: eval score, AC pass, regression, validation  │
    │                                                          │
    └───── Loop or Terminate ─────────────────────────────────┘
    ↓
Final Seed + Artifacts
```

---

## Core Insight

"This project's key innovation is treating specifications as an **evolving ontology** rather than a static document. By combining Socratic questioning (to expose hidden assumptions), ambiguity scoring (to gate premature coding), and an evolutionary loop (Wonder → Reflect → Execute → Evaluate), ouroboros creates a closed-loop system where each generation's evaluation feedback drives ontology mutations until convergence. The specification isn't written once — it co-evolves with the code."

The secondary insight is the **Double Diamond decomposition** of acceptance criteria into a hierarchical tree with topological execution ordering, enabling parallel sub-agent execution of independent tasks.

---

## Key Algorithms/Patterns

### 1. Socratic Interview with Multi-Perspective Panel
- 5 internal perspectives (Researcher, Simplifier, Architect, Breadth-Keeper, Seed-Closer) rotate based on round number
- Rounds 1-2: exploration. Rounds 3-5: architecture. Rounds 6+: closure
- No hard round limit — user controls when to stop
- Brownfield detection triggers codebase exploration

### 2. Weighted Ambiguity Scoring
- Greenfield: `ambiguity = 1 - (goal*0.40 + constraints*0.30 + criteria*0.30)`
- Brownfield: adds context clarity at 15%, reweights others (0.35/0.25/0.25/0.15)
- Gate threshold: ≤ 0.2 to proceed to seed generation
- LLM-based component scoring with retry/truncation recovery

### 3. Immutable Seed Schema (Pydantic frozen=True)
- All models frozen — mutations create new instances
- Seed contains: goal, constraints, acceptance_criteria, ontology_schema, evaluation_principles, exit_conditions, metadata
- Direction (goal, constraints, AC) is immutable per generation
- OntologySchema has typed fields (name:type:description)

### 4. Evolutionary Loop (up to 30 generations)
- Gen 1: Seed → Execute → Evaluate
- Gen 2+: Wonder → Reflect → Seed(evolved) → Execute → Evaluate
- Convergence: ontology similarity ≥ 0.95 across generations
- Stagnation: similarity unchanged for 3 consecutive generations
- Oscillation: period-2 cycling detection (A→B→A→B)
- Multiple gates: eval score ≥ 0.7, all ACs pass, no regressions, validation passed

### 5. Wonder Engine (Socratic Gap Analysis)
- Compares current ontology against evaluation results and lineage history
- Identifies untested assumptions and ontology tensions
- Scope-guarded: only questions relevant to the seed's requirements
- Degraded mode: heuristic fallback when LLM unavailable

### 6. Reflect Engine (Ontology Mutation)
- Proposes add/modify/remove mutations on ontology fields
- Stagnation detection: forces mandatory mutation when similarity ≥ 0.99
- Regression prevention: prioritizes fixing failed ACs
- Convergence: minimal changes when score ≥ 0.8 and approved

### 7. Double Diamond Execution
- 4 phases: Discover (diverge) → Define (converge) → Design (diverge) → Deliver (converge)
- AC atomicity checking: non-atomic ACs decomposed into 2-5 children
- Recursive decomposition up to depth 5
- Topological sort (Kahn's algorithm) for parallel execution levels
- Stagnation detection with sliding window of last 10 cycles

### 8. 3-Stage Evaluation Pipeline
- **Mechanical** (Stage 1): shell commands for lint, build, test, static analysis, coverage ≥ 0.7
- **Semantic** (Stage 2): LLM evaluates AC compliance, goal alignment, drift, reward-hacking risk
- **Consensus** (Stage 3): either multi-model majority voting (2/3 threshold) OR deliberative consensus (advocate + devil's advocate + judge)
- Early termination: pipeline halts on mechanical failure

### 9. OntologyDelta Similarity Calculation
- Weighted field comparison: name presence (0.5) + type match (0.3) + exact match (0.2)
- Used for convergence detection across generations

### 10. Event Sourcing + Lineage Tracking
- All state changes emitted as events to SQLite EventStore
- OntologyLineage projected from event replay (never persisted directly)
- Supports rewind/branching from historical generations
- Session resume via event reconstruction

---

## Dependencies

| Dependency | Role | Can Skip in Rust? |
|-----------|------|-------------------|
| pydantic 2.0+ | Data validation, frozen models | YES — use serde + custom validation |
| aiosqlite | Async SQLite for event store | YES — use rusqlite or sqlx |
| sqlalchemy[asyncio] | ORM for persistence layer | YES — use rusqlite directly |
| typer | CLI framework | YES — use clap |
| rich | Terminal formatting | YES — use colored/termcolor or ratatui |
| structlog | Structured logging | YES — use tracing |
| pyyaml | YAML config/seed files | YES — use serde_yaml |
| anthropic SDK | Claude provider | SKIP — not core logic |
| claude-agent-sdk | Claude Code runtime | SKIP — not core logic |
| litellm | Multi-provider LLM | SKIP — abstract behind trait |
| textual | TUI dashboard | SKIP for MVP — optional later |
| mcp | Model Context Protocol | SKIP for MVP — optional later |

---

## Design Decisions

### 1. Immutability Everywhere (frozen=True)
Why: Prevents accidental state mutation during long-running evolutionary loops. Each generation gets a clean snapshot. Makes event sourcing reliable.

### 2. Result[T,E] Monad Instead of Exceptions
Why: Explicit error handling throughout. Every function declares its failure modes. Chain operations with map/and_then. This maps perfectly to Rust's native Result type.

### 3. Event Sourcing for State
Why: Enables session resume after interruption. Lineage state reconstructed from event replay. Audit trail for every generation. Supports rewind/branching.

### 4. LLM as Core Decision Engine
Why: Ambiguity scoring, question generation, seed extraction, semantic evaluation, and wonder/reflect all delegate to LLM. The framework is a structured orchestration layer around LLM calls.

### 5. Separation of Interview ↔ Seed ↔ Execution ↔ Evaluation
Why: Clean phase boundaries enable independent testing and evolution. Each phase has its own data model and can be run standalone.

### 6. Multi-Perspective Interview Panel
Why: Different perspectives at different stages prevent tunnel vision. Early rounds explore broadly, late rounds converge toward closure.

### 7. Recursive AC Decomposition with Depth Limit
Why: Complex acceptance criteria can be broken into manageable pieces. Max depth 5 prevents infinite recursion. Topological sort enables safe parallelism.

---

## Weaknesses Found

### GitHub Issues (14 open)
1. **#310 (bug)**: MCP server startup blocked by synchronous orphan session scan — causes timeout with large EventStore
2. **#305 (bug)**: `ooo evaluate` fails with nested Claude Agent SDK session errors
3. **#304 (bug)**: `cancel_orphaned_sessions()` timing out on large SQLite DB
4. **#288 (security)**: FastMCP tool wrapper bypasses SecurityLayer checks
5. **#275 (bug)**: `ouroboros_measure_drift` crashes with TypeError on NoneType
6. **#274**: Reduce external dependencies to minimize supply chain risk

### Architectural Weaknesses
1. **Heavy LLM dependency**: Nearly every decision (ambiguity scoring, question generation, seed extraction, semantic eval, wonder, reflect, decomposition) requires an LLM call. No offline/local mode possible.
2. **SQLite scalability**: Event store uses SQLite with blocking scans. Issues #304 and #310 show this breaks at scale. Rust can use a more efficient storage backend.
3. **No streaming evaluation**: Mechanical verification runs shell commands sequentially; no parallel command execution.
4. **Monolithic orchestrator**: 23 files in orchestrator/ with complex session management, runtime adapters, and workflow state. Hard to test in isolation.
5. **Agent personas in markdown files**: 21 markdown files for agent definitions. No schema validation on persona files.
6. **Missing offline heuristics**: Wonder and Reflect have degraded modes, but ambiguity scoring and semantic evaluation have no fallback without LLM.
7. **Python async overhead**: Heavy use of asyncio for what is essentially a state machine with I/O waits. Rust can model this more efficiently with synchronous code or tokio.
8. **No type-safe event schema**: Events use dict[str, Any] payloads. Easy to have schema drift between emitters and consumers.

### Missing Features (from issues + analysis)
1. **Workflow resume after Ctrl+C** (#50) — partially implemented but fragile
2. **Per-agent model configuration** (#173) — currently global
3. **Reasoning effort control** (#184) — not yet supported
4. **OpenCode runtime adapter** (#164) — requested but not implemented
5. **Benchmark/performance tracking** — no metrics on generation speed or LLM token usage per generation

---

## Implementation Plan (Rust)

### Approach
Build ouroboros-rs as a pure-Rust spec-driven workflow engine focused on the core algorithmic pipeline. Skip runtime adapters (Claude SDK, Codex CLI) and provide a clean trait-based LLM interface that users implement for their provider.

### Crate Structure
```
ouroboros-rs/
├── src/
│   ├── lib.rs              # Public API
│   ├── main.rs             # CLI entry (clap)
│   ├── seed/               # Immutable Seed types (serde)
│   │   ├── mod.rs
│   │   ├── schema.rs       # OntologySchema, OntologyField
│   │   └── generator.rs    # Seed generation from interview/reflect
│   ├── interview/          # Socratic interview engine
│   │   ├── mod.rs
│   │   ├── engine.rs       # Multi-perspective interview state machine
│   │   ├── ambiguity.rs    # Weighted ambiguity scoring
│   │   └── perspectives.rs # 5 interview perspectives
│   ├── evolution/          # Evolutionary loop
│   │   ├── mod.rs
│   │   ├── loop.rs         # Generation loop (up to 30)
│   │   ├── wonder.rs       # Gap analysis engine
│   │   ├── reflect.rs      # Ontology mutation engine
│   │   └── convergence.rs  # Multi-signal convergence detection
│   ├── execution/          # Double Diamond execution
│   │   ├── mod.rs
│   │   ├── double_diamond.rs  # 4-phase execution cycle
│   │   ├── decomposition.rs   # AC decomposition (2-5 children)
│   │   ├── ac_tree.rs         # Acceptance criteria tree
│   │   └── topo_sort.rs       # Kahn's algorithm for parallel levels
│   ├── evaluation/         # 3-stage pipeline
│   │   ├── mod.rs
│   │   ├── pipeline.rs     # Stage orchestrator
│   │   ├── mechanical.rs   # Stage 1: command execution
│   │   ├── semantic.rs     # Stage 2: LLM compliance check
│   │   └── consensus.rs    # Stage 3: multi-model voting
│   ├── lineage/            # Generation tracking
│   │   ├── mod.rs
│   │   ├── types.rs        # OntologyLineage, GenerationRecord, OntologyDelta
│   │   └── events.rs       # Event definitions (typed, not dict)
│   ├── persistence/        # Event store
│   │   ├── mod.rs
│   │   └── sqlite.rs       # rusqlite event store
│   ├── llm/                # LLM abstraction
│   │   ├── mod.rs
│   │   ├── traits.rs       # LlmAdapter trait
│   │   └── mock.rs         # Mock adapter for testing
│   └── config/             # Configuration
│       └── mod.rs
├── tests/                  # Integration tests
├── Cargo.toml
└── README.md
```

### Key Rust Advantages
1. **Type-safe events**: Define event enums with typed payloads instead of dict[str, Any]
2. **Native Result<T, E>**: Direct mapping from Python's Result monad — zero overhead
3. **Immutability by default**: Rust structs are immutable unless `mut` — natural fit for Seed/Lineage
4. **Efficient state machines**: Enum-based state machines for interview, generation phases
5. **Parallel execution**: Rayon for CPU-bound tasks, tokio for async I/O
6. **Single binary**: No Python runtime, no dependency management for end users
7. **Memory safety**: No NoneType crashes (#275)

### Key Challenges
1. **LLM interaction layer**: Must define a clean async trait for LLM calls. The original heavily couples to specific Python SDKs. We need a provider-agnostic trait.
2. **Prompt engineering fidelity**: The interview perspectives, wonder prompts, and evaluation prompts are carefully tuned. Must faithfully port the prompt templates.
3. **Convergence algorithm correctness**: OntologyDelta similarity calculation and multi-signal convergence detection must match original behavior exactly.
4. **Event sourcing in Rust**: Typed event system with SQLite persistence. Use rusqlite with serde for event serialization.
5. **Test coverage for state machines**: Interview state machine, generation phase transitions, and convergence signals need exhaustive testing.

### Core Traits
```rust
#[async_trait]
pub trait LlmAdapter: Send + Sync {
    async fn complete(&self, config: CompletionConfig) -> Result<String, ProviderError>;
}

pub trait ConvergenceChecker {
    fn evaluate(&self, lineage: &OntologyLineage) -> ConvergenceSignal;
}

pub trait EvaluationStage {
    async fn evaluate(&self, context: &EvalContext) -> Result<StageResult, EvalError>;
}
```

### Test Target
180+ tests covering:
- Seed immutability and serialization (20+)
- Interview state machine transitions (25+)
- Ambiguity scoring with edge cases (20+)
- Evolutionary loop with mock LLM (30+)
- Convergence detection (stagnation, oscillation, gates) (25+)
- Double Diamond phase execution (20+)
- AC decomposition and topo sort (15+)
- Evaluation pipeline (mechanical, semantic, consensus) (25+)
- Event store persistence and replay (15+)
- OntologyDelta similarity calculation (10+)

# Target Selection

## Project: ouroboros
- **Repo:** https://github.com/Q00/ouroboros
- **Stars:** 1,889
- **Language:** Python
- **Category:** Multi-Agent / Spec-Driven Development
- **Trending Signal:** newcomer = 7.2, momentum = 4.5, trend_score = 3.5
- **Activity:** 275 commits in last 30 days, 73 days old

## Why This Project
- Spec-driven workflow engine with clear algorithmic core: Socratic interview, spec crystallization, Double Diamond decomposition, 3-stage evaluation (Mechanical -> Semantic -> Consensus)
- Pure logic engine with no cloud/UI dependencies — perfect for local reimplementation
- Python original is ideal for Rust reimplementation: 10-100x performance, single binary, memory safety
- The evolutionary loop pattern (Interview -> Seed -> Execute -> Evaluate -> Evolve) is architecturally interesting
- Active development (275 commits/30d) shows the concept has traction and the codebase is mature enough to study

## Core Features to Reimplement (5)
1. **Socratic Interview Engine** — structured questioning to expose hidden assumptions and crystallize requirements
2. **Spec Crystallization** — transform interview answers into immutable, versioned specification documents
3. **Double Diamond Execution** — decompose specs into diverge/converge phases for task planning
4. **3-Stage Evaluation Pipeline** — Mechanical (syntax/types) -> Semantic (logic/intent) -> Consensus (multi-reviewer agreement)
5. **Evolutionary Loop** — feed evaluation output back as input for next generation, with fitness tracking

## Features to Skip
- **Claude Code / Codex CLI integration** — runtime-specific adapters, not core logic
- **Product management workflows** — secondary feature, not core spec engine
- **PyPI packaging / plugin system** — distribution concern, not algorithm

## Implementation Language
**Rust** — Python original -> Rust gives 10-100x performance improvement for spec parsing and evaluation pipelines. Single binary distribution. Strong type system naturally enforces the spec schema validation that ouroboros does at runtime.

## Estimated Difficulty
**Medium** — Core logic is well-defined (interview state machine, spec schema, evaluation pipeline). No external service dependencies. The evolutionary loop adds complexity but is bounded. Main challenge is faithfully reproducing the Socratic questioning patterns and evaluation heuristics.

---

```
TARGET: ouroboros
URL: https://github.com/Q00/ouroboros
STARS: 1,889
ORIGINAL LANG: Python
REIMPL AS: ouroboros-rs
REIMPL LANG: Rust
CORE FEATURES: Socratic interview, spec crystallization, Double Diamond execution, 3-stage evaluation, evolutionary loop
DIFFICULTY: medium
RATIONALE: Pure algorithmic workflow engine with clear core logic, no cloud/UI deps, Python->Rust gives massive perf win + single binary. Active project (275 commits/30d) with novel spec-driven development pattern.
```

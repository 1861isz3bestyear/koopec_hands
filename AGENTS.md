# Project instructions

- Preserve the workspace configuration and keep Calculus deterministic and independent of network, system clocks, and exchange adapters.
- After every modification in this repository, including documentation or configuration changes, run all checks before completing the work: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, and the coverage check below.
- Maintain Rust test coverage strictly above 95% of executable lines across the workspace. Run `cargo llvm-cov --workspace --summary-only` and report the actual result and any setup limitation. A result of exactly 95% does not meet the requirement. Do not exclude production code or lower the threshold merely to pass.

## SQL ownership

- Keep the implementation of `crates/storage` Rust-only. Its SQL migration files belong in `crates/storage/migrations/`.
- In Rust, implement SQL operations only as methods on structs defined in `crates/storage`. This includes read-only queries and test helpers. Other crates and their tests call those methods. Only `crates/storage` may declare SQLx as a dependency, including a dev-dependency.
- In Python, implement SQL operations only as methods on test helper classes under the repository's `tests/` directory. Test cases call those methods and assert the results.

## Test design

Apply ISTQB test principles and techniques proportionately to the change; do not claim ISTQB certification or standards compliance merely because these practices are followed.

- Derive tests from specified behavior and risk. Prioritize financial calculations, data integrity, invalid inputs, and other failures with significant consequences. Identify assumptions and missing requirements instead of inventing expected behavior.
- Name each test `test_<tested_method>_<input_equivalence_class_and_applicable_boundary_data>`. Use the actual method or function name immediately after `test_`. Apply ISTQB equivalence partitioning to identify representative inputs and give distinct classes independently runnable tests. For boundary value analysis, name the input value and its position relative to the limit, for example `test_parse_decimal_scale_8_at_limit` and `test_parse_decimal_scale_9_above_limit`. For a state transition, name the input event sequence.
- Use equivalence partitioning and boundary value analysis for meaningful input classes and limits. Include valid and invalid inputs and values immediately around important boundaries.
- Use decision tables for consequential combinations of conditions, and state-transition tests for stateful behavior, including invalid transitions and recovery where applicable. Preserve and verify chronological order and action precedence when they matter.
- Test observable outcomes and failure paths at appropriate unit, integration, and system boundaries. Use independently calculated examples or a trustworthy reference for expected results; avoid tests that merely repeat the implementation.
- Keep tests deterministic, isolated, repeatable, and independent of execution order. Control external dependencies at boundaries while exercising real components where integration behavior matters.
- Relate significant tests to the requirements or risks they cover, using descriptive names or concise documentation. Review and update tests as behavior and risks change; add regression tests for meaningful defects.
- Treat coverage as a way to identify untested code, not proof of correctness. Consider requirements, risks, and relevant input and state combinations alongside the required coverage measurement. Report failures and unverified behavior honestly.

### Required test review before completion

- Before implementing changed behavior, identify its requirements, risks, input boundaries, state transitions, independent expected results, and applicable baseline comparisons. After implementation, explicitly check each item against the tests; add missing meaningful cases before reporting completion.
- For financial logic, cover profit and loss in each supported direction, fees and rounding boundaries, arithmetic failure without partial mutation, and multi-event state where applicable. Compare migration behavior against pinned source traces with stated tolerances; if a baseline or contract is unavailable, report the exact unverified behavior rather than claiming parity.
- Report actual coverage and any uncovered material risks separately. A passing coverage gate is not a substitute for the risk review. Do not claim complete compliance when requirements or checks remain unverified.

### Independent acceptance criteria

- Assess three independent criteria for every change: (1) risk-based test design using the ISTQB-inspired practices above, (2) the required executable-line coverage threshold, and (3) formatting and lint checks. Passing one criterion does not establish either of the others.
- If the Cargo workflow already fails when lint diagnostics occur, its lint result may be reported as part of that workflow; test-design review and coverage remain two independently assessed criteria. A passing `cargo test` alone must not be treated as proof that linting ran. Report each applicable result and any unverified requirement.

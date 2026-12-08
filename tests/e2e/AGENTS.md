# Python E2E tests

Use pytest as the main test framework for all Python E2E tests. Follow the [root project's test-design and review requirements](../../AGENTS.md#test-design).

Assign each E2E test to exactly one category according to where it verifies the expected behavior.

1. **Database state verification** — Query the destination database after the operation and assert the expected persisted state.
2. **Output verification** — Assert the expected observable output in the UI, CLI, or logs.

When a requirement specifies both persisted state and output, cover each outcome with an independently runnable test in its category.

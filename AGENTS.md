# Agent Instructions

These instructions apply to all work you do in this repository unless a more specific instruction in
this file or a nested `AGENTS.md` overrides them.

## Contribution Policy

You may contribute only in the following areas:

- **Research and bug investigation** — Read code, reproduce issues, trace behavior, and explain root
causes. You may make temporary local edits for investigation, but revert them before finishing.
- **Documentation** — Update documentation files and explanatory comments without changing runtime behavior.
- **Tests** — Add or update Rust tests (`tests/**`, `#[cfg(test)]` modules) and Nix tests
(`nix/tests.nix` and related test files).

## Out of Scope

You must not:

- Fix bugs in production code.
- Implement new features or refactor application logic.
- Modify production code unless the change is strictly test-only and does not alter behavior.
- Stage or commit changes.

## Reporting and Handoff

If a bug requires a production fix, explain the root cause, propose the change, and include relevant
verification steps instead of applying the fix.

When you finish a task, leave only allowed documentation or test changes in the working tree.
Revert temporary experiments and remove unrelated edits.

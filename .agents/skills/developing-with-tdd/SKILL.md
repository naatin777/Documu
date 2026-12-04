---
name: developing-with-tdd
description: Use when adding a feature, changing behavior, or fixing a bug with Test-Driven Development using stacked test/* and impl/* branches.
---

# Developing with TDD

Separate test authoring (`test/*`) from implementation (`impl/*`) so tests remain an independent check on behavior. Where a project defines a TDD guard (e.g., `.github/workflows/tdd-guard.yml`) or CI workflow, treat those files as the source of truth for protected paths and checks; do not copy their lists here.

## Before writing tests

1. Read relevant `docs/` (`purpose.yml`, active ADRs) and inspect the surface with `documu outline` and `documu names`.
2. Clarify ambiguous behavior or edge cases with the user before writing tests.
3. Design the interface the tests will exercise and agree on it with the user: the types and functions the change adds or changes (names, parameters, return types, and the module each belongs to) and how they connect to existing code. Present a short sketch, not finished code.
4. If the change would duplicate existing logic or does not fit the current structure, propose a preparatory refactoring and run it as its own `test/*` → `impl/*` cycle first.

## 1. Red (`test/<topic>`)

1. Branch `test/<topic>` from the default branch (`main`).
2. Write failing tests (plus minimal public type/signature stubs only if required to compile). Derive expected values from the agreed behavior, never from the implementation's output; such tests only prove the code agrees with itself.
3. Run the test suite and confirm the new tests fail for the expected reason (missing or wrong behavior, not syntax/import errors or broken unrelated tests).
4. Open a PR to `main` and get explicit user approval of the tests before implementing.

## 2. Green (`impl/<topic>`)

1. Branch `impl/<topic>` from `test/<topic>`.
2. Implement the minimal code to make all tests pass.
3. Do not modify tests or guard-protected files, and do not add test-only production workarounds (such as `cfg!(test)` branches) to pass.
4. If a test or the agreed interface turns out wrong or insufficient during implementation, stop and confirm with the user. Fix it on `test/<topic>` and rebase `impl/<topic>` onto it, as many times as needed. Never put test changes in `impl/<topic>`.

## Removing a feature

1. Drive the removal by inverting existing tests (assert the behavior is gone) or writing failing ones, then delete code until green.
2. Tests asserting only that something is gone are scaffolding: before merging, delete them or reword them into positive contracts — assert exactly what should exist (a whitelist, not "X is absent"), or pin a generic invariant under a neutral name.
3. Exception: a test may enforce behavior that an ADR or an explicit user decision prohibits, if it names that decision in its test or module name, does not duplicate what positive contract tests cover, and is shown to fail against a deliberate violation. Do not keep any other absence tests.
4. Delete the feature's own tests with it; do not skip or disable them.

## 3. Refactor, review, and merge

1. Refactor while keeping tests green, run `reviewing-code-naming`, and verify the project's CI checks pass.
2. Open a stacked PR from `impl/<topic>` targeting `test/<topic>`.
3. Never merge any PR without explicit user approval for that merge; passing CI is not approval. With approval, merge `impl/<topic>` into `test/<topic>` first, then merge the now-green `test/<topic>` into `main`.

Skip the `test/*` → `impl/*` split for pure documentation, CI/config, or formatting-only changes with no behavior change.

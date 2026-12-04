---
name: reviewing-code-naming
description: Use when writing or reviewing code in a project with Documu docs, to check that names are built only from allowed vocabulary and that a function's signature alone tells what it does.
---

# Reviewing code naming against the glossary

## Vocabulary

A name (function, method, type, field, constant, module, file) may be built only from:

1. general words in their general meaning
2. idioms of the language and its ecosystem: the standard library, frameworks and libraries the project depends on, and external standards, each in its established meaning
3. `term`s in glossary.yml (under the `docs_dir` in documu.yml), verbatim or converted to the language's case convention (`verify reference` → `VerifyReference`, `verify_reference`)

Anything else is a finding: coined words, non-idiomatic abbreviations, project concepts missing from the glossary, or general words in a project-specific meaning. An `avoid_terms` entry is a finding only in the context its `reason` describes.

Exempt: local variables, closure parameters, loop bindings, and names fixed by a trait, interface, or framework (`fmt`, `from`, `onCreate`).

## Signature

It is a finding if the name, parameters, and return type alone do not tell what a function or method does.

## Reading surface

When documu is available, start from `documu outline` instead of reading whole files. Use `documu outline --all` when private declarations are in scope. Read bodies only where the outline leaves behavior unclear. If documu or the language is unavailable, inspect declarations directly.

## Types

Type names follow the vocabulary rules. Use a domain type instead of a primitive (newtype in Rust, value class in Kotlin, branded type in TypeScript) when a parameter or return value is an id of a model entity, has an invariant, or could be swapped with another parameter of the same primitive type. Check the invariant where the value is constructed, not where it is used.

## Resolving findings

- If the vocabulary exists, rename with it.
- If the concept belongs to the model but has no word, do not invent one in code. Propose a glossary term to the user (creating-documu-docs), then rename. An unnamed concept means the model is not settled yet, not that the name is bad.
- If the concept is an implementation detail, reword with general or idiomatic vocabulary instead of proposing a glossary term. The glossary holds the model, not implementation vocabulary.
- A Types finding changes types, not just names. Propose the type change before applying it, and keep it scoped to the finding.
- Confirm renames of public API with the user before applying them.

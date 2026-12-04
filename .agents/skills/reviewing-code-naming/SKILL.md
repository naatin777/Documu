---
name: reviewing-code-naming
description: Use when writing or reviewing code in a project with Documu docs, to check that names are built only from allowed vocabulary and that a function's signature alone tells what it does.
---

# Reviewing code naming

## Vocabulary

A name (function, method, type, field, constant, module, file) may be built only from:

1. general words in their general meaning
2. idioms of the language and its ecosystem: the standard library, frameworks and libraries the project depends on, and external standards, each in its established meaning
3. names already present in the project's code, extracted with `documu names` (add `--all` to include private items)

Anything else is a finding: coined words, non-idiomatic abbreviations, or general words in a project-specific meaning.

Exempt: local variables, closure parameters, loop bindings, and names fixed by a trait, interface, or framework (`fmt`, `from`, `onCreate`).

## Namespaces

Judge a name together with its namespace, not the bare word: `check::run` is meaningful where `run` alone is not. Compare new names against the qualified names from `documu names`:

- it is a finding if the same concept appears under two different names
- it is a finding if the same name is used for two different concepts in a way that misleads

## Signature

It is a finding if the name, parameters, and return type alone do not tell what a function or method does.

## Reading surface

When documu is available, start from `documu names` and `documu outline` instead of reading whole files. Use `--all` when private declarations are in scope. Read bodies only where they leave behavior unclear. If documu or the language is unavailable, inspect declarations directly.

## Types

Type names follow the vocabulary rules. Use a domain type instead of a primitive (newtype in Rust, value class in Kotlin, branded type in TypeScript) when a parameter or return value is an id of a model entity, has an invariant, or could be swapped with another parameter of the same primitive type. Check the invariant where the value is constructed, not where it is used.

## Resolving findings

- If a fitting name already exists in the code, rename with it. The same concept must not get a second name.
- If the concept belongs to the model but has no name yet, do not invent one silently: propose the name to the user, or state it in the PR that introduces it, and confirm before use. An unnamed concept means the model is not settled yet, not that the name is bad.
- If the concept is an implementation detail, reword with general or idiomatic vocabulary.
- A Types finding changes types, not just names. Propose the type change before applying it, and keep it scoped to the finding.
- Confirm renames of public API with the user before applying them.

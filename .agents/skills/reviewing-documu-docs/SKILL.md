---
name: reviewing-documu-docs
description: Use to review Documu's purpose.yml, glossary.yml, ADRs, goals, and requirements against the prose guidance in their schemas, after creating or editing these documents, when migrating existing notes, or when the user asks for a review of Documu documents.
---

# Reviewing Documu documents

`documu check` validates structure, not semantic fit. The source of truth for meaning is the schema descriptions; do not copy a checklist here.

1. Re-read the target schema with `documu schema purpose|glossary|adr|goals|requirements` and check each field against its description.
2. Judge points that one file cannot settle (such as goal sufficiency) by reading the whole graph.
3. List the dimensions of behavior the document does not constrain, and confirm with the user whether each is intentional freedom or an oversight.
4. Split findings into wording fixes and intent changes. Fix wording directly; confirm intent changes (goal parent/child relations, responsibility, the meaning of a term, scope, non_goals) with the user before applying them.
5. After the semantic review, run `documu check` and report the two results separately.

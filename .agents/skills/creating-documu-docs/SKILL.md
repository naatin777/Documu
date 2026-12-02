---
name: creating-documu-docs
description: Use when creating or appending to Documu's purpose.yml, glossary.yml, ADRs, goals, or requirements, such as introducing documu to a project, drafting an ADR, adding a glossary term, or writing a goal or requirement. Documents are produced through research and questions to the user.
---

# Creating Documu documents

The source of truth is the descriptions in `documu schema purpose|glossary|adr|goals|requirements`. Do not copy rules here; copies rot.

## Common

- Do not ask what research or existing docs can answer. Do not guess what only the user knows.
- Confirm interpretations of the user's words before writing them; never stretch a short remark into an audience or purpose.
- Enumerate enumerable spaces (options, existing approaches) exhaustively.
- Present drafts and get explicit approval before moving on to the next document or to implementation. Answers to questions are not approval.
- After creating, review with reviewing-documu-docs, then run `documu check`.

## purpose / goals / requirements: elicit intent

The material is in the user's head. Research fills only purpose's `existing_limits` (real similar tools and existing approaches).

1. Grow statements with "why is this needed?" and "what would make it achieved?". The user's first phrasing is usually a task or a means; do not adopt it as is.
2. Ask about intent with open-ended questions. Options confine answers to what you anticipated; use them only for pinning once intent is settled.
3. **While drafting, list the dimensions of behavior the draft does not constrain, and have the user choose for each: pin it, or leave it intentionally free.** Silence cannot distinguish "free by design" from "overlooked".
4. Write concrete fit_criterion examples on the spot. If you cannot, the statement is not yet observable; go back to 1.

## ADR / glossary: research

The material is external. Read primary sources (official docs, specs, repositories), existing code, and commit history.

- ADR: research each alternative's reality and adoption until you can state each one's strongest case, not the majority view or a first impression. The user decides which to adopt.
- glossary: the gap between a term's general meaning and its project-specific meaning.

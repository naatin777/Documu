---
name: creating-documu-docs
description: Use when creating or appending to Documu's purpose.yml, glossary.yml, ADRs, goals, or requirements, such as introducing documu to a project, drafting an ADR, adding a glossary term, or writing a goal or requirement. Documents are produced through research and questions to the user.
---

# Creating Documu documents

The source of truth is the descriptions in `documu schema purpose|glossary|adr|goals|requirements`. Do not copy rules here (copies rot).

## Common

- Do not ask what research can answer. Do not guess what only the user knows.
- Confirm your interpretation of the user's words before writing it down. Do not stretch a short remark into an audience or a purpose.
- Enumerate enumerable spaces (options, existing approaches) exhaustively.
- Present drafts and get explicit approval before moving on to the next document or to implementation. Answers to questions are not approval.
- After creating, review with reviewing-documu-docs, then run `documu check`.

## purpose / goals / requirements: elicit intent

The material is in the user's head. Research fills only purpose's `existing_limits` (real similar tools and existing approaches).

1. Read the existing purpose, goals, and requirements before asking.
2. Grow statements with "why is this needed?" and "what would make it achieved?". The user's first phrasing is usually a task or a means, so do not adopt it as is.
3. Ask about intent with open-ended questions. Options confine answers to what you anticipated, so use them only for pinning once intent is settled.
4. **While drafting, list the dimensions of behavior the draft does not constrain, and have the user choose for each: pin it, or leave it intentionally free.** Silence cannot distinguish "free by design" from "overlooked".
5. Write concrete fit_criterion examples on the spot. If you cannot, the statement is not yet observable; go back to 2.

## ADR / glossary: research

The material is external. Read primary sources (official docs, specs, repositories), existing code, and commit history.

- ADR: investigate each alternative's reality and adoption, and do not write until you can state the strongest case for each. Do not write from the majority view or first impressions. The user decides which to adopt.
- glossary: the gap between a term's general meaning and its project-specific meaning.

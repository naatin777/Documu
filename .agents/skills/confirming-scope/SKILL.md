---
name: confirming-scope
description: Use before implementing a feature or change, to confirm with the user what should be built and that the chosen approach is the best of the realistic alternatives.
---

# Confirming scope

Implementation locks in decisions that are cheap to change beforehand and expensive to change during review. Confirm scope before writing code, and again whenever the scope drifts while working.

## Fit

1. Read `docs/purpose.yml` and the active ADRs. If the request conflicts with the purpose, a non-goal, or an active decision, surface the conflict before proceeding: the resolution may be adjusting the request, superseding the ADR, or not doing the work.
2. Ask what the user is trying to achieve, not only what they asked to build. A request is often phrased as a means, and a different means may serve the end better.

## Alternatives

1. Enumerate the realistic approaches, including doing nothing and reusing what already exists. State each approach's strongest case; do not argue for your favorite by weakening the others.
2. Research each approach against current sources — official documentation, repositories, recent releases and discussions. Training knowledge is often stale: libraries get deprecated, versions change, and practices move. Verify what is true now before comparing.
3. Have the user choose. Do not start implementation on an approach you selected yourself.
4. If a better approach emerges mid-implementation, stop and re-confirm rather than finishing the worse one out of momentum.

## Output

State the agreed scope in the PR that implements it: what is included, what is deliberately excluded, and which alternatives were rejected. A reviewer or agent reading the PR later should not have to reconstruct why this approach was taken.

# Feynman Notes For Next Step Grounding And Viability

## Purpose

This note captures what is actually useful from the `getcompanion-ai/feynman` repo as inspiration for Ousia's `grounding` and `viability` checks.

The goal is not to turn Ousia into a general research agent.

The goal is to make bounded next-step research more disciplined, more source-aware, and more honest about uncertainty.

## High-Level Judgment

`recommended`:

Borrow research discipline and verification patterns.

`not yet`:

Do not copy Feynman's full runtime shape, multi-agent orchestration model, artifact sprawl, or general-purpose workflow surface.

Feynman is a full research system with separate workflows such as deep research, literature review, source comparison, and paper audit. Ousia's next-step panel is narrower and should stay narrower.

## What Looks Worth Borrowing

### 1. Separate Evidence Gathering From Verification

This is the strongest useful pattern.

Feynman draws a clear line between:

- a researcher role that finds and extracts evidence
- a verifier role that checks whether the cited source actually supports the attached claim

For Ousia:

- a `grounding` or `viability` check should not count as `supported` just because the model found a plausible source
- a result should only become `supported` after a lightweight verification pass confirms that the source actually backs the claim being made

This is especially important for `viability`, where weak search results can otherwise create fake confidence.

### 2. Use A Small Evidence Table Per Check

Feynman's researcher docs describe a compact evidence table with stable source IDs, direct URLs, claim summaries, source type, and confidence.

Ousia does not need file-heavy research artifacts, but each next-step research suggestion would benefit from storing a compact internal evidence table such as:

| Field | Meaning |
|---|---|
| `sourceId` | Stable local identifier for citations |
| `url` | Direct checkable source |
| `title` | Source label for UI |
| `keyClaim` | What the source supports |
| `sourceType` | official / primary / secondary / self-reported |
| `confidence` | high / medium / low |
| `status` | read_directly / inferred / unresolved |

This would make research cards more inspectable without turning the panel into a report viewer.

### 3. Tighten Search Method, Not Just Output Shape

Feynman's researcher and web-search docs contain a few concrete behaviors worth copying:

- start with 2-4 varied-angle queries instead of one narrow query
- progressively narrow terminology after first-pass results
- use domain filtering when source quality is weak
- use recency filtering for fast-moving claims
- fetch full content for important results instead of relying on snippets

For Ousia this matters because `grounding` and `viability` currently risk feeling arbitrary if the search path is opaque or too shallow.

### 4. Treat Viability As Comparison, Not Single-Source Validation

Feynman's source-comparison workflow is a better model for `viability` than its general deep-research flow.

Useful frame:

- `agreement`
- `disagreement`
- `uncertainty`

That maps well to viability work:

- what sources agree the draft's assumption depends on
- what sources contradict the draft's market, legal, operational, or competitive claim
- what remains unresolved because sources measure different things or use different frames

This is better than forcing `viability` into a binary true/false result.

### 5. Add Severity To Viability Findings

Feynman's reviewer agent uses `FATAL`, `MAJOR`, and `MINOR`.

That pattern is useful for Ousia's viability checks because not all problems should block rewriting equally.

Possible mapping:

- `FATAL`: the idea likely fails as written or depends on a false premise
- `MAJOR`: viable only if narrowed, hedged, or re-scoped
- `MINOR`: caveat worth naming but not a blocker

This would make viability outputs more actionable than a flat `problem` label.

### 6. Be Stricter About Unsupported Claims

Feynman's verifier explicitly removes or weakens claims that cannot be sourced.

Ousia should copy the principle, even if the UI stays lighter:

- do not preserve hard factual confidence when sources do not support it
- downgrade unsupported claims to tentative language
- surface unresolved status clearly instead of pretending the check succeeded

This fits both `grounding` and `viability`.

### 7. Mark Evidence Status Honestly

One of the strongest patterns in the researcher docs is explicit distinction between:

- claims read directly
- claims inferred from multiple sources
- unresolved questions

Ousia should expose this in the underlying suggestion metadata even if the initial UI remains compact.

That would make the panel's research results feel less magical and more trustworthy.

## How This Maps To Grounding

`grounding` should focus on:

- factual claims
- external dependencies
- legal or regulatory assertions
- market or landscape statements when the issue is whether the claim is true

Recommended improvements:

- add a separate verification step before returning `supported`
- store compact evidence rows, not just freeform citations
- prefer official or primary sources where possible
- label each grounded claim as `read_directly`, `inferred`, or `unresolved`

## How This Maps To Viability

`viability` should focus on environmental reality, not abstract plausibility.

That means:

- market entry assumptions
- adoption friction
- procurement burden
- pricing realities
- operational dependencies
- regulatory constraints
- competitive pressure

Recommended improvements:

- model viability as a comparison across sources, not a single-source lookup
- separate `agreement`, `disagreement`, and `uncertainty`
- add severity so the panel can distinguish blockers from caveats
- compare draft claims against real-world constraints the way Feynman's audit flow compares paper claims against code reality

## What Not To Copy

`no`:

- full multi-agent research orchestration inside the next-step panel
- deep-research style artifact trees
- provenance sidecars for every bounded panel interaction
- general-purpose literature-review and paper-audit workflows in the product UI
- a second product identity where Ousia becomes a research console

These patterns make sense for Feynman because research is the product. They would add noise here.

## Plausible Later Borrow

`plausible`:

- a lightweight provenance summary on each research suggestion
- explicit source acceptance and rejection accounting
- a post-research verifier pass before allowing a rewrite to inherit confident wording
- draft-anchored inline annotations for research findings

## Concrete Product Direction

If Ousia borrows from Feynman, the best direction is:

1. keep `grounding` and `viability` bounded
2. make evidence gathering more disciplined
3. add a distinct verification step
4. make `viability` comparison-based and severity-aware
5. expose uncertainty honestly

That would sharpen trust without changing the product into a general research agent.

## Sources

- GitHub repo: <https://github.com/getcompanion-ai/feynman>
- Feynman overview: <https://www.feynman.is/>
- Deep Research workflow: <https://www.mintlify.com/getcompanion-ai/feynman/workflows/deep-research>
- Literature Review workflow: <https://www.mintlify.com/getcompanion-ai/feynman/workflows/literature-review>
- Source Comparison workflow: <https://www.mintlify.com/getcompanion-ai/feynman/workflows/compare>
- Paper Audit workflow: <https://www.mintlify.com/getcompanion-ai/feynman/workflows/audit>
- Researcher agent: <https://www.mintlify.com/getcompanion-ai/feynman/agents/researcher>
- Reviewer agent: <https://www.mintlify.com/getcompanion-ai/feynman/agents/reviewer>
- Verifier agent: <https://www.mintlify.com/getcompanion-ai/feynman/agents/verifier>
- Web search tool: <https://www.mintlify.com/getcompanion-ai/feynman/tools/web-search>

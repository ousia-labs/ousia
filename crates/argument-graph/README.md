# Ousia Argument Graph

Small, serializable Rust domain model for Ousia's graph-first argument
analysis.

The crate provides a canonical document analysis containing propositions,
inference schemes, source spans, cause references for Coherence and Cohesion,
six argument finding kinds with single openings, cause-to-graph grounding, graph
queries, and structural validation. Repeated occurrences of one
proposition share a node and retain every exact source span. A missing premise
is represented once as a proposition connected to the scheme that requires it.

The crate does not own the Aristotelian cause reading. The application combines
its assessment-owned cause analysis with this crate's validated graph references.

This crate does not run inference, read drafts, persist analyses, or contain UI
contracts. The Tauri backend resolves model-provided quotes to source spans and
constructs graphs through this model.

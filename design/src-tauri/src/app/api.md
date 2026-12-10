# Tauri Command API

## What

Exposes backend document, branch, analysis, conversation, export, and inference
operations to the frontend.

## Why

The webview needs one serializable command boundary with stable error handling
and shared runtime state.

## How

It validates command payloads, delegates domain work to owning modules, manages
analysis run cancellation, and converts backend errors to command strings.
Document reads return revisions, and document saves include both title and text.
Analysis has one refresh command with progress and cancellation.
Analysis reads return the selected persisted snapshot through `load_analysis_snapshot`.
Overview-reveal marking delegates document and snapshot IDs to analysis persistence.

Feedback turns forward the same caller-supplied request UUID used by cancellation into the common conversation pipeline, preserving retry identity across UI modes.

get_openai_catalog and set_openai_selection expose the shared contract and pair validation. Frequent get_inference_state polling reads account/runtime status without model discovery.

Child deletion cancels subtree runs, returns removed IDs and surviving selection,
and retires the collected provider threads after deletion.

`save_sidebar_order` accepts ordered stable IDs and an optional main-branch
parent ID. It routes top-level and direct-branch scopes to atomic document ordering.

Inference commands expose flat shared account state, language and atomic
model/reasoning selection. Local install/remove/unload, idle timeout and provider
selection commands are absent.

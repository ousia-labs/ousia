# Guided Revision

## Status

The current implementation is described in
[the interface design](../src/guided/GuidedPanel.md) and
[the backend design](../src-tauri/src/guided_revision/mod.md).
The conversation and revision experience still requires evaluation with real
ideas.

## Purpose

Help a writer develop an idea through one continuous conversation with an agent
that can discuss the document, ask useful questions, and propose revisions.
The agent takes initiative while the writer can redirect it through ordinary
written responses.

## Workflow Selection

- Select feedback exploration or guided revision in Settings.
- Keep the existing marker conversations as the feedback exploration workflow.
- Give guided revision its own conversation and session state.
- Both workflows start with the same document analysis engine.
- Defer seamless switching and conversation continuity between workflows until
  the guided experience is understood.

## Conversation

The completed analysis informs the opening question. Subsequent turns follow
the current document, the discussion, and the writer's established decisions.

- Use written responses only; do not present multiple-choice answers.
- Accept brief answers, rough thoughts, uncertainty, disagreement, and changes
  of direction.
- Ask one focused question when a decision or missing information is needed.
- Explain, explore, or propose edits when those actions are more useful than
  another question. Do not require every response to end with a question.
- Generate questions progressively; earlier answers can make later concerns
  irrelevant.
- Distinguish decisions from alternatives being explored. Discussing an option
  does not establish it as the writer's position.

The interaction takes inspiration from conversational editing in an agent
panel: discussion and visible document changes remain connected, with review
and undo available throughout.

## Choosing What Comes Next

Follow dependencies between decisions. Coherence and cohesion already draw on
the four causes in [Ousia's analysis workflow](../src-tauri/src/analysis/workflow.md). Group
findings that depend on the same underlying decision into one discussion.

Direction, explanatory support, reasoning, and expression provide a broad
priority order. A logical problem that undermines the central idea may come
first; an ambiguous sentence may need clarification before analysis can proceed.
Sufficient perspectives do not require questions or revisions.

| What is unresolved | Response |
| --- | --- |
| The writer's intention | Ask about the intended direction and discuss its consequences. |
| Missing knowledge or evidence | Ask what is known, preserve uncertainty, or leave a research question. |
| A disputed diagnosis | Let the writer explain and reconsider the reading. |
| Clear meaning expressed poorly | Propose an edit without manufacturing a question. |

## Revisions

Rewriting is part of the conversation. The agent can propose changes when the
discussion establishes enough direction, and the writer can request, limit,
defer, or redirect a revision in ordinary language. There is no fixed rewrite
after every answer or mandatory separate rewrite command.

- Show proposed changes for acceptance, rejection, or adjustment.
- Group connected changes into coherent rounds. A change in purpose may affect
  several paragraphs, including the introduction and conclusion.
- Preserve revision checkpoints and undo.
- Preserve the writer's vocabulary, emphasis, and rhythm. Ousia's analytical
  voice governs its explanations, not the document's authorial voice.
- Keep unaffected passages intact.
- Ask when a consequential choice remains open. Do not invent facts, evidence,
  resources, or commitments to complete a rewrite.

## Document And Analysis State

The conversation needs the current document on each turn, including manual
edits. Proposed changes must remain applicable to that version.

The completed analysis remains an immutable checkpoint. After revisions, the
agent must distinguish that assessment from the evolving document. A fresh full
analysis assesses the accepted text independently of the revision conversation;
the entire pipeline need not run after every answer.

## Evaluation

Prototype the conversational editing loop with real ideas before fixing a
question-and-rewrite sequence. Evaluate when initiative is useful and when it
becomes intrusive, whether questions expose consequential decisions, and whether
revisions preserve meaning and voice.

Progress may be a decision, a narrower claim, an explicit assumption, a question
requiring evidence, or an intentional tension retained. Removing a finding does
not by itself establish improvement or real-world readiness.

Promising uses include proposals, explanatory essays, project plans, and
arguments where the writer knows more than the text expresses. Deliberate
literary ambiguity and missing external research need different treatment.

The writer should be able to explain what changed and why. More fluent prose
alone does not establish that the interaction improved their thinking.

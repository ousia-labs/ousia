# Analysis Persistence

## What

Stores and loads selected analysis snapshots and their feedback.

## Why

Snapshots, feedback, conversation epochs, and prepared Guided openings must
change as one database transaction.

## How

It writes normalized rows, validates stored versions and anchors on load, and
passes the captured source into transactional perspective-epoch messages before
mapping the internal representation to the public contract.
Public snapshots expose the captured title as well as text. Stale-source
snapshots can become the selected analysis without changing the current title
or draft; source-hash/title comparison still determines their freshness.
The shared transactional writer validates overview targets before inserting rows;
callers can include the snapshot in a larger welcome-installation transaction.
Stored overview Markdown
and source stay unchanged; loading resolves its links and reference metadata
against that captured source and hash, never the edited draft. Older plain
overviews need no migration.

Loading includes the snapshot's persisted overview-reveal flag. The mark operation
is idempotent, matches both document and snapshot ID, and does not alter analysis
content or mark another snapshot as seen.

The same transaction selects a fresh shared conversation cycle, supersedes unresolved previous-cycle proposals, and optionally records the attributed Guided opening. Existing UI conversation history remains intact; provider thread creation is deferred to the next conversational turn.

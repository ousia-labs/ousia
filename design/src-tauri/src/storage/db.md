# SQLite Schema

## What

Opens the application database and owns its idempotent schema migrations.

## Why

Documents, branches, assessments, analyses, conversations, revisions, and
provider bindings must remain consistent across upgrades.

## How

It enables foreign keys, creates current tables and indexes, backfills older
records, adds required columns, and allocates stable draft numbers.
Analysis snapshots include an additive `overview_revealed` flag, defaulting to
false for new and migrated rows, independently of the stored analysis payload.
The schema includes `bundled_documents`: a stable installation key, document
ID, and timestamp. It deliberately has no document foreign key, so deleting the
introduction does not cause it to be installed again.
Version 29 adds explicit sidebar positions to ideas and branches. Existing
visible order is initialized once through `storage/ordering`; later openings
preserve saved positions. Stable draft and branch numbers remain separate.
Initializes article_sources through the document domain: optional provenance with
a document-delete cascade. Browser-extension and Notion tables are not created
or updated. Existing unused metadata is left untouched.

Creates document_conversations with one app-core Cycle JSON record per document and a document-delete cascade. New schemas do not create per-feedback provider tables or Guided binding columns. Existing unused columns/tables are left untouched, with no legacy read path or data migration.

Fresh assessment and snapshot tables require explicit inference provider and
model values. No local-model defaults or provenance backfill is retained;
this change does not convert existing records.

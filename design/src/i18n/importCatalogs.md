# Article Import Copy

## What

English, German, French, and Spanish article-import labels, progress, and errors.
Entry actions say Import an article and the input is labeled Article link.

## Why

The importer follows the app locale and distinguishes import/storage failures
from inference context errors.

## How

The main catalog merges these keys. Icon-only controls use localized accessible
names and tooltips. Importing progress covers capture and extraction; failed
saves invite retry from the same browser. There is no review, Back, separate Save,
title editor, or unused loss-warning copy. Ordinary document-open failures retain
the existing sidebar-recovery message.

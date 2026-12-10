# Translation Catalogs

## What

Defines English, German, French, and Spanish interface copy.

User texts are called documents in creation, navigation, export, deletion,
guidance, and errors. New documents use an optional Document title and Create
document action. The empty workspace offers writing/pasting or article import;
branch naming uses a neutral Branch name placeholder.

## Why

All product-owned text needs one typed source for complete and consistent localization.

## How

Merges the four localized article-import catalogs alongside existing feature copy.

It uses English keys as the compile-time contract and provides matching locale objects for every supported language.
Each locale composes analysis/workspace copy from `analysisCatalogs.ts` and
branch deletion copy from `branchCatalogs.ts` and drag-ordering copy from
`orderingCatalogs.ts`;
the exported catalog and translation-key interfaces remain unchanged.
Conversation placeholders and waiting copy come from that same feature catalog;
there is no separate guided-placeholder key.
Editor bold, italic, underline, subtitle, bullet/numbered list, and text-formatting controls have
matching labels in all locales. Formatting uses static labels and pressed states.
The document outline name is localized in all four catalogs; blank title roots
reuse the existing title placeholder. Generic Top and hide/show labels are absent.

All locales use the short Model label. Reload, Automatic reasoning, and
explicit-choice placeholder translations are absent.
Account guidance and model/reasoning labels remain. Local installation, hardware,
idle, provider selection and local context-limit copy are absent in every locale.

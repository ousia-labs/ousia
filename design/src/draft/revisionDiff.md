# Revision Diff

## What

Computes readable added-text segments for a proposed paragraph.

## Why

Revision review should emphasize additions without showing removed words as crossed-out clutter.

## How

It finds shared text boundaries and returns unchanged and added segments for the
proposed display. Adjacent additions and intervening unchanged whitespace merge
into continuous phrase highlights without changing the proposed text.

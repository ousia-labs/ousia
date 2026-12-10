# Native Tool Runtime Tests

## What

Loopback tests of actual upstream computation and collaboration.

## Why

Advertising tools alone does not prove they execute in the embedded app-server.

## How

Uses synthetic account data, upstream GPT-6.2 Sol capabilities, and the real desktop Code Mode helper over gRPC. Checks JavaScript output, JSON analysis output, cold resume, child computation, final-answer routing, unavailable resource/file operations, unsupported client requests, and cancellation while parent and child cells run. `npm run test:inference` builds and stages the helper beside the Rust harness; no real accounts or paid inference are used.

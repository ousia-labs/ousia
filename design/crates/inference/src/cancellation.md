# Cancellation And Publication

## What

A shared cancellation signal, typed cancellation error, and atomic publication gate.

## Why

A cancelled operation must not publish results or leave a hidden provider turn running.

## How

Cancellation wakes current and future waiters. A mutex orders cancellation against publication; interrupted-turn errors remain available to the host for forced runtime shutdown.

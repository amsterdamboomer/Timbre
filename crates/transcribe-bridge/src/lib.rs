//! Transcribe bridge — implemented in Milestone 4.
//!
//! Will contain: Python sidecar lifecycle (spawn, health check, restart),
//! the versioned JSON-lines protocol (sidecar/PROTOCOL.md), progress event
//! forwarding, and cancellation via process-group teardown.

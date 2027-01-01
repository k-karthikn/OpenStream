# Title matching parity

The source-neutral matching port was checked against the local Python reference using
`rust-anything` in a temporary copy. The reference repository was left unchanged.

The recorded cases are in
`rust/crates/openstream-core/tests/fixtures/matching-cases.jsonl`. The Rust workspace
replays them in the `matching` integration test without Python.

The port passed the tool's diff and gate with 650 recorded cases and 487 held-out inputs
using seed 42. The recording covered 120 of 130 source lines and 81 of 95 condition
outcomes. The remaining outcomes have no parity evidence yet.

To repeat the full gate, copy the local reference matching module into a temporary
Python project, scaffold it with `rust-anything bridge`, record cases, and use the
Rust implementation from `rust/crates/openstream-core/src/matching.rs` as the port. Run the tool's build, diff,
shadow and gate steps against that temporary project.

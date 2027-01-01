# Evaluation contract — not measured results

The executable Python suite checks the actual SQLite migration, constraints, query compilation, scoped selector, backup and SQL-engine rollback. It is not an alternate implementation of the Rust Core and cannot close application/transport/native gates.

Rust tests are authored for evidence-free direct + independent JSON assertions, scoped refresh/withdrawal, policy/generation CAS, idempotency, inferred-publication rejection, empty-graph goals, no-model status, an explicitly fake answer adapter's structural contract, conditions, owner lease, read-only readers, cancellation, private assertion visibility and input/transport contracts. Parser regression tests are retained behind `code-adapter`. On 2026-10-09 all of them executed and passed on native macOS arm64 (36 default-feature, 36 headless, 384 all-feature library tests plus the integration tests), together with new end-to-end Core serve, loopback REST, desktop lease, conflict, valid-time, n-ary literal and zero-egress regressions. They have not run on the other three targets. A fake adapter test is not a real-model gold evaluation.

Before release, freeze held-out examples and thresholds for typed role/predicate precision, relation recall, namespace/identity safety, conditional/negative/planned/hypothetical semantics, conflicting and UNKNOWN context, relation-marker validity, actual answer entailment, malicious prompts, scope noninterference, multilingual query understanding (English/German first), and optional Turkish/Arabic. Do not use evidence availability as a success prerequisite.

Provider expansion requires empty-graph goals becoming useful through real approved providers, not merely more nodes. Measure need relevance, type mapping, qualified source coverage, partial-reconcile retention, per-slot before/after coverage, precision/recall, query disclosure, zero unauthorized writes/requests, rate/deadline/cancellation under concurrent transports, cache convergence, and revocation between discovery/capture/commit. No such scores are reported.

A native release needs actual native install/MCP/GUI/backup/restore/suspend/upgrade reports on all four target systems, plus latency/memory/DB/WAL measurements on agreed representative graph sizes. Source-only CI and cross-compilation are not substitutes. There are no invented benchmark tables or green native attestations in this archive.

## Measured: importing into a large store

On 2027-01-01, on an Apple Silicon Mac that other programs were using too, one import of 1,000 statements into a store with 200,000 assertions took **1.2 s** with the index of schema 2 and **25.0 s** without it (release build, one run each, the second import after the first). The two differ only by that index. This is no target and no qualification of a store of that size. Repeat it with `cargo test --release --lib a_large_store -- --ignored --nocapture`. `scripts/check_sqlite.py` checks on every run that the lookups by relation use the index.

## Measured: code symbols across an edit

On 2027-01-01 the code adapter's `tree-sitter-syntax-v1` and `tree-sitter-syntax-v2` read the same 2,658 files in all 21 languages it accepts: public sources of installed packages and toolchains, and one small hand-written file each for TypeScript, TSX, JSX, Dart and C#. Both found the same 35,965 definitions at the same places. 183 names differ, all of them definitions inside a function that v1 called members of the class around it.

Then each file was read again with one empty line added at its top. Of the 33,723 symbols that the adapter publishes from files it accepts, v1 kept the identity of **2** and v2 that of **33,723**. The comparison program and its file list are not in the repository. The tests of `src/acquisition/code/mod.rs` check both properties on small files.

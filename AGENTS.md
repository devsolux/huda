# Repository engineering rules

Read README and the supplied normative plan before editing. Preserve its architecture: one profile/Core/writer, relation-first truth, optional evidence, mandatory technical origin, one local model adapter, Query Core coverage ownership, one bounded acquisition controller, shared handlers and offline defaults. No agents, parallel graph stores or model-owned authority.

Use English for code/docs and the smallest coherent change. Follow the actual typed DTOs and schema. Never resurrect project-index wipes, startup scans, model auto-downloads, npm/plugin desktop substitutes or initialize-protocol fallback. Keep syntax parsing optional and isolated.

Treat inputs, captures and model output as untrusted. Do not relax authorization, evidence optionality, source scope/CAS, immutable history or disabled persisted inference to pass tests. Do not run real provider/model/Bridge/network/migration/destructive tests without explicit consent and disposable fixtures. Never modify a user database to make a test pass.

Qualification commands are in README and `scripts/qualify.sh`. Never invent lockfile, native, LLM or provider success. Review the committed `Cargo.lock` before locked checks and report exact failures/skips. Never call a build a qualified release without actual evidence from running it natively on each supported target.

Dependencies and runtimes: follow [the dependency and runtime standards](.agents/skills/dependency-and-runtime-standards/SKILL.md) whenever you touch a manifest, lockfile, toolchain or dependency. In short:
- Rust is pinned in `rust-toolchain.toml` (1.100.1), with `edition = "2024"` and `rust-version = "1.100"`.
- Exact `=` pins stay exact and move to the latest stable release. Other Cargo requirements are written `"X"`, `"0.Y"` or an exact `"0.0.Z"`.
- `[lints.cargo] unused_dependencies` stays on.
- Read the release notes of every breaking upgrade and migrate the code directly, with no shims.
- Never hardcode `target/` internals; ask `cargo metadata`.
- Python scripts are stdlib-only and need 3.13 or later (`.python-version`). If a `package.json` is ever added, use Node.js 24 or later with caret ranges.
- Verify with `make ci` and `make security`, and record the change in `CHANGELOG.md` and `docs/dependency-versions.md`.

Git workflow: `main` only, one commit per logical change. Never create, switch to or push another branch, worktree or pull-request branch; commit directly to `main` and push only `origin main`, and only when asked. Split unrelated work into separate commits and keep each commit complete. Never force-push, rebase, amend or reset published commits, or delete branches, tags, releases or release assets, without explicit consent. Keep unrelated uncommitted changes out of commits and never discard them.

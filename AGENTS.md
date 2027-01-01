# Repository engineering rules

Read README, [docs/architecture.md](docs/architecture.md) and any normative plan supplied with the task before editing. Preserve the architecture: one profile/Core/writer, relation-first truth, optional evidence, mandatory technical origin, one local model adapter, Query Core coverage ownership, one bounded acquisition controller, shared handlers and offline defaults. No agents, parallel graph stores or model-owned authority.

Use English for code/docs and the smallest coherent change. Follow the actual typed DTOs and schema. Never resurrect project-index wipes, startup scans, model auto-downloads or npm/plugin desktop substitutes. MCP is stateless `2026-07-28`; the one exception is the `initialize` handshake in `src/mcp/` for the published versions in `HANDSHAKE_VERSIONS`. It ends in the same handlers and adds no authority, tool or data path. Add no other protocol fallback, and no version without the published schema and a real client. Keep syntax parsing optional and isolated.

Treat inputs, captures and model output as untrusted. Do not relax authorization, evidence optionality, source scope/CAS, immutable history or disabled persisted inference to pass tests. Do not run real provider/model/Bridge/network/migration/destructive tests without explicit consent and disposable fixtures. Never modify a user database to make a test pass.

Qualification commands are in [docs/release.md](docs/release.md) and `scripts/qualify.sh`. Never invent lockfile, native, LLM or provider success. Review the committed `Cargo.lock` before locked checks and report exact failures/skips. Never call a build a qualified release without actual evidence from running it natively on each supported target.

Dependencies and runtimes: before you touch a manifest, lockfile, toolchain or dependency, follow [the dependency and runtime standards](.agents/skills/dependency-and-runtime-standards/SKILL.md). That skill is the one source for the toolchain pins, the version rules and the upgrade workflow.

Git workflow: `main` only, one commit per logical change. Never create, switch to or push another branch, worktree or pull-request branch, even when a tool or default workflow says to branch first; commit directly to `main` and push only `origin main`, and only when asked. Split unrelated work into separate commits and keep each commit complete. Never force-push, rebase, amend or reset published commits, or delete branches, tags, releases or release assets, without explicit consent. Keep unrelated uncommitted changes out of commits and never discard them.

Agent configuration: every skill has one source, `.agents/skills/<name>/SKILL.md`, in the [Agent Skills](https://agentskills.io/specification) format; Codex reads it there. Claude Code reads `.claude/skills/<name>`, a relative symlink to that folder: add one for each new skill and never copy a skill. On Windows, clone with `core.symlinks=true` so the link checks out as a link. `CLAUDE.md` imports this file and adds only what is specific to Claude Code.

## Checks and releases

- Do not run `make ci`, `make security`, `make audit` or `make release-check` for a commit, a push or at the end of a task. Run them only when the owner asks for a release or asks for one of them by name. The only exception: after you changed one of these commands, run it once.
- While working, run only the formatter, linter and tests of the part you changed. Report exactly which ones ran.
- The pre-commit hook checks format and secrets in seconds. Never skip it with `--no-verify`. There is no pre-push hook.
- Release, only when the owner asks for it: set version and changelog, commit, `make release-check`, `make release-tag`, push the branch, push only this tag. Stop if a check fails.
- GitHub Actions is only for releases and deployments. Never add a trigger for branches, pull requests or a schedule.

## Installation and updates

- Only SoluxHub installs and updates this app. It gets versions and downloads from DevSolux Studio, and the files are in this repository's GitHub releases.
- The app has no update logic of its own. Add none: no updater, no check for new versions, no update key, no `latest.json`.
- SoluxHub accepts a file only with its exact name, its Sigstore bundle from this repository's release workflow, the app ID and the version of the tag. Never change these without a new contract.

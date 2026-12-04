# Claude Code instructions

Follow [AGENTS.md](AGENTS.md); it holds the repository engineering rules. Before you change a
manifest, lockfile, toolchain or dependency, read
[the dependency and runtime standards](.agents/skills/dependency-and-runtime-standards/SKILL.md).

## Git workflow: `main` only, one commit per logical change

- Work only on `main`. Never create, switch to or push any other branch, worktree or
  pull-request branch, even when a tool or default workflow says to branch first.
- Commit directly to `main`, and commit or push (`git push origin main`) only when asked.
- Make one commit per logical change: split unrelated work into separate commits and keep each
  commit complete.
- Never force-push, rebase, amend or reset published commits, and never delete branches, tags,
  releases or release assets without explicit consent.
- Keep unrelated uncommitted changes out of commits and never discard them.
- Run CI locally (`make ci`, `make security`); GitHub Actions runs only the release workflow.
  Dispatch it only on `main` (`make github-workflow`, or `gh workflow run release.yml --ref main`).

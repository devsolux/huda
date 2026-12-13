@AGENTS.md

## Claude Code

- Stay in this checkout on `main`. Don't use worktree isolation (`claude --worktree`, or
  `isolation: "worktree"` for a subagent or session): it creates a branch, which the Git workflow
  above forbids.
- Project skills load from `.claude/skills/`, where each entry links into `.agents/skills/`.
  Edit a skill at its `.agents/skills/` path, not through the link.

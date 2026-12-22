# Huda · the local CI, security checks and git hooks, and the git and GitHub helpers
# (AGENTS.md, Git workflow; README, Continuous integration).
#
# CI runs here, not on GitHub: the only workflow is the release (.github/workflows/release.yml).
# `main` is the only branch, here and on GitHub. These targets never force push, never rewrite
# history and never skip a hook. Works with the GNU Make 3.81 that macOS ships.
#
#   make help
#   make hooks                   # once per clone: the pre-commit and pre-push hooks
#   make ci security
#   make github-push GITHUB_COMMIT_MSG='<type>: <what changed>'

SHELL := /bin/bash
.DEFAULT_GOAL := help
# Make 3.81 has no .SHELLFLAGS: recipes of more than one command start with this instead.
STRICT := set -euo pipefail

GITHUB_ORG  ?= devsolux
GITHUB_REPO ?= huda
GITHUB_FULL ?= $(GITHUB_ORG)/$(GITHUB_REPO)
# Used by github-remote-ssh, when origin is added by hand instead of by `gh repo create`.
GIT_REMOTE_SSH ?= git@github.com:$(GITHUB_FULL).git

# Commit subject for github-push: `<type>: <what changed>` or `<type>(<area>): <what changed>`,
# as in the history (fix, feat, test, docs, build, ci, release; `fix(ipc): ...`).
GITHUB_COMMIT_MSG ?=
export GITHUB_COMMIT_MSG

CARGO  ?= cargo
# The Python of .python-version (the release uses it) when installed, else python3. `make ci`
# refuses one older than 3.13.
PYTHON_VERSION := $(shell cut -d. -f1-2 .python-version 2>/dev/null)
PYTHON ?= $(or $(shell command -v python$(PYTHON_VERSION) 2>/dev/null),python3)
# Empty builds for the host. ./dev.sh passes aarch64-apple-darwin, so its output and the
# checks share target/<triple>/.
CARGO_TARGET ?=
TARGET_FLAG := $(if $(CARGO_TARGET),--target $(CARGO_TARGET))

# What `make ci` passed on: the worktree as a git tree, every file `git add -A` would take. The
# pre-push hook does not check a tree again that `make ci` already passed on. Use the tree as
# `$$( $(WORKTREE_TREE) )`: without the spaces, bash reads `$((` as arithmetic.
CI_STAMP := target/ci-passed-tree
WORKTREE_TREE = ( I=$$(mktemp) && trap 'rm -f "$$I"' EXIT && cp "$$(git rev-parse --git-path index)" "$$I" \
	&& GIT_INDEX_FILE="$$I" git add -A && GIT_INDEX_FILE="$$I" git write-tree )

# The scheduled `make audit` (scripts/audit_schedule.sh): every day at this hour, with launchd.
AUDIT_HOUR ?= 9

# Actions outside GitHub's own that the workflows use. github-allow-action allows these and
# nothing else; scripts/test_desktop_assets.py holds the same list for the workflow files.
ALLOWED_ACTIONS := sigstore/cosign-installer@*

# The only stored secrets a workflow may read: the operating-system signing credentials of the
# release's package job, kept in the `signing` environment (github-signing-env). Empty ones fall
# back to Sigstore alone. scripts/package_desktop.py and scripts/test_desktop_assets.py hold the
# same names.
SIGNING_SECRETS := APPLE_CERTIFICATE APPLE_CERTIFICATE_PASSWORD APPLE_SIGNING_IDENTITY \
	APPLE_API_PRIVATE_KEY APPLE_API_KEY_ID APPLE_API_ISSUER APPLE_ID APPLE_APP_SPECIFIC_PASSWORD \
	APPLE_TEAM_ID WINDOWS_CERTIFICATE WINDOWS_CERTIFICATE_PASSWORD

# Written into the body of every commit github-push makes. Keep in step with ci and security.
CHECKS_PASSED := ci (lock, native toolchain, workflows, fmt, clippy, check_sqlite, test_desktop_assets, test in three feature sets, secret files), security (gitleaks, cargo audit, trivy, actionlint, zizmor)
RUN_CHECKS = if ! $(MAKE) --no-print-directory ci security; then echo "error: the checks failed; nothing was committed or pushed"; exit 1; fi

# Files that hold secrets by their name. Never staged by github-push (.gitignore lists them too).
SECRET_FILES := '.env' '.env.*' '*.pem' '*.key' '*.p8' '*.p12' '*.pfx' '*.keystore' '*.jks' ':!.env.example'

.PHONY: help ci check lint source-checks test check-workflows check-secret-files security secrets audit \
	lint-workflows hooks ci-push act audit-schedule audit-unschedule git-check github-check \
	github-auth git-init git-main require-repo require-main require-origin github-initial-commit \
	github-repo-create github-remote-ssh github-verify github-pull github-push github-bootstrap \
	github-allow-action github-signing-env github-release-env github-workflow

help: ## Show the targets
	@awk 'BEGIN { FS = ":.*## " } /^[a-zA-Z0-9_-]+:.*## / { printf "  %-24s %s\n", $$1, $$2 }' $(MAKEFILE_LIST)

# The checks the release workflow runs on each of the four targets, here on this machine's own:
# the lock, the pinned native toolchain and a Python of at least 3.13, `make check`, no tracked
# secret file, and a tree the checks left as they found it. The pre-push hook runs it. A rustc
# first on PATH that is not rust-toolchain.toml's (a Homebrew one, say) is refused, not used.
ci: ## Local CI: lock, pinned native toolchain, lint, tests, secret files, tree left unchanged
	@$(STRICT); \
	BEFORE=$$( $(WORKTREE_TREE) ); \
	rm -f $(CI_STAMP); \
	PINNED=$$(sed -n 's/^channel[[:space:]]*=[[:space:]]*"\(.*\)"[[:space:]]*$$/\1/p' rust-toolchain.toml); \
	RELEASE=$$($${RUSTC:-rustc} -vV | sed -n 's/^release: //p'); \
	if [ -z "$$PINNED" ] || [ "$$RELEASE" != "$$PINNED" ]; then \
		echo "error: rustc $$RELEASE is not the pinned $$PINNED (rust-toolchain.toml); put rustup's toolchain first on PATH, or use ./dev.sh"; \
		exit 1; \
	fi; \
	$(PYTHON) -c 'import sys; sys.exit(sys.version_info < (3, 13))' || { \
		echo "error: $(PYTHON) is older than Python 3.13; install the one in .python-version"; exit 1; }; \
	$(CARGO) fetch --locked; \
	PYTHONDONTWRITEBYTECODE=1 $(PYTHON) scripts/check_native_host.py "$(if $(CARGO_TARGET),$(CARGO_TARGET),$$(rustc -vV | sed -n 's/^host: //p'))"; \
	$(MAKE) --no-print-directory check check-secret-files; \
	if command -v desktop-file-validate >/dev/null 2>&1; then \
		desktop-file-validate packaging/linux/com.devsolux.huda.desktop; \
	else \
		echo "skipped: desktop-file-validate is not installed; the release checks the desktop entry on Linux"; \
	fi; \
	AFTER=$$( $(WORKTREE_TREE) ); \
	if [ "$$BEFORE" != "$$AFTER" ]; then \
		echo "error: the worktree changed while the checks ran (a check wrote a file, or a file was edited):"; \
		git status --short; exit 1; \
	fi; \
	mkdir -p target; echo "$$BEFORE" > $(CI_STAMP); \
	echo "make ci passed on tree $$BEFORE"

check: lint test ## Lint and the tests: the core of `make ci`

# `--locked`: a check never rewrites Cargo.lock.
lint: check-workflows source-checks ## Workflows, formatting, strict Clippy, source and SQLite checks
	$(CARGO) fmt --all -- --check
	$(CARGO) clippy --locked $(TARGET_FLAG) --all-targets --all-features -- -D warnings

# Stdlib only and seconds long; the pre-commit hook runs them too.
source-checks: ## The SQL-engine, icon, packaging and workflow checks of scripts/
	PYTHONDONTWRITEBYTECODE=1 $(PYTHON) scripts/check_sqlite.py
	PYTHONDONTWRITEBYTECODE=1 $(PYTHON) scripts/test_desktop_assets.py

test: ## Default, headless and all-feature Rust tests
	$(CARGO) test --locked $(TARGET_FLAG)
	$(CARGO) test --locked $(TARGET_FLAG) --no-default-features
	$(CARGO) test --locked $(TARGET_FLAG) --all-features

# A workflow reads no stored secret but the signing credentials of SIGNING_SECRETS, each by its
# name: never `secrets[...]`, `toJSON(secrets)` or `secrets: inherit`, and the setup action none.
# test_desktop_assets.py checks that only the release's package steps read them. Every action is
# pinned to a full commit.
check-workflows: ## Workflows read only the signing secrets and pin every action to a commit
	@$(STRICT); \
	FILES=$$(find .github/workflows .github/actions -type f \( -name '*.yml' -o -name '*.yaml' \) 2>/dev/null || true); \
	if [ -z "$$FILES" ]; then echo "error: no workflow found in .github/workflows"; exit 1; fi; \
	CODE=$$(sed -E 's/(^|[[:space:]])#.*$$//' $$FILES); \
	if grep -nE 'secrets([^.[:alnum:]_]|$$)' <<<"$$CODE"; then \
		echo "error: a workflow reads secrets other than one by its name"; exit 1; \
	fi; \
	for NAME in $$(grep -oE 'secrets\.[[:alnum:]_]+' <<<"$$CODE" | sed 's/^secrets\.//' | sort -u); do \
		case " $(strip $(SIGNING_SECRETS)) " in \
			*" $$NAME "*) ;; \
			*) echo "error: a workflow reads the stored secret $$NAME; only SIGNING_SECRETS are allowed"; exit 1;; \
		esac; \
	done; \
	if grep -rnE 'secrets\.' .github/actions; then \
		echo "error: the setup action reads a stored secret"; exit 1; \
	fi; \
	if grep -nE '^[[:space:]]*(- )?uses:' $$FILES | grep -vE 'uses: *(\./|[^@[:space:]]+@[0-9a-f]{40}([[:space:]]|$$))'; then \
		echo "error: pin every action to a full commit (uses: owner/name@<40 hex> # vX.Y.Z)"; exit 1; \
	fi; \
	echo "workflows: only the signing secrets, every action pinned"

check-secret-files: ## No file that holds a secret by its name is tracked or staged
	@FILES=$$(git ls-files -- $(SECRET_FILES)); \
	if [ -n "$$FILES" ]; then \
		echo "error: files that hold secrets are tracked or staged:"; echo "$$FILES" | sed 's/^/  /'; exit 1; \
	fi; \
	echo "secret files: none tracked"

# Secret scanning, known vulnerabilities and workflow linting, all on this machine. The pre-push
# hook runs it; `make -k security` reports every failing part instead of stopping at the first.
security: secrets audit lint-workflows ## gitleaks over the history, make audit, actionlint and zizmor

secrets: ## gitleaks over the whole git history
	@command -v gitleaks >/dev/null 2>&1 || { echo "error: gitleaks is required (brew install gitleaks)"; exit 1; }
	gitleaks git --redact --no-banner --verbose .

# RustSec through cargo-audit is the authority for Rust advisories, and trivy is a second database.
# Both fail on a known vulnerability; cargo-audit's unmaintained and yanked warnings are printed.
audit: ## Known vulnerabilities in Cargo.lock: cargo audit (RustSec) and trivy
	@$(CARGO) audit --version >/dev/null 2>&1 || { echo "error: cargo-audit is required (cargo install cargo-audit --locked)"; exit 1; }
	@command -v trivy >/dev/null 2>&1 || { echo "error: trivy is required (brew install trivy)"; exit 1; }
	$(CARGO) audit
	trivy fs --quiet --scanners vuln --skip-dirs target --skip-dirs dist --exit-code 1 .

# zizmor reads .github/zizmor.yml. Its online audits run when GH_TOKEN is set.
lint-workflows: ## actionlint and zizmor on the release workflow and the setup action
	@command -v actionlint >/dev/null 2>&1 || { echo "error: actionlint is required (brew install actionlint)"; exit 1; }
	@command -v zizmor >/dev/null 2>&1 || { echo "error: zizmor is required (brew install zizmor)"; exit 1; }
	actionlint
	zizmor --no-progress $(if $(GH_TOKEN),,--offline) .github

# .pre-commit-config.yaml: fast checks and gitleaks on each commit, `make ci-push` and
# `make security` on each push. Never bypassed with --no-verify.
hooks: require-repo ## Install the git hooks: pre-commit (fast checks, gitleaks) and pre-push (ci, security)
	@command -v pre-commit >/dev/null 2>&1 || { echo "error: pre-commit is required (brew install pre-commit)"; exit 1; }
	pre-commit install

# The pre-push hook. The commit pushed must pass `make ci`. A tree it already passed on (as after
# `make github-push`) is not checked again; otherwise the worktree must be the pushed commit, so
# the checks see what is pushed.
ci-push: require-repo
	@$(STRICT); \
	REF="$${PRE_COMMIT_TO_REF:-HEAD}"; \
	TREE=$$(git rev-parse "$$REF^{tree}"); \
	if [ -f $(CI_STAMP) ] && [ "$$(cat $(CI_STAMP))" = "$$TREE" ]; then \
		echo "make ci already passed on this tree ($$TREE)"; exit 0; \
	fi; \
	if [ "$$(git rev-parse "$$REF^{commit}")" != "$$(git rev-parse HEAD)" ] || [ "$$( $(WORKTREE_TREE) )" != "$$TREE" ]; then \
		echo "error: the worktree is not the commit being pushed ($$REF). Commit or stash the changes, or check out that commit, and push again."; \
		exit 1; \
	fi; \
	$(MAKE) --no-print-directory ci

# The release workflow's preflight job in Docker as linux/amd64, as on GitHub's runner, on the
# worktree as it is. The other jobs need macOS and Windows runners or GitHub's OIDC token and run
# only on GitHub. The runner is Docker's official Node image (git, GNU make, Python 3, Node);
# uploaded artifacts go to target/act-artifacts. With Docker Desktop on macOS, act's artifact
# server cannot be reached from the container, so the job's last step (upload-artifact) fails
# there; the steps before it are the check. `--rm` removes the job's container after a failure.
ACT_IMAGE ?= node:24-trixie
act: ## Run the release preflight job locally with act (Docker, linux/amd64)
	@command -v act >/dev/null 2>&1 || { echo "error: act is required (brew install act)"; exit 1; }
	@docker info >/dev/null 2>&1 || { echo "error: Docker is not running"; exit 1; }
	act workflow_dispatch -W .github/workflows/release.yml -j preflight \
		--container-architecture linux/amd64 -P ubuntu-24.04=$(ACT_IMAGE) \
		--artifact-server-path target/act-artifacts --rm

# A scheduled audit runs here, never as a scheduled workflow: launchd runs `make audit` daily and
# posts a notification when it fails. Logs: ~/Library/Logs/huda-audit.log.
audit-schedule: ## Run make audit daily with launchd (AUDIT_HOUR=9); a failure posts a notification
	@scripts/audit_schedule.sh install "$(AUDIT_HOUR)"

audit-unschedule: ## Remove the daily make audit from launchd
	@scripts/audit_schedule.sh uninstall

git-check:
	@command -v git >/dev/null 2>&1 || { echo "error: git is required"; exit 1; }

github-check: git-check
	@command -v gh >/dev/null 2>&1 || { echo "error: GitHub CLI (gh) is required: https://cli.github.com"; exit 1; }

require-repo: git-check
	@git rev-parse --git-dir >/dev/null 2>&1 || { echo "error: not a git repository (run: make git-init)"; exit 1; }
	@# A lock is either a running git command or what an interrupted one left behind. Only a
	@# person can tell which, so nothing is removed here.
	@if test -f "$$(git rev-parse --git-dir)/index.lock"; then \
		echo "error: $$(git rev-parse --git-dir)/index.lock exists. Wait for the other git command, or remove the file if none is running."; \
		exit 1; \
	fi

require-main: require-repo
	@BRANCH=$$(git symbolic-ref --quiet --short HEAD 2>/dev/null || true); \
	if [ "$$BRANCH" != "main" ]; then \
		echo "error: main is the only branch; refusing on '$${BRANCH:-detached HEAD}'"; \
		exit 1; \
	fi

require-origin: require-repo
	@git remote get-url origin >/dev/null 2>&1 || { echo "error: no origin remote (run: make github-repo-create or make github-remote-ssh)"; exit 1; }

github-auth: github-check ## Sign the GitHub CLI in (interactive, once per machine)
	gh auth login

git-init: git-check ## Create the repository with main as its branch, if there is none
	@if git rev-parse --git-dir >/dev/null 2>&1; then \
		echo "Git repository already initialized."; \
	else \
		git init -b main; \
	fi

git-main: require-repo ## Make sure the current branch is main (renames only a repository without commits)
	@BRANCH=$$(git symbolic-ref --quiet --short HEAD 2>/dev/null || true); \
	if [ "$$BRANCH" = "main" ]; then \
		echo "Already on main."; \
	elif ! git rev-parse --verify --quiet HEAD >/dev/null; then \
		git symbolic-ref HEAD refs/heads/main; \
		echo "Branch set to main (no commits yet)."; \
	else \
		echo "error: on '$${BRANCH:-detached HEAD}', and the repository has commits. Bring the work to main with a fast-forward or a merge; a branch is not renamed over main."; \
		exit 1; \
	fi

github-initial-commit: require-main ## First commit, only when there is no history yet
	@if git rev-parse --verify --quiet HEAD >/dev/null; then \
		echo "Repository already has commits; skipping the initial commit."; \
	else \
		$(STRICT); \
		git add -A; \
		if git diff --cached --quiet; then \
			echo "error: nothing to commit"; exit 1; \
		fi; \
		git commit -m "build: initial commit"; \
	fi

github-repo-create: github-check require-main ## Create the private repository on GitHub and push main
	@if git remote get-url origin >/dev/null 2>&1; then \
		echo "Remote origin already exists:"; \
		git remote -v; \
		echo "Skipping gh repo create. Run: make github-push"; \
	else \
		gh repo create "$(GITHUB_FULL)" --private --source=. --remote=origin --push; \
	fi

github-remote-ssh: require-repo ## Add origin over SSH by hand (only if origin is missing)
	@if git remote get-url origin >/dev/null 2>&1; then \
		echo "error: origin is already set:"; git remote -v; exit 1; \
	fi
	git remote add origin "$(GIT_REMOTE_SSH)"
	@echo "Added origin $(GIT_REMOTE_SSH). Next: make github-push"

github-verify: require-repo ## Show remotes and branches; fail if any branch but main exists
	@echo "=== remotes ==="; git remote -v
	@if git remote get-url origin >/dev/null 2>&1; then git fetch --prune origin; fi
	@echo "=== branches ==="; git branch -a
	@EXTRA=$$(git for-each-ref --format='%(refname:short)' refs/heads refs/remotes \
		| grep -v -e '^main$$' -e '^origin/main$$' -e '^origin/HEAD$$' -e '^origin$$' || true); \
	WORKTREES=$$(git worktree list --porcelain | grep -c '^worktree ' || true); \
	if [ -n "$$EXTRA" ]; then \
		echo "error: main is the only branch, but these exist:"; echo "$$EXTRA" | sed 's/^/  /'; \
		exit 1; \
	fi; \
	if [ "$$WORKTREES" -gt 1 ]; then \
		echo "error: extra worktrees exist (git worktree list); main is worked on in one checkout"; \
		exit 1; \
	fi
	@echo "main is the only branch."

# Brings origin/main into the local main.
# - Same commit, or local commits ahead: nothing to do.
# - GitHub is ahead: fast-forward.
# - Both have commits the other lacks: a normal merge. Never a rebase, never a reset.
# - The worktree must be clean before anything is changed.
github-pull: require-main require-origin ## Bring origin/main into main (fast-forward, else a normal merge)
	@$(STRICT); \
	FOUND=0; git ls-remote --exit-code --heads origin main >/dev/null || FOUND=$$?; \
	if [ "$$FOUND" = 2 ]; then echo "origin has no main yet; nothing to pull."; exit 0; fi; \
	if [ "$$FOUND" != 0 ]; then echo "error: origin cannot be read; nothing was pulled."; exit 1; fi; \
	git fetch origin main; \
	LOCAL=$$(git rev-parse --verify --quiet HEAD || true); \
	REMOTE=$$(git rev-parse --verify --quiet refs/remotes/origin/main || true); \
	if [ -z "$$REMOTE" ]; then \
		echo "origin has no main yet; nothing to pull."; \
	elif [ "$$LOCAL" = "$$REMOTE" ]; then \
		echo "Already up to date ($$LOCAL)."; \
	elif [ -n "$$LOCAL" ] && git merge-base --is-ancestor "$$REMOTE" "$$LOCAL"; then \
		echo "main already contains origin/main; nothing to pull."; \
	elif [ -n "$$(git status --porcelain)" ]; then \
		echo "error: origin/main has new commits, but the worktree is not clean. Commit first (make github-push does both)."; \
		exit 1; \
	elif [ -z "$$LOCAL" ] || git merge-base --is-ancestor "$$LOCAL" "$$REMOTE"; then \
		git merge --ff-only refs/remotes/origin/main; \
		echo "Fast-forwarded main to $$REMOTE."; \
	else \
		git merge --no-edit refs/remotes/origin/main; \
		echo "Merged origin/main into main. Run the checks before pushing."; \
	fi

# Runs `make ci` and `make security`, commits everything that changed as ONE commit, and pushes
# main. For work that is more than one logical change, commit each part by hand first; this then
# only pushes.
# - Refuses on any branch but main, and without a `<type>: <what changed>` message when there
#   is something to commit.
# - Refuses files that hold secrets by their name, and scans what is staged with gitleaks.
# - Hooks run. Nothing is skipped; the pre-push hook finds the tree `make ci` passed on here and
#   does not run the tests a second time.
# - A rejected push is integrated with a fast-forward or a normal merge, checked again and
#   pushed again. It is never forced.
github-push: github-check require-main require-origin ## Check, commit and push main: GITHUB_COMMIT_MSG='<type>: <what changed>'
	@if [ -n "$$(git status --porcelain)" ]; then \
		PATTERN='^[a-z][a-z0-9]*(\([a-z0-9/_-]+\))?: [^[:space:]].*$$'; \
		if ! [[ "$$GITHUB_COMMIT_MSG" =~ $$PATTERN ]]; then \
			echo "error: there are changes to commit. Usage: make github-push GITHUB_COMMIT_MSG='<type>: <what changed>'"; \
			exit 1; \
		fi; \
		command -v gitleaks >/dev/null 2>&1 || { echo "error: gitleaks is required to commit (https://github.com/gitleaks/gitleaks)"; exit 1; }; \
	fi
	@$(STRICT); $(RUN_CHECKS)
	@$(STRICT); \
	if [ -n "$$(git status --porcelain)" ]; then \
		git add -A; \
		SECRETS=$$(git diff --cached --name-only -- $(SECRET_FILES)); \
		if [ -n "$$SECRETS" ]; then \
			git reset --quiet; \
			echo "error: refusing to commit files that hold secrets:"; echo "$$SECRETS" | sed 's/^/  /'; \
			exit 1; \
		fi; \
		if ! gitleaks git --pre-commit --staged --redact --no-banner; then \
			git reset --quiet; \
			echo "error: gitleaks found a secret in the staged changes; nothing was committed"; \
			exit 1; \
		fi; \
		git commit -m "$$GITHUB_COMMIT_MSG" -m "Checks passed: $(CHECKS_PASSED)"; \
	else \
		echo "Nothing to commit."; \
	fi
	@$(STRICT); \
	if git push -u origin main; then \
		exit 0; \
	fi; \
	echo "Push rejected. Integrating origin/main (fast-forward or a normal merge)."; \
	git fetch origin main; \
	if git merge-base --is-ancestor HEAD refs/remotes/origin/main; then \
		git merge --ff-only refs/remotes/origin/main; \
	else \
		git merge --no-edit refs/remotes/origin/main; \
	fi; \
	$(RUN_CHECKS); \
	git push -u origin main

# Sequential on purpose (safe with make -j): init, main, first commit, create on GitHub, verify.
github-bootstrap: ## New machine or new repository: init, first commit, create on GitHub, verify
	@$(MAKE) github-check
	@$(MAKE) git-init
	@$(MAKE) git-main
	@$(MAKE) github-initial-commit
	@$(MAKE) github-repo-create
	@$(MAKE) github-verify

# Repository settings the workflows rely on, set once per repository (needs admin rights):
# - Actions may run, but only GitHub's own actions and the ones in ALLOWED_ACTIONS.
# - The job token is read-only unless a job asks for more, and Actions cannot approve pull
#   requests. Only the publish job of release.yml asks for `contents: write`.
github-allow-action: github-check ## Repo settings: allow only the actions the workflows use, read-only job token
	@$(STRICT); \
	set -f; PATTERNS=(); \
	for ACTION in $(ALLOWED_ACTIONS); do PATTERNS+=(-f "patterns_allowed[]=$$ACTION"); done; \
	gh api -X PUT "repos/$(GITHUB_FULL)/actions/permissions" -F enabled=true -f allowed_actions=selected; \
	gh api -X PUT "repos/$(GITHUB_FULL)/actions/permissions/selected-actions" \
		-F github_owned_allowed=true -F verified_allowed=false "$${PATTERNS[@]}"; \
	gh api -X PUT "repos/$(GITHUB_FULL)/actions/permissions/workflow" \
		-f default_workflow_permissions=read -F can_approve_pull_request_reviews=false; \
	echo "Actions on $(GITHUB_FULL): GitHub's own and $(ALLOWED_ACTIONS); read-only job token."

# The `signing` environment holds the operating-system signing credentials of the release's
# package job (docs/desktop-build.md, Operating-system signing). Only `main` and tags `v*` may
# deploy to it, so a run from any other branch or tag gets none of its secrets. A person sets
# the secrets (gh secret set <NAME> --env signing); a platform whose secrets are all unset falls
# back to Sigstore alone. Creates the environment or adds the missing rules; never removes one.
github-signing-env: github-check ## Repo settings: the `signing` environment, deployable only from main and tags v*
	@$(STRICT); \
	gh api -X PUT "repos/$(GITHUB_FULL)/environments/signing" \
		-F 'deployment_branch_policy[protected_branches]=false' \
		-F 'deployment_branch_policy[custom_branch_policies]=true' >/dev/null; \
	EXISTING=$$(gh api "repos/$(GITHUB_FULL)/environments/signing/deployment-branch-policies" \
		--jq '.branch_policies[] | .type + ":" + .name'); \
	for POLICY in 'branch:main' 'tag:v*'; do \
		if ! grep -qxF "$$POLICY" <<<"$$EXISTING"; then \
			gh api -X POST "repos/$(GITHUB_FULL)/environments/signing/deployment-branch-policies" \
				-f "type=$${POLICY%%:*}" -f "name=$${POLICY#*:}" >/dev/null; \
		fi; \
	done; \
	echo "Environment signing on $(GITHUB_FULL): deployable only from main and tags v*."; \
	echo "Its secrets: $(strip $(SIGNING_SECRETS))"; \
	echo "Set one with: gh secret set <NAME> --env signing --repo $(GITHUB_FULL)"

# The `release` environment guards the publish job of release.yml: only tags `v*` may deploy to
# it, and RELEASE_REVIEWER (by default the account gh is signed in with) must approve each
# release. Self-review stays allowed, because whoever pushes the tag is usually the only
# reviewer. Without this, the first tagged run creates the environment with no rule at all and
# publishes unapproved. Keeps existing reviewers and the wait timer; adds the missing ones.
RELEASE_REVIEWER ?=

github-release-env: github-check ## Repo settings: the `release` environment, tags v* only, a person approves each release
	@$(STRICT); \
	command -v jq >/dev/null 2>&1 || { echo "error: jq is required: https://jqlang.org"; exit 1; }; \
	REVIEWER='$(RELEASE_REVIEWER)'; \
	if [ -z "$$REVIEWER" ]; then REVIEWER=$$(gh api user --jq .login); fi; \
	REVIEWER_ID=$$(gh api "users/$$REVIEWER" --jq .id); \
	CURRENT=$$(gh api "repos/$(GITHUB_FULL)/environments" --jq '.environments[] | select(.name == "release")'); \
	[ -n "$$CURRENT" ] || CURRENT='{}'; \
	jq -n --argjson c "$$CURRENT" --argjson id "$$REVIEWER_ID" \
		'{wait_timer: ([$$c.protection_rules[]? | select(.type == "wait_timer") | .wait_timer][0] // 0), prevent_self_review: false, reviewers: ([$$c.protection_rules[]? | select(.type == "required_reviewers") | .reviewers[] | {type, id: .reviewer.id}] + [{type: "User", id: $$id}] | unique), deployment_branch_policy: {protected_branches: false, custom_branch_policies: true}}' \
		| gh api -X PUT "repos/$(GITHUB_FULL)/environments/release" --input - >/dev/null; \
	EXISTING=$$(gh api "repos/$(GITHUB_FULL)/environments/release/deployment-branch-policies" \
		--jq '.branch_policies[] | .type + ":" + .name'); \
	if ! grep -qxF 'tag:v*' <<<"$$EXISTING"; then \
		gh api -X POST "repos/$(GITHUB_FULL)/environments/release/deployment-branch-policies" \
			-f type=tag -f 'name=v*' >/dev/null; \
	fi; \
	echo "Environment release on $(GITHUB_FULL): only tags v* deploy to it, and $$REVIEWER approves each release."

# The release workflow started by hand is a dry run: it checks, builds, packages and signs the
# four targets and publishes nothing (only a pushed tag v<version> publishes). It uses GitHub
# Actions minutes, so start it before a release, not for every change; `make ci` is the check of
# a change. It checks the commit that is on GitHub's main, so this refuses until main is pushed.
github-workflow: github-check require-main require-origin ## Release dry run on GitHub for main: checks, builds and signs four targets
	@$(STRICT); \
	git fetch --quiet origin main; \
	if [ "$$(git rev-parse HEAD)" != "$$(git rev-parse refs/remotes/origin/main)" ]; then \
		echo "error: main and origin/main differ; the workflow would not check this commit. Run: make github-push"; \
		exit 1; \
	fi; \
	gh workflow run release.yml --repo "$(GITHUB_FULL)" --ref main; \
	echo "Started the release dry run. Watch it with: gh run watch --repo $(GITHUB_FULL)"

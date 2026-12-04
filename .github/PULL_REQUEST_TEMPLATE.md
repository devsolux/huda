## Summary

<!-- What changes and why. Link the issue if there is one. -->

## Verification

GitHub Actions runs only for a `v*` release and its dry run, so run the checks locally
(`make ci` and `make security`, which the pre-push hook of `make hooks` runs) and paste the real
results.

- [ ] `make ci` (or the parts below)
- [ ] `make security`: gitleaks, `cargo audit`, trivy, actionlint and zizmor
- [ ] `cargo fmt --all -- --check`
- [ ] `cargo clippy --locked --all-targets --all-features -- -D warnings`
- [ ] `cargo test --locked`, `--no-default-features` and `--all-features`
- [ ] `python3 scripts/check_sqlite.py` and `python3 scripts/test_desktop_assets.py`
- [ ] Platforms actually exercised: <!-- e.g. aarch64-apple-darwin -->

## Invariants (see AGENTS.md)

- [ ] No relaxed authorization, evidence optionality, source scope/CAS, immutable history or
      disabled persisted inference
- [ ] No startup scans, model auto-downloads, index wipes or new network/provider calls by default
- [ ] No real provider/model/Bridge/network/migration tests run without consent and
      disposable fixtures; no user database modified
- [ ] Failures and skipped checks are reported as such, not claimed as passing

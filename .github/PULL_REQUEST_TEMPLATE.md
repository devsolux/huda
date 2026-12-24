## Summary

<!-- What changes and why. Link the issue if there is one. -->

## Verification

GitHub Actions runs only for a release. Run the checks of the part you changed and paste the real
results; the full checks run once before a release.

- [ ] The pre-commit hook of `make hooks` passed
- [ ] `cargo fmt --all -- --check`
- [ ] `cargo clippy --locked --all-targets --all-features -- -D warnings`
- [ ] `cargo test --locked` for the changed part: <!-- which tests, which features -->
- [ ] `make source-checks`, for a change in `scripts/`, `packaging/`, `assets/` or the workflow
- [ ] Platforms actually exercised: <!-- e.g. macOS on Apple Silicon -->

## Invariants (see AGENTS.md)

- [ ] No relaxed authorization, evidence optionality, source scope/CAS, immutable history or
      disabled persisted inference
- [ ] No startup scans, model auto-downloads, index wipes or new network/provider calls by default
- [ ] No real provider/model/Bridge/network/migration tests run without consent and
      disposable fixtures; no user database modified
- [ ] Failures and skipped checks are reported as such, not claimed as passing

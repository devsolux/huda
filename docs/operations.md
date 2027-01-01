# Operations

## Qualification before use

Do not run this candidate against important or irreplaceable data. Start with an empty private test profile. The original archive had no authentic lockfile or baseline tests; the committed `Cargo.lock` is a 2026-10-09 resolution, re-resolved for the 2026-10-12 dependency upgrade, and the Rust tests are new source tests, not restored original tests. They have executed on native macOS arm64 only. Review dependency resolution, licenses, native C ABI and exact target results before treating any build as qualified.

The manifest keeps one blocking reqwest stack, serde/serde_json and rusqlite. The required desktop stack also includes optional auto-launch and tray-icon dependencies. These do not belong to the headless feature set or own domain logic. Bundled SQLite and optional Tree-sitter grammars require a C toolchain. Linux desktop/secret-store builds may require distribution development packages for D-Bus, OpenGL, X11/Wayland, xkbcommon and pkg-config. The exact package/ABI set must be established on the chosen release baseline, not inferred from this document.

Generate a fresh `Cargo.lock` explicitly with `cargo generate-lockfile`, inspect `cargo tree --locked` and `cargo metadata --locked`, then run `scripts/qualify.sh`. Do not represent it as the original lock. The `scripts/qualify.sh` script intentionally refuses to proceed without a lockfile. It does not publish, sign, deploy or create a release. The only workflow, `.github/workflows/release.yml`, builds, signs, checks and publishes a release for six targets; every other check runs locally. See [releases and checks](release.md).

## Profiles, credentials, Core lifetime

Use the OS user-data path or an explicit absolute private directory. Unix requires the profile to be user-owned, mode 0700, with regular singly linked 0600 managed files. The lease inode is never deleted. The Unix socket is private and the process checks peer credentials plus a scoped token. Windows now has user-private DACL and SID-verified local named-pipe source, with an exclusive file lease. Each Core there listens under a new random pipe name and leaves it in `core.pipe` in the profile folder, where only the same user's clients find it. The release workflow compiles, lints and tests it on Windows x64, but it has not been natively qualified on Windows; it no longer contains the old blanket unsupported-platform stub.

`huda init` explicitly creates an empty authority and owner/MCP credentials in an available unlocked OS secret store. Tokens are stored under service `huda.<profile fingerprint>`, account `owner`, `mcp`, or an explicitly created principal. The database stores hashes, not plaintext tokens. `init` and `add_principal` replace any secret-store entry already present for that service and account (for example from a deleted profile at the same path) instead of adopting it; a refused request writes nothing. Applications integrating with REST obtain their configured scoped credential from that OS store; do not place tokens in command lines, URLs, logs or source files. There is no anonymous REST mode or plaintext credential fallback. Same-OS-user malware/compromise is not an isolation guarantee.

A client reads its credential once and keeps it in memory for the life of its process, so the desktop and an MCP server ask the secret store once, not on every request. When the Core refuses a remembered credential, the client reads it again and, if it changed, sends the request once more; the Core checks credentials before it runs anything, so nothing runs twice. A restore or rotation therefore reaches running clients without a restart. Reading a credential fails as `AUTH_REQUIRED`, with a reason for each case: a profile that was never initialized, a missing credential, a locked or refusing store, a store error, and no store at all. When the Core cannot save a new principal's credential, the error is `SECRET_STORE_UNAVAILABLE` (HTTP 503), because the admin who asked is authenticated.

**Lost or leaked credentials.** `huda credentials restore` gives an initialized profile working credentials again. It first reads the credential of every enabled principal; a store that is locked or failing stops it before anything changes, so a store that cannot be read is never taken for one that lost a credential. It then issues a new credential to each principal whose credential is missing, or no longer matches the profile (an interrupted reissue, a database copied from elsewhere), keeps every one that still works, and finishes an initialization that stopped before its principals were saved. `huda credentials rotate <actor>` replaces one credential at once, for example after it may have leaked. Both keep scopes and permissions, never re-enable a revoked principal, increase the principal's version and the policy epoch, and record a `reissue_credential` event under the actor `@local-operator`, a name no principal can have. A REST integration configured with a replaced credential must read the new one. They run under the Core lease, as `huda init` does, and are not Core, MCP or REST operations: whoever lost a credential cannot authenticate, so the trust is the OS account that owns the profile, which can already open its database. A Core started on demand stops 5 minutes after its last request, so close the AI clients that use Huda, wait, and try again. The desktop offers **Restore Access** when a request finds its credential missing or refused; a locked store shows its own reason instead.

**Moving a profile.** Credentials are filed under the profile's canonical path, so a moved or renamed profile folder finds none. Run `huda --profile <new path> credentials restore`. Entries filed under the old path stay in the secret store, as `huda.<fingerprint>`, until you delete them there.

**Secret store prompts.** The macOS Keychain ties **Always Allow** to the reading program's code signature. Development builds, including `./dev.sh run`, are signed ad hoc and get a new signature on every build, so the Keychain asks again after each rebuild; a Developer ID–signed release keeps the answer. On Linux, a session without a Secret Service (GNOME Keyring, KWallet), such as a headless server, cannot use native clients, and Huda has no file fallback.

`huda core --idle-seconds 0` is an explicit foreground Core. GUI/CLI/MCP can start the helper on demand and share it. Merely listing MCP tools/discovering the server needs no database or model. GUI closing does not request Core shutdown.

**Ending everything.** **Quit Huda and Core**, in the desktop's Settings and in the tray menu, stops the Core and then quits the desktop, for example before an update. It needs the `admin` permission, which the desktop's owner credential has. It is part of the private local transport and no operation of the Core, so no MCP tool and no REST route reaches it. Committed data stays; a request or job that still runs ends with the Core. A `huda mcp stdio` process belongs to the AI client that started it and ends when that client quits. Such a client starts the Core again with its next request, so quit it first.

OS process termination may cancel work; committed SQLite transactions and the WAL remain authoritative. Native shutdown/crash drills are still required.

Model configuration is an explicit per-Core JSON input. A Core started on demand without that file is graph-only. The adapter accepts only `127.0.0.1:<port>/v1/chat/completions`, disables proxies and redirects, requests bounded strict JSON, and rejects model tool calls. Verify model weights/tokenizer/license yourself; the running process cannot be attested by a supplied digest string. No implicit remote fallback or download exists.

## Database recovery and backup

A new profile receives a Huda application ID and schema version atomically. An unknown/corrupt existing database, or one of a newer schema, fails closed. No `DROP`, index-version wipe or automatic restore is used against authority. Readers are opened read-only/query-only; the application mutex is the sole writer dispatch boundary, with SQLite immediate transactions as the next consistency layer.

The privileged `backup` handler takes a simple basename, creates a new private file, runs SQLite Backup, checks integrity and fsyncs. It never overwrites an existing backup. Backups are not inherently encrypted; they contain all profile data, including private assertions/captures. Protect them with OS disk encryption and private storage.

**Upgrading a profile.** A Core that finds the schema of an earlier Huda stops with `DB_UPGRADE_REQUIRED` and changes nothing. `huda upgrade`, or **Upgrade Profile** in the desktop, brings the profile up to date, and nothing else does. It runs under the Core lease, as `huda init` does, so it is no Core, MCP or REST operation: quit the AI clients that use Huda first. It checks the database, copies it to `backup-schema-<version>-<time>.db` in the profile folder, checks the copy, and only then runs the missing steps in one transaction, which ends with another integrity check. A step that fails leaves the old schema, and the backup stays. The upgrade is recorded as `upgrade_schema` under the actor `@local-operator`. To go back to the earlier Huda, stop every Core and replace `huda.db` with that backup by hand, without `huda.db-wal` and `huda.db-shm`; what was written since is then lost.

Automatic restore, erasure and uninstall cleanup are deliberately absent. Restore/migration procedures need native tests and explicit retention-aware authorization; no old code edge is silently imported as truth.

## Code captures

`ingest_source` with the `code` format exists only in builds with the `code-adapter` feature, which the packages do not have. It reads the one file in the request, whole, or refuses it. Give each file an extraction scope of its own. With `coverage_complete_for_scope`, reading the file again withdraws the symbols it no longer has; without it, every capture only adds. In a scope that several files share, a complete capture of one withdraws the symbols of the others.

Extractor `tree-sitter-syntax-v2` gives a symbol an identity that no longer contains its line, so symbols that `v1` published are not the same entities. One complete capture of a file replaces them.

## Storage quota

What a publication stores is never erased, so each principal has a quota for it: **1 GiB** unless an admin sets another. Captures, proposals and the results kept for retries count, in bytes of JSON. The assertions read from a capture do not, nor does its job's report; both grow with what counts. A retry stores nothing, and content captured again unchanged is not stored again. `status` shows the caller's `stored_bytes` and `storage_quota_bytes`.

A publication that would pass the quota fails with `QUOTA_EXCEEDED` and changes nothing; reading and direct assertions go on. `set_storage_quota` takes the `actor`, the new `storage_quota_bytes` (at most 1 TiB) and the policy epoch. It needs `admin`, moves the policy epoch and is recorded. A quota below what is already stored only stops further publications. An upgraded profile starts with what its principals published before.

## Manual review

A source without auto-admission publishes each new statement as `proposed`. `review_assertion` with the assertion's ID and version, the policy epoch and `approve` makes it `active` or `rejected`. Until then the names that only this source gives its entities are not shown, searched or given to a model; `explore` with `include_proposed` shows them. The same holds for an import that lists an entity without a statement about it: name such an entity with `upsert_entity`.

The next import does not change a reviewed assertion. It stays as it is, a fact goes stale, and the new reading waits as a refresh. (A rejected assertion waits for review even when its source has auto-admission.) `list_proposals` lists refreshes first, each with its `payload` and the assertion's `assertion_version` and `assertion_status`. To decide one, call `review_assertion` with `payload.assertion_id`, that version and the `proposal_id`. Approving it makes the assertion active at the new revision; rejecting it makes the assertion rejected, also one that was active. To keep an active fact as it is, stale, leave its refresh undecided.

Only the newest import of an extraction scope can be decided: a later one replaces its refreshes, and withdrawing the source closes them. Both answer `VERSION_CONFLICT`; list the proposals again. A revision that was reviewed and is captured again unchanged needs no new review.

## Provider and Bridge limits

Provider reads remain off until profile online policy and provider `may_fetch` are explicitly set. Going online requires `admin`, and provider consent can be replaced only by a caller that can write its scope. A provider-created source accepts only that provider's captures. Namespace/type/source publication permissions remain separate. Only configured public phrases leave the machine; the application does not classify arbitrary private context as safe public text. New topics outside the approved phrase set remain blocked. Consent is per provider, not per selected page/item, but this conservative phrase policy limits free-form discovery.

Expansion limits: two rounds, 12 HTTP reads, five Wikidata items, three Wikipedia pages, one shared serial provider client, bounded response/capture/model sizes and 120-second job deadlines. A term starts only when its worst case (three reads for Wikidata, two for Wikipedia) fits the remaining budget, and the item/page caps are checked before searching. Budget exhaustion, a provider backoff or a provider timeout ends the job as `partial` with stop reason `exhausted`, `rate_limited` or `provider_timeout`, keeping its report. Captures preserve provider revision, hash, attribution and license. Structured mapping currently accepts only qualified item/string normal-rank statements without qualifiers. Other ranks, qualifiers, novalue/somevalue, units/times or datatypes stay proposals; they are never silently converted to positive facts. Wikipedia HTML is inert untrusted model input, not a browser or qualified rich-document parser.

**Unqualified resource/race details:** OS DNS resolution is blocking and cannot yet be preempted by the job deadline; a provider backoff is kept in the private profile file `provider-backoff`, so it outlasts an idle-retired Core, but per-second spacing is in-memory; HTTP-date Retry-After handling and race tests need completion; candidate/negative caching is limited; total model-token accounting, real API/rate/SSRF/topic-drift tests and semantic gold scores are missing. Policies are rechecked at checkpoints and inside publication, but stress-tested revocation linearization is not claimed. These prevent provider expansion from being accepted.

MCP Bridge config is a privileged user operation selecting an exact native executable SHA-256, fixed arguments, one fixed read, optional exact input file, source/scope and retention. Only Linux with explicitly installed bubblewrap is implemented. It clears the environment, isolates network/PID namespaces, exposes fixed read-only system/executable/input mounts and applies child resource limits. No raw shell, arbitrary model-generated commands, remote HTTP or unsandboxed fallback. Credentials and Huda profile files are not mounted. Sandbox integrity, same-user executable replacement, subprocess I/O bounds and real MCP capture interoperability need qualification; absence is reported, not bypassed.

## Interface limits

Native IPC and REST use bounded JSON messages (1 MiB); internal capture batches have a separate 4 MiB ceiling. An IPC envelope that cannot be parsed, including one carrying unknown or forged authority fields, receives one redacted `INVALID_INPUT` frame with an empty correlation ID; oversized frames are cut at the limit and the connection is closed without dispatch. Query caps are 4,000 visible assertions, 2,000 visible entities, 512 visited entities, fanout 64 and path depth 3. Truncation is disclosed and prevents complete-goal claims. Only a request's `valid_at` (UTC milliseconds) sets the time of a question: one named in its text, or read from it by the local model, is not applied, and `unknowns` says so. A goal context that, with its relation markers, exceeds 512 KiB is trimmed instead of refused: relations outside every slot basis go first, each with what was unknown about it, path steps and conflict sides stay, `truncated` is set and `goal_met` is false. At most 64 conflicts are listed, and `truncated` says when there are more. History is bounded to 100 visible revisions; use as-of reads when larger. These are not representative 10k/100k/1M performance qualifications.

MCP stdio answers a line that holds no message (blank, not UTF-8, not JSON, over 1 MiB, or not one JSON object) with an error and a null ID, and goes on. It answers `server/discover` and `tools/list` with the `resultType`, `cacheScope` (`private`) and `ttlMs` (`0`) fields the 2026-07-28 schema requires; these are protocol metadata, not caching or consent decisions. A client that opens with `initialize` is served the same tools in the form of its version (`2025-11-25`, `2025-06-18` or `2024-11-05`); see [API contracts](api-contracts.md). REST: enable only `huda core --rest-port PORT` with the `rest` feature. Exact `Host: 127.0.0.1:PORT`, Bearer auth, no browser Origin/Cookie, no chunked uploads/pipelining, 8 KiB/32-header limit, 1 MiB JSON, three-second aggregate request-read bounds and bounded concurrent clients. POST requires JSON; GET/DELETE use documented query parameters. MCP HTTP/SSE is not advertised. The runtime OpenAPI source is `api/contracts.rs` deriving schemas from handler DTOs; `huda contracts` exports the same document without starting Core.

The desktop reads relations and answers directly, as a list or a graph that grows by expanding an entity, and keeps exact JSON one click away; its write forms are still advanced JSON forms, so it is not a finished consumer UX. Its layout and tokens are in [desktop design](desktop-design.md). Display, keyboard/accessibility, root consent forms, model configuration UX, automatic post-job focus-safe re-ask and real OS install/update behavior remain open.

## AI clients

`huda mcp clients list|connect|disconnect` and the desktop's MCP Clients tab put `huda mcp stdio` into a client's own configuration. This works on other products' files, not on the profile's data, so it is no handler: no MCP tool or REST route reaches it, and a model cannot change what a client starts. The catalog is compiled in and never fetched, because a list from elsewhere would decide which command runs on this computer. Nothing here runs on launch: the desktop reads the clients' files when the tab is first opened.

`connect` and `disconnect` only show the change unless given `--yes`; the desktop asks in the tab. An entry holds a command and arguments and no secret, and names its client with `--client` and, for a profile other than the default, the profile with `--profile`. It points at this install's helper in place; on Linux that is the AppImage itself, because its content exists only while it runs. A helper on a disk image or a translocated path is refused, as for a login entry: move `Huda.app` to Applications first. Moving Huda or its AppImage later turns the row to `needs_repair`; connecting again repairs it.

A change edits only Huda's entry, so comments, order, line endings, a byte order mark and other servers' secrets stay. It follows a linked file, keeps the file's mode, gives a new file mode 0600, replaces the file in one step, reads it back, and refuses a broken, read-only or non-regular file, one that has the servers or Huda's entry twice, or one the client saved meanwhile, without touching it. The first change keeps the original as `<file>.huda-backup`, and disconnecting does not restore it, which would undo later changes. Claude Code is connected through its own `claude mcp` command, because its running process rewrites its file. Claude Desktop keeps its file in memory and writes it back, so a change is refused with `CLIENT_RUNNING` while it runs; Huda never closes another product's process.

Row states: `not_installed`, `available`, `configured`, `needs_repair`, `blocked`, `manual` and `hosted`. `configured` says what a file holds and nothing more. What was seen of a client is kept per client in the private profile file `mcp-client-<id>`, as two times and no request content: `used_ms` after a tool call, and `refused_ms` after Huda refused the protocol version it asked for, until it opens a connection that Huda serves. A client that started Huda may still refuse its tools, so only a tool call counts as use. A failure to record this never affects serving. A client connected by hand is recorded the same way, because its entry names it too.

Huda edits files by itself on macOS only; on Windows and Linux every row gives the entry to paste, so an unknown layout never gets a wrong write. The catalog's paths come from vendor documentation, and the VS Code path only partly. Only Claude Code's add, repair and remove have been run against the real client, and none of this is qualified. Claude Code 2.1.282 connects, measured on 2027-01-01 in a disposable home; whether each other client does is unmeasured.

## Login launch and tray

See `desktop-build.md` for exact native build commands. Launch at login is a checkbox/menu
operation, not an install-time side effect. Status comes from the OS registration, not an
unrelated cached boolean. OS session policy can disable a registered entry independently.
The desktop compares the program that the entry starts with its own path. After the app was moved,
or when another copy of Huda made the entry, the switch is off and Settings says that the entry is
for another location; turning it on again repairs it. The comparison is tested with real entries on
macOS and Linux, in a disposable home. On Windows only its parsing is tested, not the registry.

Closing a regular desktop launch exits by default. The session-only Keep running after close
setting may hide to tray on macOS/Windows. Login launches request this behavior; on Linux the
window is minimized rather than hidden because tray availability cannot reliably prove that
a shell displays the icon. Quit Huda always exits the GUI and cancels its current IPC request,
not the shared Core or unrelated jobs; Quit Huda and Core ends both. One desktop process runs per profile: it holds
`desktop.lock` (an OS lease that is independent of the Core's `core.lock`), a second manual
launch writes the empty `desktop.activate` marker and exits, and the running desktop consumes
the marker within about a second and shows its window. A second `--background` launch exits
without activating anything. macOS starts no second process when Huda is opened in the Dock, the Finder or
Spotlight; the running desktop gets the system's reopen event and shows its window. The lease is released by the OS when the process ends.

**Language.** Settings › Language is Automatic until a person chooses a language. Automatic reads the
system's preferred languages at launch and about once a second after it, takes the first one Huda has,
whatever its region, and falls back to English. A choice is saved as `desktop.language` in the profile
folder, holds one of `en`, `de`, `tr`, `es`, `fr` and `ar`, and always wins; choosing Automatic removes
the file. A value that is unknown or cannot be read counts as Automatic and is left as it is. If a
choice cannot be saved, it holds until Huda quits, and Settings says so. The Core never reads this
file, and nothing about the language is sent anywhere.

macOS: install Huda.app outside a DMG/App Translocation before enabling login launch.
auto-launch 0.6.1 escapes the path in the LaunchAgent plist. Linux: the
entry starts the AppImage itself (`APPIMAGE`), not a file inside it. auto-launch still hardcodes
`~/.config/autostart`, so a custom `XDG_CONFIG_HOME` is reported as unsupported rather than
silently writing to the wrong directory. It quotes a path with spaces as one Exec argument. A
path with desktop-entry escape or field-code characters stays rejected until auto-launch's
escaping of them is qualified on Linux. Windows: registration is HKCU only, and auto-launch
quotes the executable in the Run value.
Disabling/removing an entry does not delete relation data. Windows uninstallation removes only
this installation's own matching login entry, its key for SoluxHub and its installed files, never
the profile in `%USERPROFILE%\.devsolux\huda`.

No real autostart entry, keychain credential or installer has been exercised in qualification
yet. Test these user-visible operations on each native target before distribution.

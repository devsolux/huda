# Architecture

## Authority and responsibility

`runtime/profile.rs` owns the per-profile lease, private files and version-fenced open path. `storage/Store` retains one connection behind `api::App`'s mutex. IPC clients do not open SQLite. Native GUI and MCP helpers are proxies; REST runs only inside the explicitly started Core. Background acquisition is bounded in-process work, not a second service or graph.

`relation/model.rs`, `registry.rs`, and `condition.rs` define typed domain values, immutable type versions, canonicalization and three-valued conditions. `relation/publish.rs` is the semantic publication boundary for direct writes and source batches. Schema, scope, generation, policy epoch, idempotency and current job state are checked in the write transaction. A committed direct assertion is replayed from its idempotency record before the policy-epoch check, so a lost response stays recoverable after the epoch moves; a source import still pins its job epoch first. The SQL engine additionally enforces immutable history/ownership, current-head foreign keys, active historical-set membership, mandatory technical-origin fields and the disabled inferred epistemic class.

`relation/query.rs` filters assertions before relation assembly, derives caller-visible version fingerprints, evaluates GoalSpec slots/needs, and returns bounded typed paths. Paths do not become direct relations or persisted inference. Negative, conditional, planned, hypothetical, stale or undetermined-time relations remain disclosed rather than silently satisfying a positive factual slot. The current implementation is bounded and conservative, not a general semantic reasoner.

`answer/` interprets once, compiles one authorized context, calls the single configured local model and validates markers/status outside it. The deterministic no-model fallback recognizes a limited set of English question patterns and exact visible labels; other languages require model/gold qualification. A failed local model is not replaced by a remote service or a fake answer.

`acquisition/expand.rs` consumes the existing typed goal and Query Core needs. `providers/wikimedia.rs` owns only fixed read/discover/capture operations. `structured.rs` and `text.rs` produce the same typed proposals. For text, the model is offered the types that the source may publish and core types, not the whole registry, which can outgrow its input bound. `publish.rs` remains the only semantic writer. Provider property registration is restricted to separately authorized `wikidata:P…` versions and never creates core mappings, identity merges or inference rules.

`bridge/` captures only explicitly configured MCP reads, through the same admission/source batch. `mcp/`, `api/rest.rs` and the native desktop contain protocol/UI adaptation, not a second query, consent, answer or publication implementation.

`mcp/clients/` edits the configuration files of other products on an explicit request from the CLI or desktop. It holds no graph data and is no handler, so no MCP tool or REST route reaches it. It opens no database and starts no Core; its only profile state is the small `mcp-client-<id>` activity files beside `provider-backoff`.

## Physical schema choices

The plan's logical responsibilities do not require one physical table each. Typed role bindings, relation identities, assertion versions and relation historical sets are explicit tables. Entity labels/aliases are scoped in `entity_labels`; `entity_label_sources` marks those that a source gave. Such a label is shown, searched and given to a model only while an active assertion of that source names the entity (a proposed one counts when a query asks for proposals), so an unreviewed or withdrawn source names nothing. It is hidden, never erased, and a label that is also given directly stays. An entity that only an unreviewed source describes, but somebody else's visible relation names, keeps its name there. Type versions are immutable composite keys in `relation_types`. Evidence is optional, assertion-version-scoped JSON (`evidence_json`) with capture revision/hash validation; source captures live in `source_revisions`. A capture that repeats its source's latest one, the same content from the same place under the same license, gets a generation and its own times there but no second copy of the content: `content_generation` names the row that holds it. No evidence foreign key can prevent a legitimate direct assertion. Raw unresolved relation/type outputs use `relation_proposals`, not a parallel truth store.

No vector/FTS/code index is installed. Index failures cannot erase authority because no wipe/rebuild authority route exists. Existing code-index databases are never opened or reclassified as Huda relations. `migrations/0001_authority.sql` initializes a **new** Huda authority; it is not an authenticated, lossless migration of unavailable historical Huda data.

Each file in `migrations/` is one schema version, and `storage/schema.rs` lists them. A new database runs all of them in one transaction. An existing one is never changed by opening it: the Core refuses an older schema with `DB_UPGRADE_REQUIRED`, and only `huda upgrade`, or **Upgrade Profile** in the desktop, runs the steps it lacks ([operations](operations.md#database-recovery-and-backup)). A released step never changes. Schema 2 adds the index that finds the assertions of one relation, which every publication needs once per relation it touches. Schema 3 bounds what publications store. Schema 4 marks labels with their source; labels from before count as given directly, so the upgrade hides none.

## Source lifecycle

Identity is source + stable assertion anchor + canonical relation + pinned extractor semantics, not job or goal ID. A code symbol is known by its file, kind, qualified name and signature, and definitions alike in all of these by their order, never by a line. A partial extraction adds or updates eligible assertions. Replacement is permitted only for that exact stable scope, with complete enumeration, active publication permission and no unsupported outputs. A statement that does not fit its type, its scope or its evidence fails an explicit import as a whole. In what a model, a provider or a connector stated, it becomes an `invalid_assertion` proposal, with the error and the hash of the statement but not its content, and the others are published. Turning off auto-admission cannot downgrade a previously active head through an unreviewed refresh: the new reading of an active or rejected assertion waits as a proposal that names its revision, and only a review of that proposal moves the head to it. Scope refreshes and source withdrawal preserve other sources and direct assertions. New source revisions make unrefreshed findings stale; they do not silently delete them.

Jobs record commits in the same transaction as source publication. Cancellation/failure/restart cannot imply that an earlier atomic commit was undone. Restart recovery preserves committed-source reports. There are no automatic retry loops, recursive crawlers, model downloads or destructive recovery.

## Deliberate limits

Implementation and qualification gaps remain. Especially: the Windows private-pipe/DACL source is compiled and tested in CI but not natively qualified; actual filesystem/native sandbox behavior is not qualified; no remote Bridge or MCP HTTP/SSE; limited provider datatype/rank mappings and query-language fallback; no persisted inference; no real model/provider/native gold results. These are open obligations, not replacements of the normative architecture.

## Desktop integration boundary

`desktop/shell.rs` alone owns tray lifetime and native window commands. `desktop/startup.rs`
changes this user's login registration only following explicit UI input. Neither module has
an authority connection or provider permissions. `desktop/main.rs` holds the per-profile
desktop lease from `runtime/profile.rs` for its lifetime; that lease coordinates desktop
instances only and is distinct from the Core writer lease, so it never starts, stops or
implies Core or acquisition activity. On login, `--background` starts the same
native desktop; its requests still reach the same on-demand Core. Closing/quit never kills a
Core serving another client. Native transport IO is under `runtime/transport/`; framing,
scoped authentication, deadlines and dispatch remain shared in `runtime/ipc.rs`.

`desktop/i18n/` owns the interface's words: the English messages, one JSON catalog for each other
language, and the one rule that decides which is shown. `desktop/bidi.rs` arranges right-to-left
text, which egui shapes but does not order. Both belong to the desktop alone. The Core, the command
line, MCP and REST keep their English texts and codes; the desktop translates the ones it knows by
their exact words and shows any other as it came. The saved choice is one small private file of the
profile, read and written through `runtime/profile.rs`.

`desktop/about.rs` shows the one About window. Its release notes come from `CHANGELOG.md` when the app is
built: `build.rs` parses the Markdown, takes the one section `## [version] - YYYY-MM-DD` of exactly the
version in `Cargo.toml`, and bundles its text without link destinations or HTML. No other section reaches
the app. A section that is missing, doubled, malformed or empty bundles nothing, and the build warns. The
app compares the bundled version with its own before it shows the notes. It never reads a changelog, a
checkout or a network service. `desktop/changelog.rs` holds this selection, and only the build and the
tests compile it.

Product identity is Huda / `com.devsolux.huda`, on every system and in development runs. Every
name a person sees says Huda: the macOS app menu is built by the desktop, because the default one is
named after the executable file. `huda` and `huda-desktop` stay distinct file names, because the
desktop needs the helper beside it and macOS and Windows file systems ignore case. The one-sentence
description is `description` in `Cargo.toml`, shared by About, `--help` and Windows file details. The
default profile is `~/.devsolux/huda` on every system. A profile at a location of an earlier
release is used where it is and never moved, because the `huda.<fingerprint>` credential service
is derived from its path; a profile moved by hand gets its credentials back with
`huda credentials restore`. Package staging reads
Cargo metadata; no source database or second settings/semantic authority is introduced.

# API contracts

Single source: `src/api/contracts.rs` and the actual Rust handler DTOs. `OPERATIONS` maps the same handler to REST and, where allowed, an MCP tool. Privileged registry, consent, erasure/backup and connector configuration are not generic open MCP tools. `huda mcp clients` is a local CLI and desktop feature over other products' files, and no operation here reaches it.

After compiling and testing, run:

```sh
huda contracts --output openapi.json
```

The exporter writes JSON, which is valid YAML 1.2, and declares OpenAPI **3.1.2**. It refuses to overwrite an existing file. `GET /openapi.json` from an explicitly enabled authenticated Core serves the same object. Do not hand-maintain a second schema. No copy is kept in the repository: generate it with `huda contracts` whenever it is needed, so it always matches the handler types.

The current catalog and routes are the implemented surface. The complete normative REST surface is not yet closed: dedicated registry/identity proposal review, aggregated coverage and some lifecycle/UI routes remain incomplete. Ordinary unsupported outputs are retained as relation/type proposals rather than acquiring ontology authority. Optional MCP-over-HTTP headers/SSE and remote Bridge authentication are not implemented/advertised.

Protocol target: MCP `2026-07-28`, `server/discover`, per-request `_meta`, complete results with `resultType`, `cacheScope` and `ttlMs` where the schema requires them, stdio tools/cancellation. The published `2026-07-28` schema was checked on 2026-10-09; it defines no `initialize` method, and lets a server also serve clients of earlier versions, which open with it.

Huda does that for `2025-11-25`, `2025-06-18` and `2024-11-05` (`HANDSHAKE_VERSIONS` in `src/mcp/mod.rs`), whose published schemas were checked on 2027-01-01. `2025-03-26` obliges a server to take batches, which Huda does not, so it is not served. A client that asks for it or for an unknown version is offered `2025-11-25` and goes on or leaves, as those versions specify. After `initialize`, and only on that connection, `tools/list`, `tools/call` and `ping` may leave out the per-request version; a request that names one is held to it. Both forms end in the same handlers, with the same catalog and permissions. What differs is what the older schemas require:
- The results have no `resultType`, `cacheScope`, `ttlMs` and server metadata.
- A tool has an `outputSchema` only if it describes an object. `get_knowledge_providers`, `huda_status` and `upsert_entity` declare no fields and `list_relation_types` returns an array, so these four have none. `structuredContent` is left out where the result is no object. The text content always holds the whole result.
- A property that may hold anything is described by `{}`, not by `true`.
- A failed call has its error only in the text, because their clients check structured content against the output schema even then.

Checked on 2027-01-01 in a disposable home: Claude Code 2.1.282 reports `Connected`, and the client of the official TypeScript SDK 1.32.2 opens the connection and accepts the list of 13 tools. Results of the tools that have an output schema, made from a disposable profile without a model or provider, pass that SDK's validator; `expand_knowledge` and `cancel_job` were not run, and return the same job as `ingest_source`. No tool call through a real client has been run, because it needs the credentials of an initialized profile.

OpenAPI documents REST, not arbitrary MCP JSON-RPC. A loopback REST handler test exercises Host, Bearer, Origin, method and route handling against the shared handlers.

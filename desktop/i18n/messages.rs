//! Every sentence of the desktop, in English. This is the fallback of the other languages and the
//! list they are checked against. A new sentence is added here first, then to each file beside it.
// The menu bar exists only on macOS. There, a sentence that nothing shows is still an error.
#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

/// One message. Two English forms are the singular and the plural of a counted message.
#[derive(Debug)]
pub struct Message {
    pub id: &'static str,
    pub english: &'static [&'static str],
}

macro_rules! messages {
    ($($name:ident: $id:literal = $text:literal $(| $plural:literal)?;)+) => {
        $(pub static $name: Message = Message { id: $id, english: &[$text $(, $plural)?] };)+
        #[cfg(test)]
        pub static NAMED: &[&Message] = &[$(&$name),+];
    };
}

macro_rules! known {
    ($($id:literal = $text:literal;)+) => {
        /// Texts that Huda's library holds in English, where a program or the terminal reads them
        /// too. The desktop finds them by those exact words, and a test finds the words in the
        /// library, so a sentence changed there cannot silently lose its translations.
        pub static KNOWN: &[Message] = &[$(Message { id: $id, english: &[$text] }),+];
    };
}

messages! {
    LIST_SEPARATOR: "list.separator" = ", ";

    // Navigation
    NAV_AREAS: "nav.areas" = "Areas";
    NAV_KNOWLEDGE: "nav.knowledge" = "Knowledge";
    NAV_CONNECTIONS: "nav.connections" = "Connections";
    NAV_SYSTEM: "nav.system" = "System";
    NAV_COLLAPSE: "nav.collapse" = "Collapse Sidebar";
    NAV_EXPAND: "nav.expand" = "Expand Sidebar";
    SPACE_TITLE: "space.title" = "Relation Space";
    SPACE_SUBTITLE: "space.subtitle" = "Typed relations and the assertions behind them.";
    ASK_TITLE: "ask.title" = "Ask Huda";
    ASK_SUBTITLE: "ask.subtitle" = "Answers from the relation context you are authorized to read.";
    EDITOR_TITLE: "editor.title" = "Editor";
    EDITOR_SUBTITLE: "editor.subtitle" = "Run any documented operation with its JSON input.";
    SOURCES_TITLE: "sources.title" = "Sources";
    SOURCES_SUBTITLE: "sources.subtitle" = "Admit sources and decide what each provider may do.";
    INTEGRATIONS_TITLE: "integrations.title" = "Integrations";
    INTEGRATIONS_SUBTITLE: "integrations.subtitle" = "Explicit settings for what Huda connects to.";
    CLIENTS_TITLE: "clients.title" = "MCP Clients";
    CLIENTS_SUBTITLE: "clients.subtitle" = "Connect the AI clients on this computer to this profile.";
    DIAGNOSTICS_TITLE: "diagnostics.title" = "Diagnostics";
    DIAGNOSTICS_SUBTITLE: "diagnostics.subtitle" = "How the Core and what it connects to are doing.";
    SETTINGS_TITLE: "settings.title" = "Settings";
    SETTINGS_SUBTITLE: "settings.subtitle" = "Huda's language, and how it starts and keeps running on this computer.";

    // Requests to the Core
    REQUEST_PROGRESS: "request.progress" = "Request in progress";
    REQUEST_CANCEL: "request.cancel" = "Cancel Request";
    REQUEST_STOPPED: "request.stopped" = "Client worker stopped; no automatic retry or mutation was attempted.";
    CORE_STILL_RUNNING: "core.still_running" = "The Core is still running. {error}";

    // Setting up a profile
    SETUP_NEEDED: "setup.needed" = "This profile is not set up yet, so nothing was sent. Choose Initialize Profile above.";
    SETUP_READY: "setup.ready" = "This profile is ready. Choose Explore Relations to see what it holds.";
    INITIALIZE_TITLE: "setup.initialize.title" = "Set up this profile";
    INITIALIZE_DETAIL: "setup.initialize.detail" = "Creates a private local profile and its credentials in the OS secret store. Nothing is sent anywhere.";
    INITIALIZE_ACTION: "setup.initialize.action" = "Initialize Profile";
    INITIALIZE_PROGRESS: "setup.initialize.progress" = "Initializing profile; complete any OS keychain prompt";
    RESTORE_NEEDED: "setup.restore.needed" = "This profile's credential is missing from the OS secret store, or the profile no longer accepts it. Choose Restore Access above.";
    RESTORE_TITLE: "setup.restore.title" = "Restore access to this profile";
    RESTORE_DETAIL: "setup.restore.detail" = "Issues a new credential where one is missing or no longer accepted, and keeps every one that still works. Relations and history do not change.";
    RESTORE_ACTION: "setup.restore.action" = "Restore Access";
    RESTORE_PROGRESS: "setup.restore.progress" = "Restoring access; complete any OS keychain prompt";
    UPGRADE_NEEDED: "setup.upgrade.needed" = "An earlier Huda made this profile. Choose Upgrade Profile above to use it here.";
    UPGRADE_TITLE: "setup.upgrade.title" = "Upgrade this profile";
    UPGRADE_DETAIL: "setup.upgrade.detail" = "Keeps a backup in the profile's folder, then updates the database. Relations, history and credentials do not change.";
    UPGRADE_ACTION: "setup.upgrade.action" = "Upgrade Profile";
    UPGRADE_PROGRESS: "setup.upgrade.progress" = "Upgrading the profile; its backup is made first";

    // Relation Space
    SPACE_EXPLORE: "space.explore" = "Explore Relations";
    SPACE_TYPES: "space.types" = "Registered Types";
    SPACE_PROPOSALS: "space.proposals" = "Review Proposals";
    SPACE_EMPTY: "space.empty" = "Your relations appear here";
    SPACE_EMPTY_DETAIL: "space.empty.detail" = "Choose Explore Relations to read them. Opening Huda scans no source, downloads no model and asks no provider.";

    // Ask Huda
    ASK_QUESTION: "ask.question" = "Question";
    ASK_EXAMPLE: "ask.example" = "What does Project A depend on in production?";
    ASK_LANGUAGE: "ask.language" = "Language";
    ASK_RESEARCH: "ask.research" = "Research";
    ASK_RESEARCH_OFF: "ask.research.off" = "Graph only";
    ASK_RESEARCH_SUGGEST: "ask.research.suggest" = "Suggest research";
    ASK_RESEARCH_AUTO: "ask.research.auto" = "Expand automatically under existing consent";
    ASK_HINT: "ask.hint" = "No model: structured graph queries still work. Async expansion returns a job ID; inspect the job and re-ask with expansion off after completion.";

    // Editor, Sources and Integrations
    OPERATION: "operation" = "Operation";
    OPERATION_HINT: "operation.hint" = "Advanced JSON forms use the actual handler schemas (`huda contracts`). Refresh status to obtain the current policy epoch. Publication validates roles, scope, versions and consent in Core.";
    OPERATION_PROVIDERS: "operation.providers" = "Provider permissions are independent: may_fetch, auto_register_provider_types, auto_admit_structured, auto_admit_semantic. Public search terms require explicit approval. Raw questions are never automatically approved for disclosure.";
    OPERATION_READS: "operation.reads" = "This operation only reads.";
    OPERATION_WRITES: "operation.writes" = "This operation can change something, so it needs your authorization.";
    OPERATION_INPUT: "operation.input" = "Operation input as JSON";
    OPERATION_AUTHORIZE: "operation.authorize" = "I explicitly authorize this operation with the displayed JSON and current policy/version";
    OPERATION_RUN: "operation.run" = "Run Operation";
    OPERATION_INVALID: "operation.invalid" = "The request is not valid JSON. No operation was sent.";

    // Diagnostics
    CORE_NAME: "diagnostics.core" = "Core";
    CORE_DETAIL: "diagnostics.core.detail" = "Health and current epochs.";
    CORE_CHECK: "diagnostics.core.check" = "Check Core";
    PROVIDERS_NAME: "diagnostics.providers" = "Providers";
    PROVIDERS_DETAIL: "diagnostics.providers.detail" = "What each knowledge provider may do.";
    PROVIDERS_CHECK: "diagnostics.providers.check" = "Check Providers";
    BRIDGE_NAME: "diagnostics.bridge" = "Bridge";
    BRIDGE_DETAIL: "diagnostics.bridge.detail" = "Explicitly configured MCP reads.";
    BRIDGE_CHECK: "diagnostics.bridge.check" = "Check Bridge";
    BACKUP_HINT: "diagnostics.backup" = "Backup uses the shared `backup` handler. No wipe, destructive repair, restore-overwrite or uninstall erasure is offered.";

    // Settings
    LANGUAGE: "settings.language" = "Language";
    LANGUAGE_AUTOMATIC: "settings.language.automatic" = "Automatic";
    LANGUAGE_FOLLOWS: "settings.language.follows" = "Follows your system. Active now: {language}.";
    LANGUAGE_CHOSEN: "settings.language.chosen" = "Huda uses this language, whatever your system prefers.";
    LANGUAGE_UNSAVED: "settings.language.unsaved" = "This choice could not be saved, so it lasts until you quit Huda. {error}";
    STARTUP: "settings.startup" = "Startup";
    LOGIN_TITLE: "settings.login" = "Launch at Login";
    LOGIN_CHECK: "settings.login.check" = "Check Again";
    LOGIN_UNCHECKED: "settings.login.unchecked" = "Login registration has not been checked";
    LOGIN_CHECKING: "settings.login.checking" = "Checking this user's OS login registration…";
    LOGIN_ON: "settings.login.on" = "Login launch is registered. The OS can still disable it.";
    LOGIN_OFF: "settings.login.off" = "Launch at login is off.";
    LOGIN_ELSEWHERE: "settings.login.elsewhere" = "Login launch is registered for another location of Huda. Turn it on again to repair it.";
    LOGIN_UNKNOWN: "settings.login.unknown" = "Login-registration worker stopped; status is unknown";
    RELAUNCH_FAILED: "settings.relaunch_failed" = "Relaunching cannot show this window: {error}";
    KEEP_RUNNING: "settings.keep_running" = "Keep Running After Close";
    KEEP_RUNNING_DETAIL: "settings.keep_running.detail" = "For this session. Huda stays in the tray.";
    PROFILE: "settings.profile" = "This Profile";
    PROFILE_INITIALIZED: "settings.profile.initialized" = "Initialized";
    PROFILE_NOT_INITIALIZED: "settings.profile.not_initialized" = "Not initialized";
    QUIT: "quit" = "Quit Huda";
    QUIT_DETAIL: "quit.detail" = "Quitting the desktop never stops a Core that serves another client.";
    QUIT_WITH_CORE: "quit.core" = "Quit Huda and Core";
    QUIT_WITH_CORE_DETAIL: "quit.core.detail" = "Also ends the Core, for every program that uses it, for example before an update. AI clients start their own part of Huda; quit them to end it.";

    // The tray and the macOS menu bar
    MENU_SHOW: "menu.show" = "Show Huda";
    MENU_LOGIN: "menu.login" = "Launch at login";
    MENU_ABOUT: "menu.about" = "About Huda";
    MENU_SETTINGS: "menu.settings" = "Settings…";
    MENU_SERVICES: "menu.services" = "Services";
    MENU_HIDE: "menu.hide" = "Hide Huda";
    MENU_HIDE_OTHERS: "menu.hide_others" = "Hide Others";
    MENU_SHOW_ALL: "menu.show_all" = "Show All";
    MENU_VIEW: "menu.view" = "View";
    MENU_FULL_SCREEN: "menu.full_screen" = "Enter Full Screen";
    MENU_WINDOW: "menu.window" = "Window";
    MENU_CLOSE: "menu.close" = "Close Window";
    MENU_MINIMIZE: "menu.minimize" = "Minimize";
    MENU_ZOOM: "menu.zoom" = "Zoom";
    START_FAILED: "start.failed" = "Huda could not start";

    // About
    ABOUT_VERSION: "about.version" = "Version {version}";
    ABOUT_RELEASED: "about.released" = "Released on {date}";
    ABOUT_LICENSE: "about.license" = "MIT License · {copyright}";
    ABOUT_NOTES: "about.notes" = "What's New";
    ABOUT_NO_NOTES: "about.notes.none" = "No release notes available for this version.";
    ABOUT_CLOSE: "about.close" = "Close";

    // Answers
    RESULT_NONE: "result.none" = "The result appears here";
    RESULT_LIST: "result.list" = "List";
    RESULT_READABLE: "result.readable" = "Readable";
    RESULT_GRAPH: "result.graph" = "Graph";
    RESULT_COPY: "result.copy" = "Copy JSON";
    RESULT_JSON: "result.json" = "Result as JSON";
    RESULT_ANSWER: "result.answer" = "Answer";
    RESULT_OUTLINE: "result.outline" = "Result";
    RESULT_DEEPER: "result.deeper" = "{key}: open the JSON view for the rest";
    RESULT_MORE: "result.more" = "{count} more; the JSON view holds it" | "{count} more; the JSON view holds them";
    RESULT_EMPTY: "result.empty" = "No relations yet";
    RESULT_EMPTY_DETAIL: "result.empty.detail" = "Assert one in the Editor, or admit a source. Nothing here was hidden from you.";
    RESULT_PARTIAL: "result.partial" = "This is part of the result: the query reached its bound.";
    RESULT_COMBINED: "result.combined" = "Combined from {count} answer." | "Combined from {count} answers.";
    RESULT_COMBINED_AT: "result.combined_at" = "Combined from {count} answer, read at snapshot {tick}." | "Combined from {count} answers, all read at snapshot {tick}.";

    // Relations
    RELATIONS: "relation.count" = "{count} relation" | "{count} relations";
    ASSERTIONS: "relation.assertions" = "{count} assertion" | "{count} assertions";
    ENTITIES: "entity.count" = "{count} entity" | "{count} entities";
    RELATION_NOT: "relation.not" = "Not";
    RELATION_NEGATED: "relation.negated" = "Negated";
    RELATION_STALE: "relation.stale" = "Stale";
    RELATION_STALE_SPOKEN: "relation.stale.spoken" = "stale";
    RELATION_SPOKEN: "relation.spoken" = "{relation}: {parties}. {status}";
    PARTY_SPOKEN: "relation.party" = "{name} as {role}";

    // The graph
    GRAPH_HIDDEN: "graph.hidden" = "{count} more in the list, not drawn" | "{count} more in the list, not drawn";
    GRAPH_DEGREE: "graph.degree" = "{count} relation in this graph" | "{count} relations in this graph";
    GRAPH_FIT: "graph.fit" = "Fit";
    GRAPH_REARRANGE: "graph.rearrange" = "Rearrange";
    GRAPH_NOTHING: "graph.nothing" = "Nothing selected";
    GRAPH_NOTHING_DETAIL: "graph.nothing.detail" = "Select an entity or a relation to see it here. Drag a node to move it, scroll or pinch to zoom, and double-click an entity to add its relations.";
    GRAPH_RELATION: "graph.relation" = "Relation";
    GRAPH_ENTITY: "graph.entity" = "Entity";
    GRAPH_VALUE: "graph.value" = "Value";
    GRAPH_VALUE_OF: "graph.value_of" = "A value of {relation}";
    GRAPH_VALUE_SPOKEN: "graph.value_spoken" = "Value {name}";
    GRAPH_SHOW_IN_LIST: "graph.show_in_list" = "Show in List";
    GRAPH_EXPAND: "graph.expand" = "Expand";

    // MCP clients
    CLIENTS_HERE: "clients.group.here" = "On this computer";
    CLIENTS_ABSENT: "clients.group.absent" = "Not installed";
    CLIENTS_BY_HAND: "clients.group.by_hand" = "Connect by hand";
    CLIENTS_WEB: "clients.group.web" = "Web apps";
    CLIENT_ABSENT: "client.absent" = "Not installed";
    CLIENT_READY: "client.ready" = "Ready";
    CLIENT_CONFIGURED: "client.configured" = "Configured";
    CLIENT_NEEDS_REPAIR: "client.needs_repair" = "Needs repair";
    CLIENT_BLOCKED: "client.blocked" = "Blocked";
    CLIENT_PASTE: "client.paste" = "Paste by hand";
    CLIENT_HOSTED: "client.hosted" = "Cannot connect";
    TIME_NOW: "time.now" = "just now";
    TIME_MINUTES: "time.minutes" = "{count} minute ago" | "{count} minutes ago";
    TIME_HOURS: "time.hours" = "{count} hour ago" | "{count} hours ago";
    TIME_DAYS: "time.days" = "{count} day ago" | "{count} days ago";
    CLIENT_USED: "client.used" = "Last used {when}.";
    CLIENT_REFUSED: "client.refused" = "Refused {when}: it asked for an MCP version that Huda does not serve.";
    CLIENT_UNUSED: "client.unused" = "Restart the client to finish. It has not used Huda yet.";
    CLIENT_STALE: "client.stale" = "The entry starts another install, profile or client.";
    CLIENTS_ENTRY_HINT: "clients.entry_hint" = "An entry holds a command and no secret: the client starts Huda itself, and Huda reads its credential from the OS secret store.";
    CLIENTS_SETUP_FIRST: "clients.setup_first" = "Initialize the profile in Relation Space first, or a client's tools will report that it is missing.";
    CLIENTS_SEARCH: "clients.search" = "Search clients";
    CLIENTS_NONE: "clients.none" = "No client matches your search.";
    CLIENTS_REFRESH: "clients.refresh" = "Refresh";
    CLIENTS_CHECK_STOPPED: "clients.check_stopped" = "The client check stopped; nothing else was attempted.";
    CLIENT_CONNECT: "client.connect" = "Connect";
    CLIENT_CONNECT_ASK: "client.connect.ask" = "Connect…";
    CLIENT_CONNECT_NAME: "client.connect.name" = "Connect {client}";
    CLIENT_REPAIR: "client.repair" = "Repair";
    CLIENT_REPAIR_ASK: "client.repair.ask" = "Repair…";
    CLIENT_REPAIR_NAME: "client.repair.name" = "Repair {client}";
    CLIENT_DISCONNECT: "client.disconnect" = "Disconnect";
    CLIENT_DISCONNECT_ASK: "client.disconnect.ask" = "Disconnect…";
    CLIENT_DISCONNECT_NAME: "client.disconnect.name" = "Disconnect {client}";
    CLIENT_MORE: "client.more" = "More";
    CLIENT_MORE_NAME: "client.more.name" = "More for {client}";
    CLIENT_COPY_ENTRY: "client.copy_entry" = "Copy Entry";
    CLIENT_COPY_LINK: "client.copy_link" = "Copy Link";
    COPIED: "copied" = "Copied.";
    CANCEL: "cancel" = "Cancel";
    CLIENT_ITS_FILE: "client.its_file" = "its file";
    CLIENT_ENTRY: "client.entry" = "The entry this change writes";
    CONNECT_BY_COMMAND: "client.connect.by_command" = "Huda runs this command of {client}, which changes {file}.";
    REPAIR_BY_COMMAND: "client.repair.by_command" = "Huda removes its old entry with {client}'s own command, then runs this one, which changes {file}.";
    CONNECT_IN_FILE: "client.connect.in_file" = "Huda adds this entry to {file}. Nothing else in the file changes. An existing file keeps its original beside it, with the ending .huda-backup.";
    REPAIR_IN_FILE: "client.repair.in_file" = "Huda replaces its entry in {file} with this one. Nothing else in the file changes. An existing file keeps its original beside it, with the ending .huda-backup.";
    DISCONNECT_EXPLAINED: "client.disconnect.explained" = "Huda removes only its own entry from {file}. A backup is not restored, so your later changes stay.";
    CLIENT_CONNECTED: "client.connected" = "Done. Restart the client, then check its row: only its use of Huda proves it works.";
    CLIENT_DISCONNECTED: "client.disconnected" = "Done. Restart the client so it lets go of Huda.";

    // Errors
    ERROR: "error" = "{code}: {message}";
    ERROR_DETAIL: "error.detail" = "{kind} Reported by Huda in English: {detail}";
    ERROR_INPUT: "error.kind.input" = "Huda could not accept this input.";
    ERROR_DENIED: "error.kind.denied" = "This is not allowed.";
    ERROR_ACCESS: "error.kind.access" = "Huda could not use its credential.";
    ERROR_MISSING: "error.kind.missing" = "What was asked for does not exist here.";
    ERROR_CONFLICT: "error.kind.conflict" = "Something changed in the meantime.";
    ERROR_LIMIT: "error.kind.limit" = "A limit was reached.";
    ERROR_BUSY: "error.kind.busy" = "Huda is busy. Try again in a moment.";
    ERROR_UNAVAILABLE: "error.kind.unavailable" = "Something Huda needs is not available.";
    ERROR_NETWORK: "error.kind.network" = "A source could not be reached or read.";
    ERROR_MODEL: "error.kind.model" = "The model's output could not be used.";
    ERROR_STORAGE: "error.kind.storage" = "The profile's data could not be used. Nothing was repaired or deleted.";
    ERROR_STOPPED: "error.kind.stopped" = "The request was stopped.";
    ERROR_CLIENT: "error.kind.client" = "The client's entry could not be changed.";
    ERROR_INTERNAL: "error.kind.internal" = "Something went wrong inside Huda.";
}

/// What an error is about, for a reason without a translation of its own.
pub fn error_kind(code: &str) -> &'static Message {
    match code {
        "INVALID_INPUT" | "BAD_REQUEST" | "UNSUPPORTED_SCHEMA" | "TYPE_UNKNOWN"
        | "METHOD_NOT_ALLOWED" | "METHOD_NOT_FOUND" => &ERROR_INPUT,
        "PERMISSION_DENIED" | "POLICY_DENIED" | "INFERENCE_DISABLED" => &ERROR_DENIED,
        "AUTH_REQUIRED" | "SECRET_STORE_UNAVAILABLE" => &ERROR_ACCESS,
        "NOT_FOUND" => &ERROR_MISSING,
        "VERSION_CONFLICT"
        | "POLICY_CHANGED"
        | "TYPE_REGISTRY_CONFLICT"
        | "GOAL_ALREADY_MET"
        | "DESKTOP_RUNNING" => &ERROR_CONFLICT,
        "LIMIT_EXCEEDED" | "QUOTA_EXCEEDED" | "BUDGET_EXHAUSTED" | "RATE_LIMITED" => &ERROR_LIMIT,
        "BACKPRESSURE" | "CORE_BUSY" | "TEMPORARY_FAILURE" => &ERROR_BUSY,
        "CORE_UNAVAILABLE"
        | "ADAPTER_UNAVAILABLE"
        | "MODEL_UNAVAILABLE"
        | "UNSUPPORTED_PLATFORM"
        | "UNSUPPORTED_PROTOCOL"
        | "ENTROPY_UNAVAILABLE"
        | "AUTOSTART_ERROR"
        | "TRAY_UNAVAILABLE"
        | "MENU_UNAVAILABLE" => &ERROR_UNAVAILABLE,
        "NETWORK_ERROR" | "SOURCE_FAILED" | "OFFLINE" => &ERROR_NETWORK,
        "MODEL_OUTPUT_INVALID" => &ERROR_MODEL,
        "STORAGE_ERROR"
        | "IO_ERROR"
        | "DB_INCOMPATIBLE"
        | "DB_UPGRADE_REQUIRED"
        | "READ_ONLY_RECOVERY" => &ERROR_STORAGE,
        "CANCELLED" | "DEADLINE_EXCEEDED" => &ERROR_STOPPED,
        code if code.starts_with("CLIENT_") => &ERROR_CLIENT,
        _ => &ERROR_INTERNAL,
    }
}

known! {
    "about.description" = "A local, relation-first knowledge space: typed relations with immutable history, offline by default.";

    // The words of the built-in relation vocabulary, as a person reads them
    "type.is_a" = "Is a";
    "type.part_of" = "Part of";
    "type.depends_on" = "Depends on";
    "type.precedes" = "Precedes";
    "type.located_in" = "Located in";
    "type.has_property" = "Has property";
    "role.instance" = "Instance";
    "role.class" = "Class";
    "role.part" = "Part";
    "role.whole" = "Whole";
    "role.dependent" = "Dependent";
    "role.dependency" = "Dependency";
    "role.earlier" = "Earlier";
    "role.later" = "Later";
    "role.located" = "Located";
    "role.location" = "Location";
    "role.subject" = "Subject";
    "role.property" = "Property";
    "role.value" = "Value";
    "modality.planned" = "Planned";
    "modality.possible" = "Possible";
    "modality.counterfactual" = "Counterfactual";
    "modality.quoted" = "Quoted";
    "status.active" = "Active";
    "status.proposed" = "Proposed";
    "status.withdrawn" = "Withdrawn";
    "status.rejected" = "Rejected";
    "status.superseded" = "Superseded";
    "status.none" = "No assertion";

    // Notes about MCP clients
    "clients.protocol" = "Huda speaks MCP 2026-07-28, and with clients that open with `initialize` also 2025-11-25, 2025-06-18 and 2024-11-05. An entry in a client's file does not show that the client works. Its row shows that after its first tool call.";
    "clients.other" = "Other MCP client";
    "clients.name.chatgpt" = "ChatGPT desktop and Codex";
    "clients.name.vs_code" = "VS Code with Copilot";
    "clients.name.chatgpt_web" = "ChatGPT chat";
    "clients.name.claude_web" = "claude.ai, Cowork and Claude mobile";
    "clients.note.claude_desktop" = "Close it first: it writes this file back while it runs.";
    "clients.note.codex" = "Their local agent only, not ChatGPT web chats.";
    "clients.note.claude_code" = "Connected through its own command, which keeps its file consistent.";
    "clients.note.vs_code" = "The default profile only. Paste the entry into any other profile.";
    "clients.note.other" = "Paste this into any client that can start a local server.";
    "clients.note.chatgpt" = "Needs a public server, and Huda stays on this computer. Use ChatGPT desktop instead.";
    "clients.note.claude_web" = "Needs a public server, and Huda stays on this computer. Use Claude Desktop instead.";
    "clients.note.hosted" = "Needs a public server, and Huda stays on this computer.";

    // Errors of the profile, the Core and the secret store
    "error.denied" = "Operation is not authorized";
    "error.not_found" = "No authorized object matches";
    "error.conflict" = "Refresh state and retry with its current version";
    "error.io" = "Local I/O operation failed";
    "error.storage" = "Database operation failed; no automatic repair was attempted";
    "error.network" = "Approved request failed or exceeded its deadline";
    "error.json" = "Malformed or unsupported JSON structure";
    "error.home" = "The home folder is unavailable";
    "error.profile.folder" = "Profile must be a real private directory";
    "error.profile.mode" = "Profile must be owned by the user with mode 0700";
    "error.profile.file" = "Managed file is not a regular file";
    "error.profile.file_mode" = "Managed file has unsafe owner, links or permissions";
    "error.profile.lease" = "The profile filesystem cannot provide a safe exclusive lease";
    "error.profile.path_length" = "Profile path is too long for private Unix IPC";
    "error.core.owned" = "Another core owns this profile";
    "error.core.helper_missing" = "The packaged huda helper is missing beside the desktop executable";
    "error.core.helper_unsafe" = "The packaged helper must be a regular executable";
    "error.core.not_stopped" = "The Core did not stop in time; try again";
    "error.core.closed" = "Core closed the request";
    "error.core.versions" = "Core/helper versions are incompatible";
    "error.core.envelope" = "Invalid Core response envelope";
    "error.core.socket" = "Private Core socket is not ready";
    "error.core.pipe" = "Private Core pipe is not ready";
    "error.core.too_large" = "JSON response exceeds the byte limit";
    "error.core.full" = "Core job capacity is full";
    "error.cancelled" = "Request was cancelled; committed transactions are not rolled back";
    "error.cancelled.early" = "Request was cancelled before dispatch";
    "error.credentials.required" = "Valid credentials are required";
    "error.credentials.initialized" = "Profile is already initialized; credentials were not overwritten. If a credential is missing, run huda credentials restore";
    "error.secrets.refused_read" = "The OS secret store refused access to Huda's credential. Unlock it, or allow Huda when the system asks, then try again";
    "error.secrets.refused_save" = "The OS secret store refused to save Huda's credential. Unlock it, or allow Huda when the system asks, then try again";
    "error.secrets.failed_read" = "The OS secret store could not read Huda's credential. Make sure it is running and unlocked, then try again";
    "error.secrets.failed_save" = "The OS secret store could not save Huda's credential. Make sure it is running and unlocked, then try again";
    "error.secrets.unavailable" = "No OS secret store is available in this session, and Huda keeps credentials nowhere else. Use the macOS Keychain, Windows Credential Manager, or on Linux a Secret Service such as GNOME Keyring or KWallet";
    "error.database.unreadable" = "Existing database could not be read safely; no repair or wipe was attempted";
    "error.database.versions" = "Database identity/version is incompatible; it was not modified";
    "error.database.upgrade" = "An earlier Huda made this profile, and nothing was changed. Upgrade it with huda upgrade, or with Upgrade Profile in the desktop; both keep a backup";
    "error.database.damaged" = "Database integrity check failed; no automatic repair or deletion is allowed";
    "error.policy_changed" = "Policy changed; start a new operation";

    // Errors of the desktop itself
    "error.setup.initialize" = "Initialize Profile did not complete. Run huda init in a terminal to see why; do not delete an existing profile";
    "error.setup.restore" = "Restore Access did not complete. Run huda credentials restore in a terminal to see why; do not delete an existing profile";
    "error.setup.upgrade" = "Upgrade Profile did not complete. Run huda upgrade in a terminal to see why; do not delete an existing profile";
    "error.tray.menu" = "Cannot create the desktop tray menu";
    "error.tray.backend" = "No usable desktop tray backend; the window remains accessible";
    "error.menu" = "Cannot create the application menu";
    "error.login.unicode" = "Autostart requires a Unicode executable path";
    "error.login.path" = "Autostart executable must be an absolute path without control characters";
    "error.login.move" = "Move Huda.app to Applications before enabling launch at login";
    "error.login.escapes" = "Autostart path contains unsupported desktop-entry escape characters";
    "error.login.remote" = "Login launch must point to a local Windows installation";
    "error.login.quotes" = "Login launch path cannot contain quotation marks";
    "error.login.xdg" = "auto-launch 0.6 does not support a custom XDG_CONFIG_HOME; no login entry was changed";
    "error.login.configure" = "Cannot configure this user's login registration";
    "error.login.rejected" = "OS rejected login registration";
    "error.login.not_removed" = "OS rejected removal of login registration";
    "error.login.status" = "OS login-registration status is unavailable";
    "error.login.state" = "OS registration did not reach the requested state";

    // Errors of connecting a client
    "error.client.form" = "This client's file is not in the expected form, so it was left as it was";
    "error.client.by_hand" = "Huda does not change this client by itself here; paste its entry by hand";
    "error.client.absent" = "This client is not on this computer, so nothing was written for it";
    "error.client.unicode" = "A client's entry needs a Unicode path to Huda";
    "error.client.path" = "A client's entry needs an absolute path to Huda without control characters";
    "error.client.move" = "Move Huda.app to Applications before connecting a client";
    "error.client.unread" = "The change could not be read back from this client's file";
    "error.client.running" = "Quit this client first: it would undo the change when it next saves";
    "error.client.unsafe" = "This client's file cannot be changed safely, so it was left as it was";
    "error.client.size" = "This client's file is not a regular file of a sensible size";
    "error.client.changed" = "This client's file changed while it was being edited, so it was left alone; try again";
    "error.client.command" = "The client's own command is missing or failed; nothing was changed by Huda";
    "error.client.command_half" = "The client's own command removed the old entry and then failed to add the new one; connect again, or paste the command by hand";
    "error.client.command_elsewhere" = "The client's own command reported success, but its entry is not in the file that Huda reads; the client may keep its configuration in another folder";
}

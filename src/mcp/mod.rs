//! MCP over stdio. JSON framing adapts to authenticated IPC; it owns no database. Huda speaks
//! `MCP_VERSION`, in which every request names its version. Clients that still open a connection
//! with `initialize` are served the same catalog by the same handlers.
pub mod clients;

use crate::api::contracts;
use crate::error::{Error, Result};
use crate::runtime::{framing, ipc::Client};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io::BufRead;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};

/// The published versions that open with `initialize` and that Huda serves, newest first.
/// 2025-03-26 is left out: it obliges a server to take batches, and Huda takes none.
pub const HANDSHAKE_VERSIONS: [&str; 3] = ["2025-11-25", "2025-06-18", "2024-11-05"];

const INSTRUCTIONS: &str = "Huda is relation-first. Evidence is optional, origin and authorization are not. External access requires prior independent consent. Persistent inference is disabled.";

/// How a request says which version it speaks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Form {
    /// In its own metadata: `MCP_VERSION`.
    Stateless,
    /// Once for the whole connection, with `initialize`: one of `HANDSHAKE_VERSIONS`.
    Handshake,
}

pub fn request_meta() -> Value {
    json!({"io.modelcontextprotocol/protocolVersion":crate::MCP_VERSION,"io.modelcontextprotocol/clientInfo":{"name":"Huda","version":crate::VERSION},"io.modelcontextprotocol/clientCapabilities":{}})
}
fn server_info() -> Value {
    json!({"name":"Huda","version":crate::VERSION})
}
fn rpc_error(id: Value, code: i64, message: &str, data: Option<Value>) -> Value {
    let mut error = json!({"code":code,"message":message});
    if let Some(data) = data {
        error["data"] = data;
    }
    json!({"jsonrpc":"2.0","id":id,"error":error})
}
fn valid_id(id: &Value) -> bool {
    id.is_string() || id.is_i64() || id.is_u64()
}
/// Protocol validation is deterministic and independent of domain implementation. `opened` tells
/// whether this connection was opened with `initialize`: only then may a request leave out its
/// version. One that names a version is held to it all the same.
fn validate(request: &Value, opened: bool) -> std::result::Result<Form, Value> {
    let id = request.get("id").cloned().unwrap_or(Value::Null);
    if request.get("jsonrpc").and_then(Value::as_str) != Some("2.0")
        || !request.get("method").is_some_and(Value::is_string)
        || !valid_id(&id)
    {
        return Err(rpc_error(
            Value::Null,
            -32600,
            "Invalid JSON-RPC request",
            None,
        ));
    }
    if request["method"] == "initialize" {
        return if request["params"]["protocolVersion"].is_string() {
            Ok(Form::Handshake)
        } else {
            let message = "initialize must name a protocol version";
            Err(rpc_error(id, -32602, message, None))
        };
    }
    let meta = request.pointer("/params/_meta").and_then(Value::as_object);
    let names_a_version =
        meta.is_some_and(|meta| meta.contains_key("io.modelcontextprotocol/protocolVersion"));
    if opened && !names_a_version {
        return Ok(Form::Handshake);
    }
    let Some(meta) = meta else {
        return Err(rpc_error(
            id,
            -32602,
            "Required per-request MCP metadata is missing",
            None,
        ));
    };
    let Some(version) = meta
        .get("io.modelcontextprotocol/protocolVersion")
        .and_then(Value::as_str)
    else {
        return Err(rpc_error(
            id,
            -32602,
            "Protocol version metadata is required",
            None,
        ));
    };
    if version != crate::MCP_VERSION {
        return Err(rpc_error(
            id,
            -32022,
            "Unsupported protocol version",
            Some(json!({"supported":[crate::MCP_VERSION],"requested":version})),
        ));
    }
    if !meta
        .get("io.modelcontextprotocol/clientCapabilities")
        .is_some_and(Value::is_object)
    {
        return Err(rpc_error(
            id,
            -32602,
            "Client capability metadata must be an object",
            None,
        ));
    }
    Ok(Form::Stateless)
}
/// Whether `validate` answered with its refusal of another protocol version.
fn refuses_version(error: &Value) -> bool {
    error["error"]["code"] == -32022
}
/// The catalog. The versions with a handshake take an output schema only for an object, so a tool
/// that returns something else, or does not say, goes without. They also want an object for each
/// property, and a client refuses the whole list over one `true`, which means the same as `{}`.
fn catalog(form: Form) -> Vec<Value> {
    let mut tools = contracts::tools();
    if form == Form::Handshake {
        for tool in tools.iter_mut().filter_map(Value::as_object_mut) {
            if tool["outputSchema"]["type"] != "object" {
                tool.remove("outputSchema");
            }
            for schema in ["inputSchema", "outputSchema"] {
                let schema = tool.get_mut(schema).and_then(Value::as_object_mut);
                let properties = schema.and_then(|schema| schema.get_mut("properties"));
                let properties = properties.and_then(Value::as_object_mut);
                for property in properties.into_iter().flat_map(|map| map.values_mut()) {
                    if *property == true {
                        *property = json!({});
                    }
                }
            }
        }
    }
    tools
}
/// What a tool call returns. The text always holds the whole result. The versions with a handshake
/// take structured content only if it is an object, and their clients check it against the output
/// schema also for an error, which would hide Huda's own message behind theirs.
fn call_result(outcome: Result<Value>, form: Form) -> Value {
    let (value, is_error) = match outcome {
        Ok(value) => (value, false),
        Err(error) => (json!({"code":error.code,"message":error.message}), true),
    };
    let mut result =
        json!({"content":[{"type":"text","text":value.to_string()}],"isError":is_error});
    if form == Form::Stateless || (value.is_object() && !is_error) {
        result["structuredContent"] = value;
    }
    result
}
/// `form` is what `validate` found for this request.
fn handle(request: Value, form: Form, client: &Client, cancelled: Arc<AtomicBool>) -> Value {
    let id = request["id"].clone();
    let mut result = match (request["method"].as_str().unwrap_or(""), form) {
        // A client that asks for a version Huda does not serve is offered the newest one that
        // opens this way. It goes on with that one or leaves.
        ("initialize", Form::Handshake) => {
            let asked = request["params"]["protocolVersion"].as_str();
            let version = HANDSHAKE_VERSIONS
                .into_iter()
                .find(|version| Some(*version) == asked)
                .unwrap_or(HANDSHAKE_VERSIONS[0]);
            json!({"protocolVersion":version,"capabilities":{"tools":{}},"serverInfo":server_info(),"instructions":INSTRUCTIONS})
        }
        ("ping", Form::Handshake) => json!({}),
        // DiscoverResult and ListToolsResult require cacheScope and ttlMs in 2026-07-28.
        // The catalog is static and contains no caller data, but it is served only to
        // this authenticated local process, so it is declared private and immediately stale.
        ("server/discover", Form::Stateless) => {
            json!({"supportedVersions":[crate::MCP_VERSION],"capabilities":{"tools":{}},"cacheScope":"private","ttlMs":0,"instructions":INSTRUCTIONS})
        }
        ("tools/list", _) => {
            if request["params"]
                .get("cursor")
                .is_some_and(|v| !v.is_null())
            {
                return rpc_error(id, -32602, "This bounded catalog has no cursor", None);
            }
            let mut result = json!({"tools":catalog(form)});
            if form == Form::Stateless {
                result["cacheScope"] = "private".into();
                result["ttlMs"] = 0.into();
            }
            result
        }
        ("tools/call", _) => {
            let Some(name) = request.pointer("/params/name").and_then(Value::as_str) else {
                return rpc_error(id, -32602, "Tool name is required", None);
            };
            let Some(operation) = contracts::tool_operation(name) else {
                return rpc_error(id, -32602, "Tool is not in the Huda catalog", None);
            };
            let arguments = request
                .pointer("/params/arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            if !arguments.is_object() {
                return rpc_error(id, -32602, "Tool arguments must be an object", None);
            }
            call_result(
                client.invoke_cancelled(operation, arguments, cancelled),
                form,
            )
        }
        _ => {
            return rpc_error(
                id,
                -32601,
                "Huda offers MCP tools only; this method is not supported",
                None,
            );
        }
    };
    if form == Form::Stateless {
        result["resultType"] = "complete".into();
        result["_meta"] = json!({"io.modelcontextprotocol/serverInfo":server_info()});
    }
    json!({"jsonrpc":"2.0","id":id,"result":result})
}

/// The next message, or the answer to a line that holds none. One bad line ends neither the
/// connection nor the other requests in flight; only a failed read does.
fn next_message(input: &mut impl BufRead) -> Result<Option<std::result::Result<Value, Value>>> {
    let frame = match framing::read_frame(input, crate::MAX_MESSAGE_BYTES) {
        Ok(None) => return Ok(None),
        Ok(Some(frame)) => frame,
        Err(error) if error.code == "LIMIT_EXCEEDED" => {
            framing::skip_frame(input)?;
            let message = "Message exceeds the Huda byte bound";
            return Ok(Some(Err(rpc_error(Value::Null, -32600, message, None))));
        }
        Err(error) if error.code == "INVALID_INPUT" => {
            return Ok(Some(Err(rpc_error(
                Value::Null,
                -32700,
                "Parse error",
                None,
            ))));
        }
        Err(error) => return Err(error),
    };
    Ok(Some(match serde_json::from_slice::<Value>(&frame) {
        Ok(message) if message.is_object() => Ok(message),
        // A batch, or a bare value. Neither is a notification, so it gets an answer.
        Ok(_) => Err(rpc_error(
            Value::Null,
            -32600,
            "A message must be one JSON object",
            None,
        )),
        Err(_) => Err(rpc_error(Value::Null, -32700, "Parse error", None)),
    }))
}

/// Serves one client. `observer` notes what was seen of a client that named itself; it never
/// decides what is served, and no request content reaches it.
pub fn stdio(client: Client, observer: Option<clients::Observer>) -> Result<()> {
    let stdin = std::io::stdin();
    let mut input = stdin.lock();
    let output = Arc::new(Mutex::new(std::io::stdout()));
    let active: Arc<Mutex<BTreeMap<String, Arc<AtomicBool>>>> =
        Arc::new(Mutex::new(BTreeMap::new()));
    let mut workers: Vec<std::thread::JoinHandle<()>> = Vec::new();
    let mut opened = false;
    let outcome = (|| -> Result<()> {
        while let Some(message) = next_message(&mut input)? {
            let request = match message {
                Ok(request) => request,
                Err(answer) => {
                    write(&output, &answer)?;
                    continue;
                }
            };
            if request.get("id").is_none() {
                if request["jsonrpc"] == "2.0"
                    && request["method"] == "notifications/cancelled"
                    && let Some(id) = request
                        .pointer("/params/requestId")
                        .filter(|id| valid_id(id))
                    && let Some(flag) = active
                        .lock()
                        .map_err(|_| {
                            Error::new("INTERNAL_ERROR", "MCP cancellation state unavailable")
                        })?
                        .get(&id.to_string())
                {
                    flag.store(true, Ordering::Release);
                }
                // Never execute tool calls delivered as notifications. Notifications get no response.
                continue;
            }
            let form = match validate(&request, opened) {
                Ok(form) => form,
                Err(error) => {
                    if refuses_version(&error)
                        && let Some(observer) = &observer
                    {
                        observer.refused();
                    }
                    write(&output, &error)?;
                    continue;
                }
            };
            opened |= request["method"] == "initialize";
            if let Some(observer) = &observer {
                match request["method"].as_str() {
                    Some("tools/call") => observer.used(),
                    Some("initialize" | "server/discover") => observer.opened(),
                    _ => {}
                }
            }
            let key = request["id"].to_string();
            let flag = Arc::new(AtomicBool::new(false));
            {
                let mut active = active
                    .lock()
                    .map_err(|_| Error::new("INTERNAL_ERROR", "MCP request state unavailable"))?;
                if active.contains_key(&key) || active.len() >= 8 {
                    write(
                        &output,
                        &rpc_error(
                            request["id"].clone(),
                            -32000,
                            "Duplicate request ID or MCP backpressure",
                            None,
                        ),
                    )?;
                    continue;
                }
                active.insert(key.clone(), flag.clone());
            }
            // Reap completed handles so a long-lived MCP host does not grow an unbounded list.
            let mut index = 0;
            while index < workers.len() {
                if workers[index].is_finished() {
                    let worker = workers.swap_remove(index);
                    let _ = worker.join();
                } else {
                    index += 1;
                }
            }
            let client = client.clone();
            let active = active.clone();
            let output = output.clone();
            workers.push(std::thread::spawn(move || {
                let id = request["id"].clone();
                // A panicking handler still answers its request and frees its slot below.
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    handle(request, form, &client, flag.clone())
                }))
                .unwrap_or_else(|_| rpc_error(id, -32603, "Internal error", None));
                if !flag.load(Ordering::Acquire) {
                    let _ = write(&output, &result);
                }
                if let Ok(mut active) = active.lock() {
                    active.remove(&key);
                }
            }));
        }
        Ok(())
    })();
    if let Ok(active) = active.lock() {
        for flag in active.values() {
            flag.store(true, Ordering::Release);
        }
    }
    for worker in workers {
        let _ = worker.join();
    }
    outcome
}
fn write(output: &Arc<Mutex<std::io::Stdout>>, value: &Value) -> Result<()> {
    let mut writer = output
        .lock()
        .map_err(|_| Error::new("INTERNAL_ERROR", "MCP output stream unavailable"))?;
    if serde_json::to_vec(value)?.len() + 1 > crate::MAX_MESSAGE_BYTES {
        return framing::write_frame(
            &mut *writer,
            &rpc_error(
                value["id"].clone(),
                -32000,
                "Response exceeds the Huda byte bound",
                None,
            ),
            crate::MAX_MESSAGE_BYTES,
        );
    }
    framing::write_frame(&mut *writer, value, crate::MAX_MESSAGE_BYTES)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_bad_line_is_answered_and_the_next_message_is_read() {
        let mut input = Vec::new();
        input.extend_from_slice(b"\n\xff\n{broken\n[{\"id\":1}]\n7\n");
        input.extend(std::iter::repeat_n(b'x', crate::MAX_MESSAGE_BYTES + 24));
        input.extend_from_slice(b"\n{\"id\":2}\n");
        let mut input = std::io::BufReader::new(std::io::Cursor::new(input));
        for code in [-32700, -32700, -32700, -32600, -32600, -32600] {
            let answer = next_message(&mut input).unwrap().unwrap().unwrap_err();
            assert_eq!(answer["error"]["code"], code);
            assert!(answer["id"].is_null());
        }
        let message = next_message(&mut input).unwrap().unwrap().unwrap();
        assert_eq!(message["id"], 2);
        assert!(next_message(&mut input).unwrap().is_none());
    }
    #[test]
    fn stateless_metadata_is_required() {
        assert!(
            validate(
                &json!({"jsonrpc":"2.0","id":1,"method":"tools/list","params":{}}),
                false
            )
            .is_err()
        );
        let complete =
            json!({"jsonrpc":"2.0","id":1,"method":"tools/list","params":{"_meta":request_meta()}});
        assert_eq!(validate(&complete, false).unwrap(), Form::Stateless);
    }
    #[test]
    fn discover_and_catalog_results_carry_schema_required_fields() {
        // server/discover and tools/list never reach IPC, so an unreachable profile is fine.
        let directory = tempfile::tempdir().unwrap();
        let client = Client::new(
            crate::runtime::Profile::new(directory.path().join("profile")).unwrap(),
            "mcp",
            false,
        );
        for method in ["server/discover", "tools/list"] {
            let request =
                json!({"jsonrpc":"2.0","id":7,"method":method,"params":{"_meta":request_meta()}});
            let response = handle(
                request,
                Form::Stateless,
                &client,
                Arc::new(AtomicBool::new(false)),
            );
            let result = &response["result"];
            assert_eq!(response["id"], 7, "{method}");
            assert_eq!(result["resultType"], "complete", "{method}");
            assert_eq!(result["cacheScope"], "private", "{method}");
            assert_eq!(result["ttlMs"], 0, "{method}");
            assert_eq!(
                result["_meta"]["io.modelcontextprotocol/serverInfo"]["name"],
                "Huda"
            );
        }
        let discover = handle(
            json!({"jsonrpc":"2.0","id":"d","method":"server/discover","params":{"_meta":request_meta()}}),
            Form::Stateless,
            &client,
            Arc::new(AtomicBool::new(false)),
        );
        assert_eq!(
            discover["result"]["supportedVersions"],
            json!([crate::MCP_VERSION])
        );
        assert!(discover["result"]["capabilities"]["tools"].is_object());
        let tools = handle(
            json!({"jsonrpc":"2.0","id":"t","method":"tools/list","params":{"_meta":request_meta()}}),
            Form::Stateless,
            &client,
            Arc::new(AtomicBool::new(false)),
        );
        let tools = tools["result"]["tools"].as_array().unwrap();
        assert!(!tools.is_empty());
        for tool in tools {
            assert_eq!(tool["inputSchema"]["type"], "object", "{}", tool["name"]);
        }
        assert!(!client.profile.database().exists());
    }
    #[test]
    fn a_connection_that_opens_with_initialize_gets_the_same_tools() {
        let directory = tempfile::tempdir().unwrap();
        let client = Client::new(
            crate::runtime::Profile::new(directory.path().join("profile")).unwrap(),
            "mcp",
            false,
        );
        let ask = |method: &str, params: Value| {
            let request = json!({"jsonrpc":"2.0","id":7,"method":method,"params":params});
            let form = validate(&request, true).unwrap();
            assert_eq!(form, Form::Handshake, "{method}");
            handle(request, form, &client, Arc::new(AtomicBool::new(false)))
        };
        let offered = |asked: &str| {
            let hello = json!({"protocolVersion":asked,"capabilities":{},"clientInfo":{}});
            ask("initialize", hello)["result"].clone()
        };
        for version in HANDSHAKE_VERSIONS {
            assert_eq!(offered(version)["protocolVersion"], version);
        }
        // A batch is part of 2025-03-26, and 2026-07-28 has no initialize.
        for other in ["2025-03-26", crate::MCP_VERSION, "1999-01-01", ""] {
            assert_eq!(offered(other)["protocolVersion"], HANDSHAKE_VERSIONS[0]);
        }
        let hello = offered("2025-06-18");
        assert_eq!(hello["serverInfo"]["name"], "Huda");
        assert!(hello["capabilities"]["tools"].is_object());
        assert_eq!(ask("ping", json!({}))["result"], json!({}));
        assert_eq!(ask("server/discover", json!({}))["error"]["code"], -32601);

        // `_meta` may hold other things, such as a progress token.
        let listed = ask("tools/list", json!({"_meta":{"progressToken":1}}))["result"].clone();
        assert_eq!(listed.as_object().unwrap().len(), 1, "{listed}");
        let (now, before) = (contracts::tools(), listed["tools"].as_array().unwrap());
        assert_eq!(now.len(), before.len());
        let mut without = Vec::new();
        for (now, before) in now.iter().zip(before) {
            for field in ["name", "description", "annotations"] {
                assert_eq!(now[field], before[field]);
            }
            for schema in ["inputSchema", "outputSchema"] {
                let Some(before) = before.get(schema) else {
                    continue;
                };
                let mut same = now[schema].clone();
                if let Some(properties) = same.get_mut("properties") {
                    for (name, property) in properties.as_object_mut().unwrap() {
                        assert!(before["properties"][name].is_object(), "{name}");
                        if *property == true {
                            *property = json!({});
                        }
                    }
                }
                assert_eq!(before, &same, "{}", now["name"]);
            }
            match before.get("outputSchema") {
                Some(schema) => assert_eq!(schema["type"], "object", "{}", now["name"]),
                None => without.push(now["name"].as_str().unwrap()),
            }
        }
        let other = [
            "get_knowledge_providers",
            "huda_status",
            "list_relation_types",
            "upsert_entity",
        ];
        assert_eq!(without, other);
        assert!(!client.profile.database().exists());
    }
    #[test]
    fn older_clients_get_structured_content_only_where_they_can_check_it() {
        let refused = || Err(Error::new("PERMISSION_DENIED", "No"));
        for (outcome, form, structured) in [
            (Ok(json!({"a":1})), Form::Handshake, true),
            (Ok(json!([1])), Form::Handshake, false),
            (refused(), Form::Handshake, false),
            (Ok(json!([1])), Form::Stateless, true),
            (refused(), Form::Stateless, true),
        ] {
            let failed = outcome.is_err();
            let result = call_result(outcome, form);
            let text = result["content"][0]["text"].as_str().unwrap();
            let value: Value = serde_json::from_str(text).unwrap();
            assert_eq!(result["isError"], failed);
            assert_eq!(failed, value["code"] == "PERMISSION_DENIED");
            let expected = structured.then_some(&value);
            assert_eq!(result.get("structuredContent"), expected, "{form:?}");
        }
    }
    #[test]
    fn no_silent_protocol_fallback() {
        let request = |method: &str, params: Value| json!({"jsonrpc":"2.0","id":1,"method":method,"params":params});
        let code = |request: &Value, opened: bool| {
            let error = validate(request, opened).unwrap_err();
            assert_eq!(refuses_version(&error), error["error"]["code"] == -32022);
            error["error"]["code"].as_i64().unwrap()
        };
        // Nothing of the older form is served to a connection that was not opened in it.
        for method in ["tools/list", "tools/call", "ping"] {
            assert_eq!(code(&request(method, json!({})), false), -32602);
        }
        for params in [json!({}), json!({"protocolVersion":1}), json!(null)] {
            assert_eq!(code(&request("initialize", params), false), -32602);
        }
        // A request that names its version is held to it, however the connection was opened.
        let mut metadata = request_meta();
        metadata["io.modelcontextprotocol/protocolVersion"] = "2025-11-25".into();
        let other = request("tools/list", json!({"_meta":metadata}));
        let same = request("tools/list", json!({"_meta":request_meta()}));
        for opened in [false, true] {
            assert_eq!(code(&other, opened), -32022);
            assert_eq!(validate(&same, opened).unwrap(), Form::Stateless);
        }
    }
}

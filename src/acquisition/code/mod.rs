//! Optional, explicit-input syntax adapter. No watcher, index, file scan or graph store.
pub mod parser;
pub mod semantics;
use crate::acquisition::admission::{ExtractedData, StructuredAssertion};
use crate::error::{Error, Result, require};
use crate::relation::*;
use std::collections::BTreeMap;
pub const SUPPORTED_LANGUAGES: &[&str] = &[
    "typescript",
    "tsx",
    "javascript",
    "jsx",
    "go",
    "python",
    "rust",
    "java",
    "c",
    "cpp",
    "html",
    "css",
    "csharp",
    "kotlin",
    "ruby",
    "php",
    "swift",
    "dart",
    "markdown",
    "bash",
    "json",
];

/// This conservative mapping publishes only syntactic definition membership. Parsed call,
/// inheritance and reference candidates are NOT promoted to accepted cross-file facts. An error
/// of `checkpoint` ends the extraction.
pub fn extract(
    source: &str,
    language: &str,
    path: &str,
    namespace: &str,
    checkpoint: &dyn Fn() -> Result<()>,
) -> Result<ExtractedData> {
    require(
        source.len() <= 262_144,
        "LIMIT_EXCEEDED",
        "Explicit code input exceeds the parser bound",
    )?;
    identifier(namespace)?;
    crate::relation::text(path, 1024)?;
    require(
        !path.starts_with('/')
            && !path.contains('\\')
            && !path.contains(':')
            && path
                .split('/')
                .all(|p| !p.is_empty() && p != "." && p != ".."),
        "INVALID_INPUT",
        "Code path must be a normalized relative path, not a filesystem capability",
    )?;
    require(
        parser::languages::get_language(language).is_some(),
        "ADAPTER_UNAVAILABLE",
        "Language is not supported by this optional parser",
    )?;
    let tree = parser::treesitter::parse_tree(source, language).map_err(|_| {
        Error::new(
            "SOURCE_FAILED",
            "Code parsing failed or exceeded its deadline",
        )
    })?;
    require(
        !tree.root_node().has_error(),
        "SOURCE_FAILED",
        "Malformed code is not qualified for automatic syntactic publication",
    )?;
    let nodes = parser::treesitter::extract_nodes_from_tree(&tree, source, language, checkpoint)?;
    let file = EntityInput {
        namespace: namespace.into(),
        kind: "code_file".into(),
        canonical_key: bounded_key(format!("{language}:{path}"), language, "file"),
        name: clip(path, 512).into(),
        aliases: vec![],
    };
    let file_id = file.id()?;
    let mut data = ExtractedData {
        entities: vec![file],
        assertions: vec![],
    };
    let mut seen = std::collections::BTreeSet::new();
    let mut twins = BTreeMap::new();
    for node in nodes {
        require(
            data.assertions.len() < 500,
            "LIMIT_EXCEEDED",
            "Too many definitions in one code capture",
        )?;
        let mut name = node.qualified_name.as_deref().unwrap_or(&node.name);
        // An inline route handler has no name of its own. The parser calls it `GET /x#L12`, after
        // the line it is in.
        let line = format!("#L{}", node.start_line);
        if node.node_type == "function" {
            name = name.trim_suffix(line.as_str());
        }
        let twin = (
            node.node_type.clone(),
            name.to_owned(),
            node.signature.clone(),
        );
        // The parser can report one definition twice.
        if !seen.insert((twin.clone(), node.start_line, node.end_line)) {
            continue;
        }
        // The signature prevents label-only identity. Definitions that are alike in all of this
        // are counted in their order: a line number would give every symbol below an edit a new
        // identity.
        let ordinal = twins.entry(twin).or_insert(0u32);
        let discriminator = stable_id("sig", &(&node.signature, *ordinal))?;
        *ordinal += 1;
        // Entity bounds apply per symbol, not per file: a long name (a setext heading, say) is
        // shortened for display and an oversized key is digested. Keys that fit are unchanged.
        let canonical_key = bounded_key(
            format!(
                "{language}:{path}:{}:{name}:{discriminator}",
                node.node_type
            ),
            language,
            &node.node_type,
        );
        let entity = EntityInput {
            namespace: namespace.into(),
            kind: "code_symbol".into(),
            canonical_key,
            name: clip(name, 512).into(),
            aliases: vec![],
        };
        // A symbol that still cannot be an entity (an empty name) is not publishable alone.
        let Ok(id) = entity.id() else {
            continue;
        };
        let relation = RelationInput {
            relation_type: "code:DEFINED_IN@1".into(),
            roles: BTreeMap::from([
                (
                    "symbol".into(),
                    vec![RoleValue::Entity {
                        entity_id: id.clone(),
                    }],
                ),
                (
                    "file".into(),
                    vec![RoleValue::Entity {
                        entity_id: file_id.clone(),
                    }],
                ),
            ]),
            qualifiers: BTreeMap::new(),
            polarity: Polarity::Positive,
            modality: Modality::Asserted,
            condition: Default::default(),
            valid_time: None,
        };
        data.entities.push(entity);
        data.assertions.push(StructuredAssertion {
            anchor: id,
            relation,
            evidence: vec![],
            epistemic_kind: EpistemicKind::Extracted,
        });
    }
    data.validate_bounds()?;
    Ok(data)
}
/// A canonical key within the entity bound; only keys that would not fit are digested.
fn bounded_key(key: String, language: &str, kind: &str) -> String {
    if key.len() <= 1024 {
        key
    } else {
        format!("{language}:{kind}:digest:{}", sha256_hex(key.as_bytes()))
    }
}
/// The longest prefix of `text` within `max` bytes that ends on a character boundary.
fn clip(text: &str, max: usize) -> &str {
    let mut end = text.len().min(max);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}
/// Register this version through the ordinary privileged registry handler before admission.
pub fn definition_type() -> RelationType {
    RelationType{name:"code:DEFINED_IN".into(),version:1,description:"A syntactic symbol definition belongs to this explicitly captured code file. No runtime call or dependency inference.".into(),roles:BTreeMap::from([
        ("symbol".into(),RoleSpec{entity_kinds:["code_symbol".into()].into(),literal_types:Default::default(),min:1,max:1,ordered:false}),
        ("file".into(),RoleSpec{entity_kinds:["code_file".into()].into(),literal_types:Default::default(),min:1,max:1,ordered:false}),
    ]),qualifiers:Default::default(),traversals:vec![Traversal{from_role:"symbol".into(),to_role:"file".into(),bidirectional:false}],allow_conditions:false,allow_negation:false,allow_valid_time:false}
}
#[cfg(test)]
mod tests {
    use super::*;
    fn extract(source: &str, language: &str, path: &str, namespace: &str) -> Result<ExtractedData> {
        super::extract(source, language, path, namespace, &|| Ok(()))
    }
    #[test]
    fn an_extraction_ends_when_its_job_does() {
        // Each of these reads the whole file again, which took minutes for a file of this size.
        let assigned = "a.b=()=>0;".repeat(20_000);
        let declared = format!(
            "function f(){{const {};}}",
            vec!["a=()=>0"; 20_000].join(",")
        );
        for source in [assigned, declared] {
            let checks = std::cell::Cell::new(0);
            let checkpoint = || {
                checks.set(checks.get() + 1);
                require(checks.get() < 20, "CANCELLED", "Operation was cancelled")
            };
            let error =
                super::extract(&source, "javascript", "m.js", "repo", &checkpoint).unwrap_err();
            assert_eq!(error.code, "CANCELLED");
            assert_eq!(checks.get(), 20);
        }
    }
    #[test]
    fn no_filesystem_capability() {
        for p in ["../secret", "/secret", "C:/secret", "x\\y"] {
            assert!(extract("fn f() {}", "rust", p, "code-test").is_err());
        }
    }
    #[test]
    fn syntax_is_an_ordinary_relation() {
        let data = extract("fn f() {}", "rust", "src/main.rs", "code-test").unwrap();
        assert!(!data.assertions.is_empty());
        assert!(
            data.assertions
                .iter()
                .all(|a| a.relation.relation_type == "code:DEFINED_IN@1" && a.evidence.is_empty())
        );
    }
    /// Name and key of every symbol, in the order of the file.
    fn symbols(source: &str, language: &str) -> Vec<(String, String)> {
        let data = extract(source, language, "src/m", "repo").unwrap();
        let symbols = data.entities.into_iter().skip(1);
        symbols.map(|e| (e.name, e.canonical_key)).collect()
    }
    #[test]
    fn a_symbol_keeps_its_identity_when_the_file_around_it_changes() {
        let python = "class A:\n    def m(self):\n        return 1\n\ndef f():\n    pass\n\ndef f():\n    pass\n";
        let before = symbols(python, "python");
        let names: Vec<_> = before.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(names, ["A", "A.m", "f", "f"]);
        // The two alike are two symbols.
        let keys: std::collections::BTreeSet<_> = before.iter().collect();
        assert_eq!(keys.len(), 4);
        let edited = format!("# A new first line.\nimport os\n\n{python}\ndef g():\n    pass\n")
            .replace("return 1", "value = 1\n        return value");
        let after = symbols(&edited, "python");
        assert_eq!(after[..4], before);
        assert_eq!(after[4].0, "g");
        // Another signature is another symbol.
        let changed = symbols(&python.replace("m(self)", "m(self, x)"), "python");
        let kept: Vec<_> = changed.iter().zip(&before).map(|(a, b)| a == b).collect();
        assert_eq!(kept, [true, false, true, true]);

        // An inline route handler is named after its line only inside the parser.
        let routes = "app.get('/x', (req, res) => { res.end(); });\n".repeat(2);
        let before = symbols(&routes, "javascript");
        assert_eq!(before.len(), 2);
        assert!(before.iter().all(|(name, _)| name == "GET /x"));
        assert_eq!(symbols(&format!("\n{routes}"), "javascript"), before);
    }
    #[test]
    fn what_a_function_defines_inside_is_no_member_of_its_class() {
        for (language, source, members, locals) in [
            (
                "python",
                "class A:\n    def m(self):\n        def inner():\n            pass\n        class B:\n            def n(self):\n                pass\n",
                ["A.m", "B.n"],
                "inner",
            ),
            (
                "rust",
                "impl A { fn m() { fn inner() {} } }\nimpl B { fn n() {} }\n",
                ["A.m", "B.n"],
                "inner",
            ),
            (
                "csharp",
                "class A { void m() { void inner() {} inner(); } }\nclass B { void n() {} }\n",
                ["A.m", "B.n"],
                "inner",
            ),
            (
                "typescript",
                "class A { m() { function inner() {} inner(); } }\nclass B { n = () => { function deep() {} } }\n",
                ["A.m", "B.n"],
                "inner",
            ),
            (
                "dart",
                "class A { void m() { void inner() {} inner(); } }\nclass B { void n() {} }\n",
                ["A.m", "B.n"],
                "inner",
            ),
            (
                "kotlin",
                "class A {\n  fun m() {\n    fun inner() {}\n  }\n}\nclass B {\n  fun n() {}\n}\n",
                ["A.m", "B.n"],
                "inner",
            ),
            // A `def` in a `def` is a method of the class.
            (
                "ruby",
                "class A\n  def m\n    def inner\n    end\n  end\nend\nclass B\n  def n\n  end\nend\n",
                ["A.m", "B.n"],
                "A.inner",
            ),
        ] {
            let symbols = symbols(source, language);
            let names: Vec<_> = symbols.iter().map(|(name, _)| name.as_str()).collect();
            for name in members.iter().chain([&locals]) {
                assert!(names.contains(name), "{language}: {name} in {names:?}");
            }
            let kind = |name: &str| {
                let (_, key) = symbols.iter().find(|(n, _)| n == name).unwrap();
                key.split(':').nth(2).unwrap().to_owned()
            };
            let expected = if language == "ruby" {
                "method"
            } else {
                "function"
            };
            assert_eq!(kind(locals), expected, "{language}");
        }
    }
    #[test]
    fn one_oversized_symbol_does_not_refuse_its_file() {
        let long = "é".repeat(400);
        let source = format!("def {long}():\n    pass\n\ndef short():\n    pass\n");
        let deep_path = format!("{}/m.py", ["d"; 400].join("/"));
        for path in ["m.py", deep_path.as_str()] {
            let data = extract(&source, "python", path, "repo").unwrap();
            let names: Vec<_> = data.entities.iter().map(|e| e.name.as_str()).collect();
            assert!(names.contains(&"short"), "{path}");
            let clipped = data
                .entities
                .iter()
                .find(|e| e.name.starts_with('é'))
                .unwrap();
            assert!(clipped.name.len() <= 512 && clipped.canonical_key.len() <= 1024);
        }
    }
}

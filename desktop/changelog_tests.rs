//! Which notes `build.rs` bundles. The changelogs here are invented; only the last tests read
//! Huda's own.
use crate::changelog::release;
use crate::release_notes::{Kind, Release};

const SEVERAL: &str = "\
# Changelog

Introduction-marker with a [guide](https://intro.example/guide).

## [Unreleased]

### Added

- Unreleased-marker.

## [1.10.0] - 2026-05-01

- Ten-marker.

## [1.9.0] - 2026-04-01

### Added

- Nine-marker.

## [1.8.0] - 2026-03-01

- Eight-marker.
";

fn words(release: &Release) -> Vec<String> {
    let text = |block: &crate::release_notes::Block| -> String {
        block.spans.iter().map(|span| span.text.as_str()).collect()
    };
    release.blocks.iter().map(text).collect()
}

fn payload(markdown: &str, version: &str) -> String {
    serde_json::to_string(&release(markdown, version)).unwrap()
}

#[test]
fn only_the_version_that_is_built_is_taken() {
    let nine = release(SEVERAL, "1.9.0").unwrap();
    assert_eq!(nine.version, "1.9.0");
    assert_eq!(nine.date.as_deref(), Some("2026-04-01"));
    assert_eq!(words(&nine), ["Added", "Nine-marker."]);
    let payload = payload(SEVERAL, "1.9.0");
    for other in [
        "Unreleased",
        "Ten",
        "Eight",
        "Introduction",
        "1.10.0",
        "http",
    ] {
        assert!(!payload.contains(other), "{other} in {payload}");
    }
    // Another version takes other notes, the last one of the file too.
    assert_eq!(
        words(&release(SEVERAL, "1.8.0").unwrap()),
        ["Eight-marker."]
    );
    assert_eq!(words(&release(SEVERAL, "1.10.0").unwrap()), ["Ten-marker."]);
}

#[test]
fn no_other_release_stands_in_for_one_that_is_absent() {
    for version in [
        "1.9.1",
        "1.9",
        "1",
        "1.1",
        "2.0.0",
        "v1.9.0",
        "1.9.0+7",
        "Unreleased",
        "",
    ] {
        let found = release(SEVERAL, version);
        // Unreleased is a section, but no version that a build can have.
        assert_eq!(found.is_some(), version == "Unreleased", "{version:?}");
    }
    assert_eq!(release("", "1.0.0"), None);
    assert_eq!(payload(SEVERAL, "7.7.7"), "null");
}

#[test]
fn a_prerelease_is_a_version_of_its_own() {
    let both =
        "## [2.0.0] - 2026-02-02\n\n- Stable.\n\n## [2.0.0-rc.1] - 2026-01-01\n\n- Candidate.\n";
    assert_eq!(words(&release(both, "2.0.0").unwrap()), ["Stable."]);
    assert_eq!(words(&release(both, "2.0.0-rc.1").unwrap()), ["Candidate."]);
    for version in ["2.0.0-rc", "2.0.0-rc.2", "2.0.0-rc.10"] {
        assert_eq!(release(both, version), None, "{version}");
    }
}

#[test]
fn notes_that_are_ambiguous_malformed_or_empty_are_none() {
    for (reason, markdown) in [
        (
            "twice",
            "## [1.0.0] - 2026-01-01\n\n- A.\n\n## [1.0.0] - 2026-01-02\n\n- B.\n",
        ),
        (
            "twice, once malformed",
            "## [1.0.0]\n\n- A.\n\n## [1.0.0] soon\n\n- B.\n",
        ),
        ("no brackets", "## 1.0.0 - 2026-01-01\n\n- A.\n"),
        ("another dash", "## [1.0.0] — 2026-01-01\n\n- A.\n"),
        ("no day", "## [1.0.0] - 2026-02-30\n\n- A.\n"),
        ("no date", "## [1.0.0] - tomorrow\n\n- A.\n"),
        ("not two digits", "## [1.0.0] - 2026-1-1\n\n- A.\n"),
        ("level 3", "### [1.0.0] - 2026-01-01\n\n- A.\n"),
        (
            "nothing",
            "## [1.0.0] - 2026-01-01\n\n## [0.9.0]\n\n- Old.\n",
        ),
        ("only a heading", "## [1.0.0] - 2026-01-01\n\n### Added\n"),
        (
            "only a comment",
            "## [1.0.0] - 2026-01-01\n\n<!-- release tool -->\n",
        ),
    ] {
        assert_eq!(release(markdown, "1.0.0"), None, "{reason}");
    }
}

#[test]
fn a_missing_date_keeps_the_notes() {
    let found = release("## [1.0.0]\n\n- News.\n", "1.0.0").unwrap();
    assert_eq!((found.date.as_deref(), words(&found).len()), (None, 1));
    let leap = release("## [1.0.0] - 2028-02-29\n\n- News.\n", "1.0.0").unwrap();
    assert_eq!(leap.date.as_deref(), Some("2028-02-29"));
}

#[test]
fn windows_line_ends_change_nothing() {
    let code = format!("{SEVERAL}\n```\none\ntwo\n```\n");
    for version in ["1.10.0", "1.9.0", "1.8.0"] {
        let windows = release(&code.replace('\n', "\r\n"), version);
        assert_eq!(windows, release(&code, version), "{version}");
        assert!(windows.is_some());
    }
}

#[test]
fn what_only_looks_like_a_heading_ends_nothing() {
    let markdown = "\
## [1.0.0] - 2026-01-01

```markdown
## [0.9.0] - 2025-01-01
# Title
```

> ## [0.8.0]
> Quoted.

- Entry

  ## [0.7.0]

      ## indented code

Still here.

# Another document

After-marker.
";
    let found = release(markdown, "1.0.0").unwrap();
    let words = words(&found);
    assert_eq!(words[0], "## [0.9.0] - 2025-01-01\n# Title");
    assert_eq!(found.blocks[0].kind, Kind::Code);
    assert_eq!(words.last().unwrap(), "Still here.");
    assert!(!words.iter().any(|text| text.contains("After-marker")));
    for version in ["0.9.0", "0.8.0", "0.7.0"] {
        assert_eq!(release(markdown, version), None, "{version} is no release");
    }
}

#[test]
fn lists_keep_their_order_their_depth_and_their_paragraphs() {
    let markdown = "\
## [1.0.0]

Before.

### Added

- One over
  two lines
  - Inner
    1. Deep

  Second paragraph.
- Two

### Fixed

3. Three
4. Four
";
    let found = release(markdown, "1.0.0").unwrap();
    let shape: Vec<_> = found
        .blocks
        .iter()
        .zip(words(&found))
        .map(|(block, words)| (block.depth, block.marker.as_deref().unwrap_or(""), words))
        .collect();
    let expected = [
        (0, "", "Before."),
        (0, "", "Added"),
        (1, "•", "One over two lines"),
        (2, "•", "Inner"),
        (3, "1.", "Deep"),
        (1, "", "Second paragraph."),
        (1, "•", "Two"),
        (0, "", "Fixed"),
        (1, "3.", "Three"),
        (1, "4.", "Four"),
    ];
    assert_eq!(
        shape,
        expected.map(|(depth, marker, text)| (depth, marker, text.to_owned()))
    );
    assert_eq!(found.blocks[1].kind, Kind::Heading(3));
}

#[test]
fn a_link_keeps_its_words_and_loses_its_address() {
    let markdown = "\
## [Unreleased]

- Unreleased-marker.

## [1.0.0] - 2026-01-01

- **Bold**, *leaning* and `code` in [a private place](https://private.example/a).
- See [#12][issue], [the page] and ![a picture](https://private.example/b.png).
- Now <b onclick=\"x()\">plain</b> and [unknown].

<script>
alert(1)
</script>

<!-- release-tool: https://private.example/tool -->

<div onclick=\"x()\">block</div>

[the page]: https://private.example/c
[issue]: https://private.example/d
[Unreleased]: https://private.example/compare/v1.0.0...HEAD
[1.0.0]: https://private.example/compare/v0.9.0...v1.0.0
";
    // The heading is a link here, and plain text where nothing defines it.
    let found = release(markdown, "1.0.0").unwrap();
    assert_eq!(
        words(&found),
        [
            "Bold, leaning and code in a private place.",
            "See #12, the page and a picture.",
            "Now plain and [unknown].",
        ]
    );
    let styles: Vec<_> = found.blocks[0]
        .spans
        .iter()
        .filter(|span| span.strong || span.emphasis || span.code)
        .map(|span| (span.text.as_str(), span.strong, span.emphasis, span.code))
        .collect();
    assert_eq!(
        styles,
        [
            ("Bold", true, false, false),
            ("leaning", false, true, false),
            ("code", false, false, true)
        ]
    );
    let payload = payload(markdown, "1.0.0");
    for hidden in [
        "private.example",
        "http",
        "compare",
        "Unreleased",
        "<",
        "onclick",
        "alert",
        "tool",
    ] {
        assert!(!payload.contains(hidden), "{hidden} in {payload}");
    }
}

/// The format that the release script and the About window both need.
#[test]
fn hudas_own_changelog_has_notes_for_this_version() {
    let changelog = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/CHANGELOG.md"));
    let changelog = changelog.unwrap();
    let introduction = "# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [";
    assert!(changelog.starts_with(introduction));
    let found = release(&changelog, huda::VERSION).expect("this version has notes");
    assert!(found.date.is_some());
    // And they are what the build bundled.
    let bundled = include_str!(concat!(env!("OUT_DIR"), "/release-notes.json"));
    assert_eq!(
        serde_json::from_str::<Option<Release>>(bundled).unwrap(),
        Some(found)
    );
}

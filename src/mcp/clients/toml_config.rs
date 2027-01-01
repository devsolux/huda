//! The `[mcp_servers.<name>]` table of a TOML configuration. The document is edited in place, so
//! comments and order around this one table stay as the user wrote them.
use super::{ServerEntry, invalid_config, split_bom};
use crate::error::Result;
use toml_edit::{Array, Decor, DocumentMut, Item, Table, value};

const SERVERS: &str = "mcp_servers";

fn parse(text: &str) -> Result<DocumentMut> {
    text.parse().map_err(|_| invalid_config())
}

fn fill(table: &mut Table, entry: &ServerEntry) {
    table.insert("command", value(entry.command));
    table.insert(
        "args",
        value(Array::from_iter(entry.args.iter().map(String::as_str))),
    );
}

/// The editor writes `\n`, so a Windows file gets its own line ending back. In a file that has
/// both, a line may belong to a value of several lines, which no edit may change.
fn with_line_ending_of(original: &str, edited: String) -> String {
    let windows = original.contains("\r\n") && !original.replace("\r\n", "").contains('\n');
    if windows {
        edited.replace("\r\n", "\n").replace('\n', "\r\n")
    } else {
        edited
    }
}

/// The least position after `after` of a table with a header of its own.
fn next_position(table: &Table, after: isize) -> Option<isize> {
    let of = |table: &Table| {
        let own = table
            .position()
            .filter(|at| *at > after && !table.is_implicit() && !table.is_dotted());
        own.into_iter().chain(next_position(table, after)).min()
    };
    table
        .iter()
        .filter_map(|(_, item)| match item {
            Item::Table(table) => of(table),
            Item::ArrayOfTables(tables) => tables.iter().filter_map(of).min(),
            _ => None,
        })
        .min()
}

/// What is above a header or a key, if there is a comment in it.
fn comments(decor: &Decor) -> Option<String> {
    let above = decor.prefix()?.as_str()?;
    above.contains('#').then(|| above.to_owned())
}

fn prepend(decor: &mut Decor, comments: &str) {
    let own = decor.prefix().and_then(|prefix| prefix.as_str());
    let both = format!("{comments}{}", own.unwrap_or_default());
    decor.set_prefix(both);
}

/// Puts `comments` above the header of the table at `position`.
fn put_above(table: &mut Table, position: isize, comments: &str) {
    let above = |table: &mut Table| {
        if table.position() == Some(position) && !table.is_implicit() && !table.is_dotted() {
            prepend(table.decor_mut(), comments);
        }
        put_above(table, position, comments);
    };
    for (_, item) in table.iter_mut() {
        match item {
            Item::Table(table) => above(table),
            Item::ArrayOfTables(tables) => tables.iter_mut().for_each(above),
            _ => {}
        }
    }
}

/// Removes one server's table. The editor holds the comments above a header, or above the key of
/// an inline table, as part of it, but they may be about anything, so they stay in their place.
fn remove_server(document: &mut DocumentMut, name: &str) -> bool {
    let Some(item) = document.get_mut(SERVERS) else {
        return false;
    };
    let header = item.as_table().and_then(Table::position);
    let Some(servers) = item.as_table_like_mut() else {
        return false;
    };
    let above_key = servers.key(name).and_then(|key| comments(key.leaf_decor()));
    let next_key = servers
        .iter()
        .skip_while(|(key, _)| *key != name)
        .skip(1)
        .find(|(_, item)| item.is_value())
        .map(|(key, _)| key.to_owned());
    let Some(removed) = servers.remove(name) else {
        return false;
    };
    let (position, above) = match removed.as_table() {
        Some(table) => (table.position(), comments(table.decor())),
        None => (header, above_key),
    };
    let Some(above) = above else {
        return true;
    };
    if !removed.is_table()
        && let Some(mut next) = next_key.and_then(|key| servers.key_mut(&key))
    {
        prepend(next.leaf_decor_mut(), &above);
        return true;
    }
    match position.and_then(|at| next_position(document.as_table(), at)) {
        Some(next) => put_above(document.as_table_mut(), next, &above),
        None => {
            let trailing = document.trailing().as_str().unwrap_or_default();
            let trailing = format!("{above}{trailing}");
            document.set_trailing(trailing);
        }
    }
    true
}

/// The configuration with this server's table set. An existing table is emptied and filled, so
/// it keeps its place and the comment above it, and no subtable can be left behind.
pub fn with_server(current: &str, entry: &ServerEntry) -> Result<String> {
    let (bom, text) = split_bom(current);
    let mut document = parse(text)?;
    let is_empty = document.as_table().is_empty();
    // A client lists names as written, so another spelling would show as a second server. An
    // entry without a header of its own gives way to one that has it.
    let replaced: Vec<String> = document
        .get(SERVERS)
        .and_then(Item::as_table_like)
        .into_iter()
        .flat_map(|servers| servers.iter())
        .filter(|(name, item)| {
            name.eq_ignore_ascii_case(entry.name) && (*name != entry.name || !item.is_table())
        })
        .map(|(name, _)| name.to_owned())
        .collect();
    for name in replaced {
        remove_server(&mut document, &name);
    }
    let servers = document
        .as_table_mut()
        .entry(SERVERS)
        .or_insert_with(|| {
            let mut table = Table::new();
            table.set_implicit(true);
            Item::Table(table)
        })
        .as_table_like_mut()
        .ok_or_else(invalid_config)?;
    if let Some(table) = servers.get_mut(entry.name).and_then(Item::as_table_mut) {
        table.clear();
        fill(table, entry);
    } else {
        let mut table = Table::new();
        fill(&mut table, entry);
        if !is_empty {
            table.decor_mut().set_prefix("\n");
        }
        servers.insert(entry.name, Item::Table(table));
    }
    Ok(format!(
        "{bom}{}",
        with_line_ending_of(text, document.to_string())
    ))
}

/// The configuration without this server's table, or nothing when it has no such table.
pub fn without_server(current: &str, name: &str) -> Result<Option<String>> {
    let (bom, text) = split_bom(current);
    let mut document = parse(text)?;
    Ok(remove_server(&mut document, name)
        .then(|| format!("{bom}{}", with_line_ending_of(text, document.to_string()))))
}

/// The command of this server's table. A table with `enabled = false` is not a connection, and a
/// comment never counts because this reads the parsed document.
pub fn server_command(current: &str, name: &str) -> Option<String> {
    let (_, text) = split_bom(current);
    let document = parse(text).ok()?;
    let entry = document.get(SERVERS)?.get(name)?;
    if entry.get("enabled").and_then(Item::as_bool) == Some(false) {
        return None;
    }
    Some(entry.get("command")?.as_str()?.to_owned())
}

/// The arguments of this server's table. A table without any has none.
pub fn server_args(current: &str, name: &str) -> Vec<String> {
    let args = parse(split_bom(current).1).ok().and_then(|document| {
        let args = document.get(SERVERS)?.get(name)?.get("args")?.as_array()?;
        Some(
            args.iter()
                .filter_map(|arg| arg.as_str().map(str::to_owned))
                .collect(),
        )
    });
    args.unwrap_or_default()
}

/// What the user pastes into `config.toml`.
pub fn snippet(entry: &ServerEntry) -> String {
    let mut table = Table::new();
    fill(&mut table, entry);
    let mut servers = Table::new();
    servers.set_implicit(true);
    servers.insert(entry.name, Item::Table(table));
    let mut document = DocumentMut::new();
    document.insert(SERVERS, Item::Table(servers));
    document.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(args: &[&str]) -> ServerEntry<'static> {
        ServerEntry {
            name: "Huda",
            command: "/opt/huda",
            args: args.iter().map(ToString::to_string).collect(),
        }
    }

    const COMMENTED: &str = "# my settings\nmodel = \"o4\" # inline\n\n# their server\n[mcp_servers.other]\ncommand = \"other\"\nenv = { TOKEN = \"keep-me\" }\n";

    #[test]
    fn adding_keeps_comments_order_and_other_servers() {
        let updated = with_server(COMMENTED, &entry(&["mcp", "stdio"])).unwrap();
        assert!(updated.starts_with("# my settings\nmodel = \"o4\" # inline\n"));
        assert!(updated.contains("# their server\n[mcp_servers.other]\ncommand = \"other\"\n"));
        assert!(updated.contains("TOKEN = \"keep-me\""));
        assert_eq!(
            server_command(&updated, "Huda").as_deref(),
            Some("/opt/huda")
        );
        assert_eq!(server_args(&updated, "Huda"), ["mcp", "stdio"]);
    }

    #[test]
    fn removing_returns_the_rest_as_it_was() {
        let added = with_server(COMMENTED, &entry(&[])).unwrap();
        let removed = without_server(&added, "Huda").unwrap().unwrap();
        assert!(removed.contains("# their server"));
        assert_eq!(server_command(&removed, "Huda"), None);
        assert_eq!(without_server(COMMENTED, "Huda").unwrap(), None);
    }

    #[test]
    fn comments_above_the_removed_table_stay_in_their_place() {
        let huda = "[mcp_servers.Huda]\ncommand = \"x\"\n";
        let old = "# [mcp_servers.old]\n# command = \"y\"\n";
        let other = "# theirs\n[mcp_servers.other]\ncommand = \"o\"\n";
        let list = "\n[[profiles]]\nname = \"p\"\n";
        for (current, left) in [
            (format!("{old}{huda}{other}"), format!("{old}{other}")),
            (
                format!("{other}\n{old}{huda}{list}"),
                format!("{other}\n{old}{list}"),
            ),
            (
                format!("{other}\n{old}{huda}# the end\n"),
                format!("{other}\n{old}# the end\n"),
            ),
        ] {
            assert_eq!(without_server(&current, "Huda").unwrap().unwrap(), left);
        }
        let respelled = with_server(
            &format!("{old}[mcp_servers.HUDA]\ncommand = \"x\"\n{other}"),
            &entry(&[]),
        )
        .unwrap();
        assert!(respelled.starts_with(old), "{respelled}");
        assert_eq!(server_command(&respelled, "HUDA"), None);
    }

    #[test]
    fn comments_above_an_inline_entry_stay_in_their_place() {
        let old = "# old = { command = \"y\" }\n";
        let huda = "Huda = { command = \"h\" }\n";
        let other = "other = { command = \"o\" }\n";
        let table = "\n[tools]\nweb = true\n";
        for (current, left) in [
            (
                format!("[mcp_servers]\n{old}{huda}{other}"),
                format!("[mcp_servers]\n{old}{other}"),
            ),
            (
                format!("[mcp_servers]\n{other}{old}{huda}{table}"),
                format!("[mcp_servers]\n{other}{old}{table}"),
            ),
            (
                format!("[mcp_servers]\n{other}{old}{huda}"),
                format!("[mcp_servers]\n{other}{old}"),
            ),
        ] {
            assert_eq!(without_server(&current, "Huda").unwrap().unwrap(), left);
            let updated = with_server(&current, &entry(&[])).unwrap();
            assert!(updated.contains(old), "{updated}");
            assert!(updated.contains(other), "{updated}");
            assert_eq!(
                server_command(&updated, "Huda").as_deref(),
                Some("/opt/huda")
            );
        }
    }

    #[test]
    fn a_second_write_leaves_no_old_keys_behind() {
        let first = with_server("[mcp_servers.Huda]\nstale = 1\n", &entry(&["a"])).unwrap();
        assert!(!first.contains("stale"));
        let second = with_server(&first, &entry(&["b"])).unwrap();
        assert_eq!(server_args(&second, "Huda"), ["b"]);
    }

    #[test]
    fn another_spelling_of_the_name_does_not_stay_as_a_second_server() {
        let updated = with_server("[mcp_servers.HUDA]\ncommand = \"x\"\n", &entry(&[])).unwrap();
        assert_eq!(server_command(&updated, "HUDA"), None);
        assert!(server_command(&updated, "Huda").is_some());
    }

    #[test]
    fn a_broken_file_or_a_non_table_is_refused() {
        for current in ["not = = toml", "mcp_servers = 3\n"] {
            let error = with_server(current, &entry(&[])).unwrap_err();
            assert_eq!(error.code, "CLIENT_CONFIG_INVALID", "{current}");
        }
    }

    #[test]
    fn a_commented_out_or_disabled_table_is_not_a_connection() {
        assert_eq!(
            server_command("# [mcp_servers.Huda]\n# command = \"x\"\n", "Huda"),
            None
        );
        assert_eq!(
            server_command(
                "[mcp_servers.Huda]\ncommand = \"x\"\nenabled = false\n",
                "Huda"
            ),
            None
        );
    }

    #[test]
    fn a_byte_order_mark_and_windows_line_endings_stay() {
        let current = "\u{feff}model = \"o4\"\r\n";
        let updated = with_server(current, &entry(&[])).unwrap();
        assert!(updated.starts_with('\u{feff}'));
        assert!(!updated.replace("\r\n", "").contains('\n'), "{updated:?}");
    }

    #[test]
    fn a_file_with_both_line_endings_keeps_its_values() {
        let current = "a = 1\n# c\r\ns = \"\"\"\nx\ny\r\nz\"\"\"\n";
        let value = |text: &str| parse(text).unwrap()["s"].as_str().map(str::to_owned);
        let updated = with_server(current, &entry(&[])).unwrap();
        assert_eq!(value(&updated), value(current));
        let removed = without_server(&updated, "Huda").unwrap().unwrap();
        assert_eq!(value(&removed), value(current));
    }

    #[test]
    fn a_snippet_can_be_read_back() {
        let snippet = snippet(&entry(&["mcp"]));
        assert_eq!(
            server_command(&snippet, "Huda").as_deref(),
            Some("/opt/huda")
        );
        assert_eq!(server_args(&snippet, "Huda"), ["mcp"]);
    }
}

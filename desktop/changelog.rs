//! Takes the notes of exactly one release out of CHANGELOG.md. `build.rs` runs this, never the app:
//! the text comes from the source folder alone, so it needs no Git, no network and no address.
use crate::release_notes::{Block, Kind, Release, Span};
use pulldown_cmark::{Event, HeadingLevel, Parser, Tag, TagEnd};

/// The notes under `## [version] - YYYY-MM-DD`; the date may be absent. None when there is no such
/// heading, more than one, a malformed one or nothing under it. Another release never stands in.
pub fn release(markdown: &str, version: &str) -> Option<Release> {
    let events: Vec<Event<'_>> = Parser::new(markdown).collect();
    let mut found = sections(&events).filter_map(|(title, body)| {
        let rest = title.strip_prefix('[')?.strip_prefix(version)?;
        Some((rest.strip_prefix(']')?.to_owned(), body))
    });
    let (rest, body) = found.next()?;
    if found.next().is_some() {
        return None;
    }
    let date = match rest.as_str() {
        "" => None,
        rest => Some(rest.strip_prefix(" - ").filter(|date| is_date(date))?),
    };
    let blocks = blocks(body);
    let says_something = |block: &Block| matches!(block.kind, Kind::Text | Kind::Code);
    blocks.iter().any(says_something).then(|| Release {
        version: version.to_owned(),
        date: date.map(str::to_owned),
        blocks,
    })
}

/// Every level 2 section with its title. It ends at the next heading of level 1 or 2. A heading in
/// a list or a quotation starts none, and what looks like one in code is no heading at all.
fn sections<'e>(events: &'e [Event<'e>]) -> impl Iterator<Item = (String, &'e [Event<'e>])> {
    let mut nested = 0;
    let mut starts = Vec::new();
    for (index, event) in events.iter().enumerate() {
        match event {
            Event::Start(Tag::BlockQuote(_) | Tag::List(_)) => nested += 1,
            Event::End(TagEnd::BlockQuote(_) | TagEnd::List(_)) => nested -= 1,
            Event::Start(Tag::Heading { level, .. })
                if nested == 0 && *level <= HeadingLevel::H2 =>
            {
                starts.push((index, *level));
            }
            _ => {}
        }
    }
    let ends: Vec<usize> = starts
        .iter()
        .skip(1)
        .map(|(index, _)| *index)
        .chain([events.len()])
        .collect();
    starts
        .into_iter()
        .zip(ends)
        .filter(|((_, level), _)| *level == HeadingLevel::H2)
        .filter_map(|((start, _), end)| {
            let section = &events[start..end];
            let title_end = section
                .iter()
                .position(|event| matches!(event, Event::End(TagEnd::Heading(_))))?;
            Some((title(&section[..title_end]), &section[title_end + 1..]))
        })
}

/// The words of a heading. `[1.0.0]` is a link where the file defines one and plain text where it
/// does not, so a link gets its brackets back.
fn title(events: &[Event<'_>]) -> String {
    let mut title = String::new();
    for event in events {
        match event {
            Event::Text(text) | Event::Code(text) => title.push_str(text),
            Event::Start(Tag::Link { .. }) => title.push('['),
            Event::End(TagEnd::Link) => title.push(']'),
            _ => {}
        }
    }
    title
}

fn is_date(text: &str) -> bool {
    let number = |range: std::ops::Range<usize>| {
        let digits = text.get(range)?;
        let all = digits.bytes().all(|byte| byte.is_ascii_digit());
        all.then(|| digits.parse::<u32>().ok()).flatten()
    };
    let (Some(year), Some(month), Some(day)) = (number(0..4), number(5..7), number(8..10)) else {
        return false;
    };
    let leap = year.is_multiple_of(4) && !year.is_multiple_of(100) || year.is_multiple_of(400);
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => 0,
    };
    text.len() == 10 && &text[4..5] == "-" && &text[7..8] == "-" && (1..=days).contains(&day)
}

/// The body in reading order. A link keeps its words and an image its description, both without
/// their address. HTML is left out, comments for release tools too.
fn blocks(events: &[Event<'_>]) -> Vec<Block> {
    let mut writer = Writer::default();
    for event in events {
        match event {
            Event::Start(tag) => match tag {
                Tag::Heading { level, .. } => writer.begin(Kind::Heading(*level as usize)),
                Tag::CodeBlock(_) => writer.begin(Kind::Code),
                Tag::Paragraph | Tag::HtmlBlock => writer.begin(Kind::Text),
                Tag::BlockQuote(_) => {
                    writer.begin(Kind::Text);
                    writer.depth += 1;
                }
                Tag::List(first) => {
                    writer.begin(Kind::Text);
                    writer.depth += 1;
                    writer.lists.push(*first);
                }
                Tag::Item => {
                    writer.begin(Kind::Text);
                    writer.marker = Some(writer.next_marker());
                }
                Tag::Strong => writer.style.strong = true,
                Tag::Emphasis => writer.style.emphasis = true,
                _ => {}
            },
            Event::End(tag) => match tag {
                TagEnd::BlockQuote(_) => {
                    writer.begin(Kind::Text);
                    writer.depth -= 1;
                }
                TagEnd::List(_) => {
                    writer.begin(Kind::Text);
                    writer.depth -= 1;
                    writer.lists.pop();
                }
                TagEnd::Item => {
                    writer.begin(Kind::Text);
                    writer.marker = None;
                }
                TagEnd::Heading(_) | TagEnd::Paragraph | TagEnd::CodeBlock | TagEnd::HtmlBlock => {
                    writer.begin(Kind::Text);
                }
                TagEnd::Strong => writer.style.strong = false,
                TagEnd::Emphasis => writer.style.emphasis = false,
                _ => {}
            },
            Event::Text(text) => writer.write(text, false),
            Event::Code(text) => writer.write(text, true),
            Event::SoftBreak => writer.write(" ", false),
            Event::HardBreak => writer.write("\n", false),
            Event::Rule => {
                writer.begin(Kind::Rule);
                writer.begin(Kind::Text);
            }
            _ => {}
        }
    }
    writer.begin(Kind::Text);
    writer.blocks
}

#[derive(Default)]
struct Writer {
    blocks: Vec<Block>,
    /// The block being written. None is an ordinary paragraph that has no words yet.
    kind: Option<Kind>,
    spans: Vec<Span>,
    depth: usize,
    /// The next number of each open list. A list without numbers has bullets.
    lists: Vec<Option<u64>>,
    marker: Option<String>,
    style: Span,
}

impl Writer {
    /// Ends the block being written and starts one of this kind.
    fn begin(&mut self, kind: Kind) {
        let mut spans = std::mem::take(&mut self.spans);
        let ended = self.kind.replace(kind).unwrap_or(Kind::Text);
        if ended == Kind::Code
            && let Some(last) = spans.last_mut()
        {
            last.text.truncate(last.text.trim_end_matches('\n').len());
        }
        if ended == Kind::Rule || spans.iter().any(|span| !span.text.trim().is_empty()) {
            self.blocks.push(Block {
                kind: ended,
                depth: self.depth,
                marker: self.marker.take(),
                spans,
            });
        }
    }

    fn next_marker(&mut self) -> String {
        match self.lists.last_mut() {
            Some(Some(number)) => {
                *number += 1;
                format!("{}.", *number - 1)
            }
            _ => "•".to_owned(),
        }
    }

    fn write(&mut self, text: &str, code: bool) {
        let style = Span {
            text: String::new(),
            code,
            ..self.style.clone()
        };
        match self.spans.last_mut() {
            Some(last)
                if (last.strong, last.emphasis, last.code)
                    == (style.strong, style.emphasis, code) =>
            {
                last.text.push_str(text);
            }
            _ => self.spans.push(Span {
                text: text.to_owned(),
                ..style
            }),
        }
    }
}

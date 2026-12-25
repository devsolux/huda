//! Right-to-left text. egui shapes a run of Arabic letters correctly, but it sets the runs of a
//! row, and the rows of a wrapped text, from left to right. This breaks the rows itself, orders
//! their runs by the Unicode bidirectional algorithm, and hands egui one finished galley. Text
//! without right-to-left letters never comes here and keeps egui's own layout.
#[cfg(test)]
mod tests;

use crate::i18n::{self, has_rtl};
use crate::theme;
use eframe::egui::{
    self, Align, Align2, Color32, Event, FontId, FontSelection, Galley, Id, Key, Pos2, Rect,
    TextBuffer, TextFormat, TextWrapMode, Ui, Vec2, WidgetText,
    epaint::text::{
        ByteIndex, CharIndex, Glyph, LayoutJob, LayoutSection, PlacedRow, cursor::CCursor,
    },
    text_edit::TextEditState,
    text_selection::CCursorRange,
    vec2,
};
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::ops::Range;
use std::sync::{Arc, Mutex, PoisonError};
use unicode_bidi::{BidiClass, BidiInfo, Level, bidi_class};

/// The invisible characters that steer the algorithm. They are never drawn or read aloud.
fn is_control(c: char) -> bool {
    matches!(c, '\u{61C}' | '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
}

fn needs_layout(text: &str) -> bool {
    has_rtl(text) || text.contains(is_control)
}

/// The words alone, for a name that is read aloud or copied.
pub fn plain(text: &str) -> String {
    text.replace(is_control, "")
}

/// Text for a widget, wrapped or shortened the way `ui` would do it.
pub fn text(ui: &Ui, text: impl Into<WidgetText>) -> WidgetText {
    let (width, shorten) = match ui.wrap_mode() {
        TextWrapMode::Extend => (f32::INFINITY, false),
        TextWrapMode::Wrap => (ui.available_width(), false),
        TextWrapMode::Truncate => (ui.available_width(), true),
    };
    laid(ui, text.into(), width, shorten)
}

/// Text for one row that takes the width it needs, such as the text of a button.
pub fn line(ui: &Ui, text: impl Into<WidgetText>) -> WidgetText {
    laid(ui, text.into(), f32::INFINITY, false)
}

/// The words an empty field shows. They are weaker than text, so they never pass for an entry.
pub fn hint(ui: &Ui, text: &str) -> WidgetText {
    let color = ui.visuals().weak_text_color();
    line(ui, egui::RichText::new(text).color(color))
}

/// Text for one row that ends in an ellipsis where the space does.
pub fn shortened(ui: &Ui, text: impl Into<WidgetText>) -> WidgetText {
    laid(ui, text.into(), ui.available_width(), true)
}

/// A row of text to paint, in the color it is painted with.
pub fn galley(ui: &Ui, text: &str, font: FontId, width: f32) -> Arc<Galley> {
    match laid(ui, egui::RichText::new(text).font(font).into(), width, true) {
        WidgetText::Galley(galley) => galley,
        text => text.into_galley(
            ui,
            Some(TextWrapMode::Truncate),
            width,
            FontSelection::Default,
        ),
    }
}

fn laid(ui: &Ui, text: WidgetText, width: f32, shorten: bool) -> WidgetText {
    if !needs_layout(text.text()) {
        return text;
    }
    let job = text.into_layout_job(ui.style(), FontSelection::Default, ui.text_valign());
    let format = job
        .sections
        .first()
        .map_or_else(TextFormat::default, |section| section.format.clone());
    // The interface's own direction; in a left-to-right one, that of the first strong letter.
    let base = (i18n::of(ui.ctx()).is_rtl() && has_rtl(&job.text)).then(Level::rtl);
    let key = (&job.text, &format, width.to_bits(), shorten, base.is_some());
    WidgetText::Galley(remembered(ui, key, || {
        let setter = Setter::new(ui, format.clone());
        let set = if shorten {
            let short = setter.shorten(&job.text, base, width);
            setter.set(&short, base, f32::INFINITY)
        } else {
            setter.set(&job.text, base, width)
        };
        setter.finish_label(set, &job.text)
    }))
}

/// Galleys of the last frames, which most frames draw again unchanged.
#[derive(Default)]
struct Memory {
    /// A galley of egui's own. It makes a new one whenever its fonts or their texture change,
    /// and then every galley here is out of date as well.
    sample: Option<Arc<Galley>>,
    /// Each with the pass it was last drawn in.
    galleys: HashMap<u64, (u64, Arc<Galley>)>,
}

fn remembered(ui: &Ui, key: impl Hash, make: impl FnOnce() -> Arc<Galley>) -> Arc<Galley> {
    let sample = sample(ui, &FontId::default());
    let pass = ui.ctx().cumulative_pass_nr();
    let memory: Arc<Mutex<Memory>> = ui
        .ctx()
        .data_mut(|data| Arc::clone(data.get_temp_mut_or_default(Id::unique("huda-bidi"))));
    let mut hasher = DefaultHasher::new();
    key.hash(&mut hasher);
    let key = hasher.finish();
    {
        let mut memory = memory.lock().unwrap_or_else(PoisonError::into_inner);
        if !matches!(&memory.sample, Some(known) if Arc::ptr_eq(known, &sample)) {
            memory.galleys.clear();
            memory.sample = Some(sample);
        }
        memory.galleys.retain(|_, (used, _)| *used + 2 >= pass);
        if let Some((used, galley)) = memory.galleys.get_mut(&key) {
            *used = pass;
            return Arc::clone(galley);
        }
    }
    let galley = make();
    let mut memory = memory.lock().unwrap_or_else(PoisonError::into_inner);
    memory.galleys.insert(key, (pass, Arc::clone(&galley)));
    galley
}

/// One space, for what a font says about its rows.
fn sample(ui: &Ui, font: &FontId) -> Arc<Galley> {
    ui.fonts_mut(|fonts| fonts.layout_no_wrap(" ".to_owned(), font.clone(), Color32::PLACEHOLDER))
}

/// How a stretch of one row is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Flow {
    LeftToRight,
    /// Joined by the font, which also puts it in visual order.
    Joined,
    /// Right to left in letters or signs the Arabic face does not join.
    Reversed,
}

#[derive(Clone, Debug)]
struct Piece {
    range: Range<usize>,
    kind: Flow,
}

/// One row: its stretch of the paragraph and that stretch's pieces from left to right.
struct Line {
    range: Range<usize>,
    pieces: Vec<Piece>,
    rtl: bool,
    /// The paragraph ends here, rather than only the space.
    ends: bool,
}

/// A text set in rows, before it is handed to a label or a field.
struct Set {
    text: String,
    lines: Vec<Line>,
    galley: Arc<Galley>,
}

struct Setter<'a> {
    ui: &'a Ui,
    format: TextFormat,
    arabic: TextFormat,
    /// The height of every row, whichever faces it holds.
    height: f32,
    /// Whether a row of Arabic alone moves down, to share the baseline of the other rows.
    drop: bool,
    interface_is_rtl: bool,
}

fn mirrored(c: char) -> char {
    match c {
        '(' => ')',
        ')' => '(',
        '[' => ']',
        ']' => '[',
        '{' => '}',
        '}' => '{',
        '<' => '>',
        '>' => '<',
        '«' => '»',
        '»' => '«',
        '‹' => '›',
        '›' => '‹',
        other => other,
    }
}

impl<'a> Setter<'a> {
    fn new(ui: &'a Ui, mut format: TextFormat) -> Self {
        let mut arabic = format.clone();
        arabic.font_id.family = theme::arabic(&format.font_id.family);
        // Where a face puts its baseline in a row, measured from the middle of the row.
        let baseline = |font: &FontId| {
            sample(ui, font)
                .rows
                .first()
                .and_then(|row| row.glyphs.first())
                .map_or(0.0, |glyph| glyph.font_ascent - glyph.font_height / 2.0)
        };
        let shift = baseline(&format.font_id) - baseline(&arabic.font_id);
        let height = format
            .line_height
            .unwrap_or_else(|| ui.fonts_mut(|fonts| fonts.row_height(&format.font_id)));
        format.line_height = Some(height);
        // A lower row that hangs from the top or stands on the bottom puts both faces on one
        // baseline without making the row higher.
        arabic.line_height = Some(height - 2.0 * shift.abs());
        arabic.valign = if shift < 0.0 {
            Align::TOP
        } else {
            Align::BOTTOM
        };
        Self {
            ui,
            format,
            arabic,
            height,
            drop: shift > 0.0,
            interface_is_rtl: i18n::of(ui.ctx()).is_rtl(),
        }
    }

    fn format_of(&self, kind: Flow) -> &TextFormat {
        match kind {
            Flow::Joined => &self.arabic,
            Flow::LeftToRight | Flow::Reversed => &self.format,
        }
    }

    /// The pieces of a stretch in reading order.
    fn pieces(&self, text: &str, levels: &[Level], range: Range<usize>) -> Vec<Piece> {
        let mut pieces: Vec<Piece> = Vec::new();
        for (offset, c) in text[range.clone()].char_indices() {
            let at = range.start + offset;
            let end = at + c.len_utf8();
            let kind = if !levels[at].is_rtl() {
                Flow::LeftToRight
            } else if is_control(c)
                || matches!(c, '\u{200C}' | '\u{200D}')
                || self
                    .ui
                    .fonts_mut(|fonts| fonts.has_glyph(&self.arabic.font_id, c))
            {
                Flow::Joined
            } else {
                Flow::Reversed
            };
            match pieces.last_mut() {
                Some(last) if last.kind == kind => last.range.end = end,
                _ => pieces.push(Piece {
                    range: at..end,
                    kind,
                }),
            }
        }
        for piece in &mut pieces {
            // Signs without a letter have no direction for the font to shape them in.
            if piece.kind == Flow::Joined && !has_rtl(&text[piece.range.clone()]) {
                piece.kind = Flow::Reversed;
            }
        }
        pieces
    }

    /// A piece as egui gets it, from left to right unless the font turns it itself.
    fn drawn(text: &str, piece: &Piece) -> String {
        let characters = text[piece.range.clone()]
            .chars()
            .filter(|c| !is_control(*c));
        match piece.kind {
            Flow::Reversed => characters.rev().map(mirrored).collect(),
            Flow::LeftToRight | Flow::Joined => characters.collect(),
        }
    }

    fn piece_galley(&self, text: &str, piece: &Piece) -> Arc<Galley> {
        let job =
            LayoutJob::single_section(Self::drawn(text, piece), self.format_of(piece.kind).clone());
        self.ui.fonts_mut(|fonts| fonts.layout_job(job))
    }

    fn width(&self, text: &str, levels: &[Level], range: Range<usize>) -> f32 {
        self.pieces(text, levels, range)
            .iter()
            .map(|piece| self.piece_galley(text, piece).size().x)
            .sum()
    }

    /// The end of the longest start of `range` that fits, at least one character long.
    fn fitting(&self, text: &str, levels: &[Level], range: Range<usize>, width: f32) -> usize {
        let mut rest = text[range.clone()]
            .char_indices()
            .map(|(offset, c)| range.start + offset + c.len_utf8());
        // Looks only a little further than the row reaches, so a text without a space costs no
        // more than one with spaces.
        let mut ends: Vec<usize> = Vec::new();
        loop {
            let known = ends.len();
            ends.extend(rest.by_ref().take(known.max(64)));
            let reached = ends.last().copied().unwrap_or(range.end);
            if ends.len() == known || self.width(text, levels, range.start..reached) > width {
                break;
            }
        }
        let fits = ends.partition_point(|end| self.width(text, levels, range.start..*end) <= width);
        ends.get(fits.max(1) - 1).copied().unwrap_or(range.end)
    }

    /// Where the rows of one paragraph start and end.
    fn rows(&self, text: &str, levels: &[Level], width: f32) -> Vec<Range<usize>> {
        let whole = 0..text.len();
        if width.is_infinite() || self.width(text, levels, whole.clone()) <= width {
            return vec![whole];
        }
        let (mut rows, mut start, mut used, mut at) = (Vec::new(), 0, 0.0, 0);
        for token in text.split_inclusive(' ') {
            let word = at..at + token.trim_end_matches(' ').len();
            let next = at + token.len();
            let needed = self.width(text, levels, word.clone());
            if used + needed > width && at > start {
                rows.push(start..at);
                (start, used) = (at, 0.0);
            }
            if needed > width {
                loop {
                    let cut = self.fitting(text, levels, start..word.end, width);
                    if cut >= word.end {
                        break;
                    }
                    rows.push(start..cut);
                    start = cut;
                }
                used = self.width(text, levels, start..word.end);
            } else {
                used += needed;
            }
            used += self.width(text, levels, word.end..next);
            at = next;
        }
        rows.push(start..text.len());
        rows
    }

    /// The text, or as much of it as fits before an ellipsis.
    fn shorten(&self, text: &str, base: Option<Level>, width: f32) -> String {
        let first = text.lines().next().unwrap_or_default();
        let info = BidiInfo::new(first, base);
        if first.len() == text.len() && self.width(first, &info.levels, 0..first.len()) <= width {
            return text.to_owned();
        }
        let ellipsis = self.ui.fonts_mut(|fonts| {
            fonts
                .layout_no_wrap(
                    "…".to_owned(),
                    self.format.font_id.clone(),
                    Color32::PLACEHOLDER,
                )
                .size()
                .x
        });
        let end = self.fitting(first, &info.levels, 0..first.len(), width - ellipsis);
        format!("{}…", first[..end].trim_end())
    }

    fn set(&self, text: &str, base: Option<Level>, width: f32) -> Set {
        // Only a line feed starts a row, so every other separator is as wide as a space.
        let text: String = text
            .chars()
            .map(|c| match c {
                '\n' => c,
                c if bidi_class(c) == BidiClass::B => ' ',
                c => c,
            })
            .collect();
        let mut lines = Vec::new();
        let mut offset = 0;
        for paragraph in text.split('\n') {
            let info = BidiInfo::new(paragraph, base);
            let rtl = info
                .paragraphs
                .first()
                .map_or(self.interface_is_rtl, |found| found.level.is_rtl());
            let rows = self.rows(paragraph, &info.levels, width);
            let last = rows.len() - 1;
            for (index, row) in rows.into_iter().enumerate() {
                let mut pieces = Vec::new();
                if let Some(found) = info.paragraphs.first().filter(|_| !row.is_empty()) {
                    let (levels, runs) = info.visual_runs(found, row.clone());
                    for run in runs {
                        let mut of_run = self.pieces(paragraph, &levels, run.clone());
                        if levels[run.start].is_rtl() {
                            of_run.reverse();
                        }
                        pieces.extend(of_run);
                    }
                }
                for piece in &mut pieces {
                    piece.range = piece.range.start + offset..piece.range.end + offset;
                }
                lines.push(Line {
                    range: row.start + offset..row.end + offset,
                    pieces,
                    rtl,
                    ends: index == last,
                });
            }
            offset += paragraph.len() + 1;
        }
        let mut job = LayoutJob::default();
        // Each piece is a section of its own. `LayoutJob::append` would join two that look the
        // same, and the font would then set two Arabic pieces as one, the second before the first.
        let mut push = |text: &str, format: &TextFormat| {
            let start = ByteIndex(job.text.len());
            job.text.push_str(text);
            let range = start..ByteIndex(job.text.len());
            job.sections.push(LayoutSection::new(range, format.clone()));
        };
        for (index, line) in lines.iter().enumerate() {
            if index > 0 {
                push("\n", &self.format);
            }
            for piece in &line.pieces {
                push(&Self::drawn(&text, piece), self.format_of(piece.kind));
            }
        }
        if let Some(last) = lines.last_mut() {
            last.ends = false;
        }
        let galley = self.ui.fonts_mut(|fonts| fonts.layout_job(job));
        Set {
            text,
            lines,
            galley,
        }
    }

    /// Puts each row at its own edge and all of them at one height.
    fn place(&self, galley: &mut Galley, lines: &[Line], fill: f32) {
        let widest = galley
            .rows
            .iter()
            .map(|row| row.size.x)
            .fold(fill, f32::max);
        let mut top = 0.0;
        galley.mesh_bounds = Rect::NOTHING;
        for (row, line) in galley.rows.iter_mut().zip(lines) {
            let missing = (self.height - row.size.y).max(0.0);
            row.pos.y = top + if self.drop { missing } else { 0.0 };
            row.pos.x = if line.rtl { widest - row.size.x } else { 0.0 };
            top += row.size.y + missing;
            galley.mesh_bounds |= row.visuals.mesh_bounds.translate(row.pos.to_vec2());
        }
        galley.rect = Rect::from_min_size(Pos2::ZERO, vec2(widest, top));
    }

    /// For a label, which is only read: the galley also carries its words in reading order.
    fn finish_label(&self, set: Set, words: &str) -> Arc<Galley> {
        let mut shared = set.galley;
        let galley = Arc::make_mut(&mut shared);
        self.place(galley, &set.lines, 0.0);
        let words = plain(words);
        let job = Arc::make_mut(&mut galley.job);
        job.sections = vec![LayoutSection {
            leading_space: 0.0,
            wrap_indent: 0.0,
            byte_range: ByteIndex(0)..ByteIndex(words.len()),
            format: self.format.clone(),
        }];
        job.text = words;
        shared
    }

    /// For a field: one glyph for each character, in the order they were typed, each where the
    /// caret before it belongs. A right-to-left row counts from its right edge, so its positions
    /// are negative and its end is at its left.
    fn finish_field(&self, set: Set, fill: f32) -> Arc<Galley> {
        let Set {
            text,
            lines,
            mut galley,
        } = set;
        let sample = sample(self.ui, &self.format.font_id);
        let sample = sample.rows.first().and_then(|row| row.glyphs.first());
        let Some(sample) = sample.filter(|_| galley.rows.len() == lines.len()) else {
            return galley;
        };
        let galley_of_field = Arc::make_mut(&mut galley);
        self.place(galley_of_field, &lines, fill);
        for (row, line) in galley_of_field.rows.iter_mut().zip(&lines) {
            row.ends_with_newline = line.ends;
            self.reorder(row, line, &text, sample);
        }
        Arc::make_mut(&mut galley_of_field.job).text = text;
        galley
    }

    fn reorder(&self, placed: &mut PlacedRow, line: &Line, text: &str, sample: &Glyph) {
        // The caret before each character and the character's width, by its byte in the row.
        let mut spots: Vec<Option<(f32, f32)>> = vec![None; line.range.len()];
        let mut left = 0.0;
        for piece in &line.pieces {
            let galley = self.piece_galley(text, piece);
            let glyphs = galley.rows.first().map_or(&[][..], |row| &row.glyphs);
            let characters: Vec<(usize, char)> = text[piece.range.clone()]
                .char_indices()
                .filter(|(_, c)| !is_control(*c))
                .collect();
            let letters: Vec<char> = characters.iter().map(|(_, c)| *c).collect();
            let found: Vec<(f32, f32)> = match piece.kind {
                Flow::LeftToRight => glyphs
                    .iter()
                    .map(|glyph| (glyph.pos.x, glyph.advance_width))
                    .collect(),
                Flow::Reversed => glyphs
                    .iter()
                    .rev()
                    .map(|glyph| (glyph.max_x(), glyph.advance_width))
                    .collect(),
                Flow::Joined => joined_spots(&letters, glyphs),
            };
            for ((byte, _), (caret, width)) in characters.iter().zip(found) {
                let at = piece.range.start - line.range.start + byte;
                spots[at] = Some((left + caret, width));
            }
            left += galley.size().x;
        }
        let row = Arc::make_mut(&mut placed.row);
        let width = row.size.x;
        let origin = if line.rtl { width } else { 0.0 };
        let baseline = row.glyphs.first().map_or(sample.pos.y, |glyph| glyph.pos.y);
        let vertices = row.visuals.glyph_vertex_range.end as u32;
        let mut previous = (origin, 0.0);
        row.glyphs = text[line.range.clone()]
            .char_indices()
            .map(|(byte, c)| {
                let (caret, advance) = spots[byte].unwrap_or(previous);
                previous = (caret, 0.0);
                let mut glyph = *sample;
                glyph.chr = c;
                glyph.pos = Pos2::new(caret - origin, baseline);
                glyph.advance_width = advance;
                glyph.uv_rect = Default::default();
                // No vertex of its own: selected text keeps its color.
                glyph.first_vertex = vertices;
                glyph
            })
            .collect();
        if line.rtl {
            for vertex in &mut row.visuals.mesh.vertices {
                vertex.pos.x -= width;
            }
            row.visuals.mesh_bounds = row.visuals.mesh_bounds.translate(vec2(-width, 0.0));
            row.size.x = -width;
            placed.pos.x += width;
        }
    }
}

/// The caret before each letter of a joined run and the letter's width. The font draws the run
/// from its last letter to its first, one glyph may stand for two letters, and egui then appends
/// empty glyphs for the letters it thinks are missing.
fn joined_spots(letters: &[char], glyphs: &[Glyph]) -> Vec<(f32, f32)> {
    let Some(first) = letters.first() else {
        return Vec::new();
    };
    // The leftmost cluster is never padded, and the rightmost, that of the first letter, is
    // padded with every letter after its own glyphs.
    let drawn = (1..=letters.len())
        .find_map(|own| {
            let drawn = (glyphs.len() + own).checked_sub(letters.len())?;
            let start = drawn.checked_sub(own)?;
            let padding = glyphs.get(drawn..)?;
            (glyphs[start..drawn].iter().all(|glyph| glyph.chr == *first)
                && padding
                    .iter()
                    .map(|glyph| glyph.chr)
                    .eq(letters[own..].iter().copied()))
            .then_some(drawn)
        })
        .unwrap_or(glyphs.len());
    let is_mark = |c: char| bidi_class(c) == BidiClass::NSM;
    // Each cluster by its first letter. A glyph without a width is a mark on another.
    let mut clusters: Vec<(usize, &Glyph)> = Vec::new();
    let mut next = 0;
    for glyph in glyphs[..drawn].iter().rev() {
        if glyph.advance_width <= 0.0 {
            continue;
        }
        let Some(found) = (next..letters.len()).find(|index| letters[*index] == glyph.chr) else {
            continue;
        };
        clusters.push((if clusters.is_empty() { 0 } else { found }, glyph));
        next = found + 1;
    }
    let mut spots = Vec::with_capacity(letters.len());
    for (index, (start, glyph)) in clusters.iter().enumerate() {
        let end = clusters
            .get(index + 1)
            .map_or(letters.len(), |(start, _)| *start);
        let bases = letters[*start..end]
            .iter()
            .filter(|c| !is_mark(**c))
            .count();
        let share = glyph.advance_width / bases.max(1) as f32;
        let mut caret = glyph.max_x();
        for letter in &letters[*start..end] {
            let width = if is_mark(*letter) { 0.0 } else { share };
            spots.push((caret, width));
            caret -= width;
        }
    }
    spots
}

/// The caret nearest to a point, whichever way the letters around it run.
fn caret_at(galley: &Galley, at: Vec2) -> CCursor {
    let mut before = 0;
    let last = galley.rows.len().saturating_sub(1);
    for (index, row) in galley.rows.iter().enumerate() {
        if at.y < row.max_y() || index == last {
            let count = row.glyphs.len();
            let distance =
                |column: &usize| (row.pos.x + row.x_offset(CharIndex(*column)) - at.x).abs();
            let column = (0..=count)
                .min_by(|a, b| distance(a).total_cmp(&distance(b)))
                .unwrap_or(0);
            return CCursor {
                index: CharIndex(before + column),
                prefer_next_row: column < count,
            };
        }
        before += row.char_count_including_newline().0;
    }
    CCursor::default()
}

/// The word around a caret, for a double click.
fn word_at(text: &str, caret: usize) -> CCursorRange {
    let letters: Vec<char> = text.chars().collect();
    let in_word = |index: usize| {
        letters
            .get(index)
            .is_some_and(|c| c.is_alphanumeric() || bidi_class(*c) == BidiClass::NSM)
    };
    let mut start = caret.min(letters.len());
    while start > 0 && in_word(start - 1) {
        start -= 1;
    }
    let mut end = caret;
    while in_word(end) {
        end += 1;
    }
    CCursorRange::two(CCursor::new(CharIndex(start)), CCursor::new(CharIndex(end)))
}

fn swap_horizontal_arrows(ui: &Ui) {
    ui.input_mut(|input| {
        for event in &mut input.events {
            if let Event::Key { key, .. } = event {
                match *key {
                    Key::ArrowLeft => *key = Key::ArrowRight,
                    Key::ArrowRight => *key = Key::ArrowLeft,
                    _ => {}
                }
            }
        }
    });
}

/// Takes the vertical arrows from the field, which would look for the caret from left to right.
/// Each is one row up or down, and whether it extends the selection.
fn take_vertical_arrows(ui: &Ui) -> Vec<(f32, bool)> {
    let mut taken = Vec::new();
    ui.input_mut(|input| {
        input.events.retain(|event| {
            let Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } = event
            else {
                return true;
            };
            let step = match key {
                Key::ArrowUp => -1.0,
                Key::ArrowDown => 1.0,
                _ => return true,
            };
            if modifiers.command || modifiers.alt || modifiers.ctrl {
                return true;
            }
            taken.push((step, modifiers.shift));
            false
        });
    });
    taken
}

/// What a field holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// One line of words.
    Line,
    /// Words, each paragraph in the direction of its first letter.
    Text,
    /// Code, which reads from the left whatever its strings hold.
    Code,
}

/// A text field that reads and edits right-to-left text the way it is written. Other text keeps
/// egui's own behavior; an empty field waits at the edge the interface starts from.
pub fn field(
    ui: &mut Ui,
    id: Id,
    text: &mut dyn TextBuffer,
    kind: Kind,
    configure: impl for<'t> FnOnce(egui::TextEdit<'t>) -> egui::TextEdit<'t>,
) -> egui::Response {
    let interface_is_rtl = i18n::of(ui.ctx()).is_rtl();
    let multiline = kind != Kind::Line;
    let starts_right = if kind == Kind::Code {
        false
    } else if text.as_str().is_empty() {
        interface_is_rtl
    } else {
        reads_right_to_left(text.as_str())
    };
    let ordered = needs_layout(text.as_str());
    let focused = ui.memory(|memory| memory.has_focus(id));
    let turned = focused && ordered && starts_right;
    let vertical = if focused && ordered {
        take_vertical_arrows(ui)
    } else {
        Vec::new()
    };
    let before = TextEditState::load(ui.ctx(), id).and_then(|state| state.cursor.char_range());
    if turned {
        swap_horizontal_arrows(ui);
    }
    let font = match kind {
        Kind::Code => FontSelection::from(egui::TextStyle::Monospace),
        Kind::Line | Kind::Text => FontSelection::Default,
    }
    .resolve(ui.style());
    let mut layouter = |ui: &Ui, buffer: &dyn TextBuffer, wrap: f32| {
        let row = ui.fonts_mut(|fonts| fonts.row_height(&font));
        let format = TextFormat {
            font_id: font.clone(),
            color: ui.visuals().text_color(),
            line_height: Some(row + ui.spacing().extra_text_line_spacing),
            ..Default::default()
        };
        let width = if multiline { wrap } else { f32::INFINITY };
        if needs_layout(buffer.as_str()) {
            let base = (kind == Kind::Code).then(Level::ltr);
            let key = (
                buffer.as_str(),
                &format,
                wrap.to_bits(),
                kind as u8,
                "field",
            );
            return remembered(ui, key, || {
                let setter = Setter::new(ui, format.clone());
                setter.finish_field(setter.set(buffer.as_str(), base, width), wrap)
            });
        }
        let mut job = LayoutJob::single_section(buffer.as_str().to_owned(), format);
        job.wrap.max_width = width;
        job.break_on_newline = multiline;
        job.keep_trailing_whitespace = true;
        ui.fonts_mut(|fonts| fonts.layout_job(job))
    };
    let edit = match kind {
        Kind::Line => egui::TextEdit::singleline(&mut *text),
        Kind::Text => egui::TextEdit::multiline(&mut *text),
        Kind::Code => egui::TextEdit::multiline(&mut *text).code_editor(),
    };
    let align = match (starts_right, multiline) {
        (true, true) => Align2::RIGHT_TOP,
        (true, false) => Align2::RIGHT_CENTER,
        (false, true) => Align2::LEFT_TOP,
        (false, false) => Align2::LEFT_CENTER,
    };
    let output = configure(edit)
        .id(id)
        .align(align)
        .layouter(&mut layouter)
        .show(ui);
    if turned {
        swap_horizontal_arrows(ui);
    }
    if ordered {
        place_caret(ui, id, &output, text.as_str(), before, &vertical);
    }
    output.response.response
}

/// Whether a text starts from the right: whether its first letter does.
pub fn reads_right_to_left(text: &str) -> bool {
    text.chars()
        .find_map(|c| match bidi_class(c) {
            BidiClass::L => Some(false),
            BidiClass::R | BidiClass::AL => Some(true),
            _ => None,
        })
        .unwrap_or(false)
}

/// Corrects where egui put the caret for the pointer, which it finds from left to right, and
/// moves it for the vertical arrows that were taken from the field.
fn place_caret(
    ui: &Ui,
    id: Id,
    output: &egui::text_edit::TextEditOutput,
    text: &str,
    before: Option<CCursorRange>,
    vertical: &[(f32, bool)],
) {
    let galley = &output.galley;
    let response = &output.response;
    let anchor_id = id.with("anchor");
    let mut range = None;
    if let Some(pointer) = response.interact_pointer_pos()
        && (response.is_pointer_button_down_on() || response.clicked())
    {
        let caret = caret_at(galley, pointer - output.galley_pos);
        let (pressed, extends) =
            ui.input(|input| (input.pointer.any_pressed(), input.modifiers.shift));
        if response.triple_clicked() {
            range = Some(CCursorRange::two(CCursor::default(), galley.end()));
        } else if response.double_clicked() {
            range = Some(word_at(text, caret.index.0));
        } else if pressed && !extends {
            ui.data_mut(|data| data.insert_temp(anchor_id, caret));
            range = Some(CCursorRange::one(caret));
        } else if pressed || response.dragged() {
            let anchor = if pressed {
                before.map_or(caret, |range| range.secondary)
            } else {
                ui.data(|data| data.get_temp(anchor_id)).unwrap_or(caret)
            };
            ui.data_mut(|data| data.insert_temp(anchor_id, anchor));
            range = Some(CCursorRange::two(anchor, caret));
        } else {
            // The release that ends a click: the press already placed the caret.
            range = before;
        }
    }
    for (step, extends) in vertical {
        let Some(from) = range.or(before) else { break };
        let place = galley.pos_from_cursor(from.primary);
        let y = place.center().y + step * place.height();
        let caret = if y < 0.0 {
            CCursor::default()
        } else if y > galley.rect.bottom() {
            galley.end()
        } else {
            caret_at(galley, vec2(place.center().x, y))
        };
        range = Some(if *extends {
            CCursorRange::two(from.secondary, caret)
        } else {
            CCursorRange::one(caret)
        });
    }
    if let Some(range) = range
        && output.state.cursor.char_range() != Some(range)
    {
        let mut state = output.state.clone();
        state.cursor.set_char_range(Some(range));
        state.store(ui.ctx(), id);
        ui.ctx()
            .request_discard("The caret moved in right-to-left text");
    }
}

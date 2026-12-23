//! Indenting, which YAML only takes as spaces. Places in the text count characters, as text fields do.
use std::ops::Range;

pub const INDENT: &str = "  ";

/// The spaces a new line starts with when Enter is pressed at `cursor`.
pub fn new_line_indent(text: &str, cursor: usize) -> String {
    let before = &text[..byte_at(text, cursor)];
    let line = &before[before.rfind('\n').map_or(0, |i| i + 1)..];
    let mut code = line.trim_start_matches(' ');
    let mut width = line.len() - code.len();
    if code.starts_with('#') {
        return " ".repeat(width);
    }
    let dash = width;
    while let Some(rest) = code.strip_prefix("- ") {
        let item = rest.trim_start_matches(' ');
        width += code.len() - item.len();
        code = item;
    }
    let code = code.trim_end();
    if code.ends_with(':') {
        width += INDENT.len();
    } else if !code.contains(": ") {
        // a plain list item: the next one starts below its dash
        width = dash;
    }
    " ".repeat(width)
}

/// Moves every line `selection` touches one step in, or `out`. Returns the selection over the same text.
pub fn shift_lines(text: &mut String, selection: Range<usize>, out: bool) -> Range<usize> {
    let from = byte_at(text, selection.start);
    let to = byte_at(text, selection.end);
    let first = text[..from].rfind('\n').map_or(0, |i| i + 1);
    let mut starts = vec![first];
    // a selection that ends right at the start of a line does not include that line
    starts.extend(
        text[first..to]
            .match_indices('\n')
            .map(|(i, _)| first + i + 1)
            .filter(|start| *start < to),
    );

    let (mut start, mut end) = (selection.start, selection.end);
    // from the last line up, so the places found above stay right
    for line in starts.into_iter().rev() {
        let is_first = line == first;
        if out {
            let spaces = text[line..]
                .bytes()
                .take(INDENT.len())
                .take_while(|b| *b == b' ')
                .count();
            text.replace_range(line..line + spaces, "");
            // a cursor inside the removed spaces lands at the start of its line
            end -= if is_first { spaces.min(to - first) } else { spaces.min(to - line) };
            if is_first {
                start -= spaces.min(from - first);
            }
        } else if !text[line..].starts_with('\n') {
            text.insert_str(line, INDENT);
            end += INDENT.len();
            if is_first && from > first {
                start += INDENT.len();
            }
        }
    }
    start..end
}

/// The first character of a line, counted from 1, or the end of the text.
pub fn line_start(text: &str, line: usize) -> usize {
    text.split_inclusive('\n')
        .take(line.saturating_sub(1))
        .map(|line| line.chars().count())
        .sum()
}

fn byte_at(text: &str, index: usize) -> usize {
    text.char_indices()
        .nth(index)
        .map_or(text.len(), |(byte, _)| byte)
}

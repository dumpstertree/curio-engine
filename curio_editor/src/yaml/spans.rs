use crate::yaml::SpanKind;
use std::ops::Range;

/// Splits YAML text into keys, values and comments.
#[derive(Default)]
pub struct Spans {
    list: Vec<(Range<usize>, SpanKind)>,
    end: usize,
}

impl Spans {
    /// Splits `text` into byte ranges that cover all of it. Works line by line, so it also does for text with mistakes.
    pub fn of(text: &str) -> Vec<(Range<usize>, SpanKind)> {
        let mut spans = Spans::default();
        let mut quote = None;
        let mut flow = 0usize;
        // the column a block of text (after | or >) belongs to: lines further in are part of it
        let mut block = None;
        let mut start = 0;
        for line in text.split_inclusive('\n') {
            let bytes = line.as_bytes();
            let end = start + line.len();
            let indent = bytes.iter().take_while(|b| **b == b' ').count();
            if let Some(parent) = block {
                if line.trim().is_empty() || indent > parent {
                    spans.push(start..end, SpanKind::Value);
                    start = end;
                    continue;
                }
                block = None;
            }

            let mut key_start = indent;
            let mut column = indent;
            // whether a quote here would open a string, rather than be an apostrophe
            let mut fresh = true;
            let mut code_end = line.len();
            let mut i = indent;
            while i < bytes.len() {
                let next_is_gap = bytes.get(i + 1).is_none_or(|b| b.is_ascii_whitespace());
                match (quote, bytes[i]) {
                    (Some(b'"'), b'\\') => i += 1,
                    (Some(q), b) => {
                        if q == b {
                            quote = None;
                        }
                    }
                    (None, b @ (b'"' | b'\'')) if fresh => {
                        quote = Some(b);
                        fresh = false;
                    }
                    (None, b'#') if i == 0 || bytes[i - 1].is_ascii_whitespace() => {
                        code_end = i;
                        break;
                    }
                    (None, b'-') if fresh && flow == 0 && next_is_gap => {
                        column = i;
                        key_start = i + 1;
                    }
                    (None, b':') if next_is_gap || (flow > 0 && i > 0 && matches!(bytes[i - 1], b'"' | b'\'')) => {
                        let gap = bytes[key_start..i]
                            .iter()
                            .take_while(|b| b.is_ascii_whitespace())
                            .count();
                        if flow == 0 {
                            column = key_start + gap;
                        }
                        spans.push(start + key_start + gap..start + i, SpanKind::Key);
                        key_start = i + 1;
                        fresh = true;
                    }
                    (None, b'[' | b'{') if fresh || flow > 0 => {
                        flow += 1;
                        key_start = i + 1;
                        fresh = true;
                    }
                    (None, b',') if flow > 0 => {
                        key_start = i + 1;
                        fresh = true;
                    }
                    (None, b']' | b'}') if flow > 0 => flow -= 1,
                    (None, b) if b.is_ascii_whitespace() => {}
                    _ => fresh = false,
                }
                i += 1;
            }
            if quote.is_none() && flow == 0 && opens_block(&line[..code_end]) {
                block = Some(column);
            }
            spans.push(start + code_end..end, SpanKind::Comment);
            start = end;
        }
        spans.finish(text.len())
    }

    /// What lies between the last span and this one is a value. Neighbours of one kind become one span.
    fn push(&mut self, range: Range<usize>, kind: SpanKind) {
        if range.is_empty() {
            return;
        }
        self.add(self.end..range.start, SpanKind::Value);
        self.end = range.end;
        self.add(range, kind);
    }

    fn add(&mut self, range: Range<usize>, kind: SpanKind) {
        if range.is_empty() {
            return;
        }
        match self.list.last_mut() {
            Some((last, last_kind)) if *last_kind == kind => last.end = range.end,
            _ => self.list.push((range, kind)),
        }
    }

    fn finish(mut self, len: usize) -> Vec<(Range<usize>, SpanKind)> {
        self.add(self.end..len, SpanKind::Value);
        self.list
    }
}

/// Whether the line ends in `|` or `>`, with or without its options, as in `|2-`.
fn opens_block(code: &str) -> bool {
    let last = code.split_whitespace().last().unwrap_or_default();
    let is_marker = last.starts_with(['|', '>'])
        && last[1..]
            .bytes()
            .all(|b| matches!(b, b'+' | b'-' | b'0'..=b'9'));
    // on its own at the start of a line it is the text of a value above
    is_marker && code.trim() != last
}

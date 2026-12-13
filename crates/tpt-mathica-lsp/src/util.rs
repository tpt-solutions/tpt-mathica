//! Position/range helpers and lightweight top-level declaration range
//! discovery, used for diagnostics and hover (spec 9.3 / 14).

use tower_lsp::lsp_types::{Position, Range};

pub fn offset_to_position(src: &str, offset: usize) -> Position {
    let mut line = 0u32;
    let mut col = 0u32;
    for (i, ch) in src.char_indices() {
        if i >= offset { break; }
        if ch == '\n' { line += 1; col = 0; } else { col += 1; }
    }
    Position { line, character: col }
}

pub fn position_to_offset(src: &str, pos: Position) -> usize {
    let mut line = 0u32;
    let mut col = 0u32;
    for (i, ch) in src.char_indices() {
        if line == pos.line && col == pos.character { return i; }
        if ch == '\n' { line += 1; col = 0; } else { col += 1; }
    }
    src.len()
}

pub fn position_in_range(range: &Range, pos: Position) -> bool {
    let after_start = (pos.line, pos.character) >= (range.start.line, range.start.character);
    let before_end = (pos.line, pos.character) <= (range.end.line, range.end.character);
    after_start && before_end
}

fn next_decl_start(src: &str, after: usize) -> Option<usize> {
    let rest = &src[after.min(src.len())..];
    let kw = ["theorem ", "definition ", "conjecture "];
    let mut best: Option<usize> = None;
    for k in kw {
        if let Some(rel) = rest.find(k) {
            let abs = after + rel;
            best = Some(match best { Some(b) => b.min(abs), None => abs });
        }
    }
    best
}

pub fn decl_range_for(src: &str, kind: &str, name: &str) -> Option<Range> {
    let pat = format!("{} {}", kind, name);
    let start = src.find(&pat)?;
    let end_off = next_decl_start(src, start + pat.len()).unwrap_or(src.len());
    Some(Range {
        start: offset_to_position(src, start),
        end: offset_to_position(src, end_off),
    })
}

pub fn full_range(src: &str) -> Range {
    let end = offset_to_position(src, src.len());
    Range { start: Position { line: 0, character: 0 }, end }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offset_and_position_round_trip() {
        let src = "ab\ncd\nef";
        for off in [0usize, 1, 2, 3, 4, 6] {
            let p = offset_to_position(src, off);
            assert_eq!(position_to_offset(src, p), off, "offset {off}");
        }
        assert_eq!(offset_to_position(src, 3), Position { line: 1, character: 0 });
    }

    #[test]
    fn decl_range_spans_to_next_declaration() {
        let src = "theorem a : true := true\ntheorem b : true := true\n";
        let r = decl_range_for(src, "theorem", "a").unwrap();
        assert_eq!(r.start.line, 0);
        assert_eq!(r.end.line, 1);
        assert!(position_in_range(&r, Position { line: 0, character: 3 }));
        assert!(!position_in_range(&r, Position { line: 1, character: 5 }));
    }
}

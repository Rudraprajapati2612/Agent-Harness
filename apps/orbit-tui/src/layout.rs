// Positions are (message, logical line, UTF-8 byte). Visual wraps, margins,
// headers and table padding do not consume document positions.
use crate::{
    document::{Kind, Logical},
    theme::*,
};
use ratatui::prelude::*;
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;
pub type Id = (usize, usize);
pub type Pos = (usize, usize, usize);
pub type Selection = (Pos, Pos);
pub fn width(g: &str) -> usize {
    if g == "\t" { 4 } else { g.width() }
}
pub struct Piece {
    pub x: usize,
    pub line: usize,
    pub bytes: Range<usize>,
}
#[derive(Default)]
pub struct Visual {
    pub block: usize,
    pub parts: Vec<Piece>,
    pub prefix: Row,
    pub action: Option<Id>,
    pub copy: Option<usize>,
}
impl Visual {
    pub fn decoration(block: usize, prefix: Row) -> Self {
        Self {
            block,
            prefix,
            ..Default::default()
        }
    }
    pub fn anchor(&self) -> Pos {
        self.parts
            .first()
            .map_or((self.block, self.action.map_or(0, |a| a.1), 0), |p| {
                (self.block, p.line, p.bytes.start)
            })
    }
    pub fn hit(&self, lines: &[Logical], x: usize) -> Option<Selection> {
        let p = self
            .parts
            .iter()
            .rev()
            .find(|p| p.x <= x)
            .or(self.parts.first())?;
        let mut col = p.x;
        for (i, g) in lines[p.line].text[p.bytes.clone()].grapheme_indices(true) {
            col += width(g);
            if x < col {
                let n = p.bytes.start + i;
                return Some(((self.block, p.line, n), (self.block, p.line, n + g.len())));
            }
        }
        let end = (self.block, p.line, p.bytes.end);
        Some((end, end))
    }
    pub fn paint(
        &self,
        lines: &[Logical],
        selection: Option<Selection>,
        hits: &[Selection],
        active: Option<Selection>,
        focus: Option<Id>,
    ) -> Row {
        let mut row = self.prefix.clone();
        if focus.is_some() && focus == self.action {
            row = row.bg(SELECT).bold()
        }
        for p in &self.parts {
            let l = &lines[p.line];
            let padding = p.x.saturating_sub(row.width());
            if padding > 0 {
                row.push_span(" ".repeat(padding))
            }
            let mut start = 0;
            let key = (self.block, p.line, p.bytes.start);
            let mut hit = hits.partition_point(|(_, b)| *b <= key);
            for span in &l.spans.spans {
                let end = start + span.content.len();
                let a = start.max(p.bytes.start);
                let b = end.min(p.bytes.end);
                if a < b && selection.is_none() && hits.is_empty() {
                    row.push_span(Span::styled(l.text[a..b].replace('\t', "    "), span.style));
                } else if a < b {
                    let mut from = a;
                    let mut style = None;
                    for (i, grapheme) in l.text[a..b].grapheme_indices(true) {
                        let pos = (self.block, p.line, a + i);
                        let next = (self.block, p.line, a + i + grapheme.len());
                        while hit < hits.len() && hits[hit].1 <= pos {
                            hit += 1
                        }
                        let value = if selection.is_some_and(|(s, e)| s < next && pos < e) {
                            span.style.bg(SELECT)
                        } else if let Some(&m) = hits.get(hit)
                            && m.0 < next
                        {
                            span.style
                                .bg(if Some(m) == active { BRAND } else { WARN })
                                .fg(BG)
                        } else {
                            span.style
                        };
                        if let Some(old) = style
                            && value != old
                        {
                            row.push_span(Span::styled(
                                l.text[from..a + i].replace('\t', "    "),
                                old,
                            ));
                            from = a + i;
                        }
                        style = Some(value);
                    }
                    row.push_span(Span::styled(
                        l.text[from..b].replace('\t', "    "),
                        style.unwrap(),
                    ))
                }
                start = end;
                if end >= p.bytes.end {
                    break;
                }
            }
        }
        row
    }
}
fn wrap_ranges(text: &str, w: usize) -> Vec<Range<usize>> {
    let mut out = vec![];
    let (mut start, mut x, mut space) = (0, 0, None);
    for (i, g) in text.grapheme_indices(true) {
        if g == "\n" {
            out.push(start..i);
            start = i + 1;
            x = 0;
            space = None;
            continue;
        }
        let n = width(g);
        if x + n > w && i > start {
            let cut = if g.trim().is_empty() {
                i
            } else {
                space.filter(|&v| v > start).unwrap_or(i)
            };
            out.push(start..cut);
            start = cut;
            x = text[cut..i].graphemes(true).map(width).sum::<usize>();
            space = None;
            if x + n > w && i > start {
                out.push(start..i);
                start = i;
                x = 0
            }
        }
        x += n;
        if g.trim().is_empty() && i > start {
            space = Some(i + g.len())
        }
    }
    out.push(start..text.len());
    out
}
pub fn flow(rows: &mut Vec<Visual>, id: Id, l: &Logical, w: usize, first: Row, rest: Row) {
    let x = first.width();
    for (i, bytes) in wrap_ranges(&l.text, w.saturating_sub(x).max(4))
        .into_iter()
        .enumerate()
    {
        let mut v = Visual::decoration(id.0, if i == 0 { first.clone() } else { rest.clone() });
        if matches!(l.kind, Kind::Heading(_)) {
            v.action = Some(id)
        }
        v.parts.push(Piece {
            x,
            line: id.1,
            bytes,
        });
        rows.push(v)
    }
}
pub fn table(
    rows: &mut Vec<Visual>,
    block: usize,
    start: usize,
    cells: &[Logical],
    cols: usize,
    w: usize,
) {
    let gap = if w >= 100 { 3 } else { 2 };
    if cols * (9 + gap) > w {
        for (j, l) in cells.iter().enumerate() {
            if j % cols == 0 && j > 0 {
                rows.push(Visual::decoration(block, Row::default()))
            }
            let label = if j < cols {
                "  ".into()
            } else {
                format!("  {}  ", cells[j % cols].text.replace('\n', " "))
            };
            let label = if label.width() > w / 2 {
                "  ".into()
            } else {
                label
            };
            flow(
                rows,
                (block, start + j),
                l,
                w,
                line(&label, MUTED),
                line(" ".repeat(label.width()), MUTED),
            );
        }
        return;
    }
    let mut widths = vec![4; cols];
    for (j, l) in cells.iter().enumerate() {
        widths[j % cols] = widths[j % cols].max(l.width())
    }
    let available = w - 2 - (cols - 1) * gap;
    let mut cap = available / cols;
    while widths.iter().map(|v| (*v).min(cap + 1)).sum::<usize>() <= available && cap < available {
        cap += 1
    }
    widths.iter_mut().for_each(|v| *v = (*v).min(cap));
    for (r, chunk) in cells.chunks(cols).enumerate() {
        let top = rows.len();
        let mut x = 2;
        for (j, l) in chunk.iter().enumerate() {
            for (i, bytes) in wrap_ranges(&l.text, widths[j]).into_iter().enumerate() {
                if top + i == rows.len() {
                    rows.push(Visual::decoration(block, Row::default()))
                }
                if r % 2 == 1 {
                    rows[top + i].prefix = Row::default().bg(SURFACE)
                }
                rows[top + i].parts.push(Piece {
                    x,
                    line: start + r * cols + j,
                    bytes,
                })
            }
            x += widths[j] + gap;
        }
        if r == 0 {
            rows.push(Visual::decoration(
                block,
                line(format!("  {}", "─".repeat(x - gap - 2)), BORDER),
            ))
        }
    }
}

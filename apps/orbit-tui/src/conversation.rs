use crate::{protocol::clean, theme::*};
use ratatui::prelude::*;
use std::time::Instant;
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

pub fn wrap(t: &str, w: usize) -> Vec<String> {
    let mut lines = vec![];
    for raw in t.split('\n') {
        let mut row = String::new();
        let mut x = 0;
        for word in raw.split_word_bounds() {
            if x > 0 && x + word.width() > w && word.width() <= w {
                lines.push(std::mem::take(&mut row));
                x = 0
            }
            for g in word.graphemes(true) {
                if x + g.width() > w {
                    lines.push(std::mem::take(&mut row));
                    x = 0
                }
                row.push_str(g);
                x += g.width()
            }
        }
        lines.push(row)
    }
    lines
}
fn markdown(t: &str, fenced: bool) -> Row {
    let mut l = Row::default();
    if fenced || t.starts_with("```") {
        l.push_span(s(t, CYAN));
        return l.bg(SURFACE);
    }
    let heading = t.starts_with('#');
    let mut bold = heading;
    for part in t.trim_start_matches('#').split("**") {
        for (i, t) in part.split('`').enumerate() {
            let color = if i % 2 == 1 {
                AMBER
            } else if t.starts_with("- ") {
                SECOND
            } else {
                TEXT
            };
            for token in t.split_inclusive(' ') {
                let v = s(
                    token,
                    if token.contains('/') && token.contains('.') {
                        CYAN
                    } else {
                        color
                    },
                );
                l.push_span(if bold { v.bold() } else { v })
            }
        }
        bold = !bold;
    }
    l
}
fn markdown_rows(t: &str, fenced: bool, w: usize) -> Vec<Row> {
    let styled = markdown(t, fenced);
    let plain = styled
        .spans
        .iter()
        .map(|s| s.content.as_ref())
        .collect::<String>();
    let mut spans = styled.spans.iter();
    let mut span = spans.next();
    let mut used = 0;
    wrap(&plain, w)
        .into_iter()
        .map(|text| {
            let mut row = line("  ", TEXT).style(styled.style);
            let mut remaining = text.len();
            while remaining > 0 {
                let part = span.unwrap();
                let n = remaining.min(part.content.len() - used);
                row.push_span(Span::styled(
                    part.content[used..used + n].to_owned(),
                    part.style,
                ));
                remaining -= n;
                used += n;
                if used == part.content.len() {
                    span = spans.next();
                    used = 0;
                }
            }
            row
        })
        .collect()
}

pub struct Tool {
    pub id: String,
    pub op: String,
    pub target: String,
    pub result: Option<(bool, String)>,
    pub since: Instant,
}
impl Tool {
    fn explore(&self) -> bool {
        matches!(
            self.op.as_str(),
            "Read" | "Search" | "List" | "Read local" | "Search code"
        )
    }
    fn row(&self, w: usize) -> (Row, bool) {
        let (icon, color, detail) = match &self.result {
            Some((true, d)) => ("✓", OK, d.as_str()),
            Some((false, d)) => ("✗", FAIL, d.as_str()),
            None => ("⠋", ACTIVE, "running"),
        };
        let left = Line::from(vec![
            s(format!("  {icon} "), color),
            s(
                format!(
                    "{:<8}",
                    if self.op.len() >= 8 {
                        format!("{} ", self.op)
                    } else {
                        self.op.clone()
                    }
                ),
                if self.result.is_none() {
                    ACTIVE
                } else {
                    SECOND
                },
            ),
            s(&self.target, if self.op == "Run" { TEXT } else { CYAN }),
        ]);
        if detail.contains('\n') || self.target.contains('\n') || left.width() + detail.width() > w
        {
            (left, true)
        } else {
            (
                pair(
                    left,
                    line(detail, if color == FAIL { FAIL } else { MUTED }),
                    w,
                ),
                false,
            )
        }
    }
}
enum Block {
    User(String),
    Text {
        id: String,
        body: String,
        first: bool,
        fenced: bool,
    },
    Tools(Vec<Tool>),
    Notice(String, Color),
}
#[derive(Default, Debug, PartialEq)]
pub enum ScrollMode {
    #[default]
    FollowingLatest,
    ReadingHistory,
}

#[derive(Default)]
pub struct ConversationScroll {
    pub mode: ScrollMode,
    pub offset: usize,
    pub height: usize,
    pub content: usize,
    pub unread: bool,
}
impl ConversationScroll {
    pub fn max_offset(&self) -> usize {
        self.content.saturating_sub(self.height)
    }
    pub fn follow(&mut self) {
        self.mode = ScrollMode::FollowingLatest;
        self.offset = self.max_offset();
        self.unread = false;
    }
    pub fn move_by(&mut self, delta: isize) {
        self.offset = self.offset.saturating_add_signed(delta);
        if self.offset >= self.max_offset() {
            self.follow()
        } else {
            self.mode = ScrollMode::ReadingHistory;
        }
    }
    fn layout(&mut self, content: usize, height: usize) {
        self.content = content;
        self.height = height;
        if self.mode == ScrollMode::FollowingLatest || self.offset >= self.max_offset() {
            self.follow();
        }
    }
}

// Blocks are append-only. Within a block, count displayed text without
// continuation indents so the same character stays in view after reflow.
fn anchor_len(row: &Row) -> usize {
    match row.spans.first().map(|s| s.content.as_ref()) {
        Some("  " | "│ " | "    ") => row.spans[1..]
            .iter()
            .map(|s| s.content.len())
            .sum::<usize>()
            .max(1),
        // Headers, separators, tool summaries and blank rows are atomic.
        _ => 1,
    }
}

#[derive(Default)]
pub struct Conversation {
    blocks: Vec<Block>,
    running: Vec<(usize, usize)>,
    cache: Vec<Row>,
    width: usize,
    dirty: Option<usize>,
    offsets: Vec<usize>,
    pub scroll: ConversationScroll,
    pub expanded: bool,
}
impl Conversation {
    fn invalidate(&mut self, i: usize) {
        self.dirty = Some(self.dirty.unwrap_or(i).min(i))
    }
    fn changed(&mut self, i: usize) {
        if self.scroll.mode == ScrollMode::ReadingHistory {
            self.scroll.unread = true;
        }
        self.invalidate(i)
    }
    fn add(&mut self, b: Block) {
        self.changed(self.blocks.len());
        self.blocks.push(b)
    }
    pub fn toggle(&mut self) {
        self.expanded = !self.expanded;
        self.invalidate(0)
    }
    pub fn user(&mut self, text: String) {
        self.add(Block::User(clean(&text)))
    }
    pub fn notice(&mut self, text: String, c: Color) {
        self.add(Block::Notice(clean(&text), c))
    }
    pub fn delta(&mut self, id: String, text: String) {
        // A delta invalidates only the unfinished logical line. Completed lines
        // retain their styled rows until the terminal width changes.
        let text = clean(&text);
        let mut parts = text.split('\n');
        let first = parts.next().unwrap_or("");
        if let Some(Block::Text { id: last, body, .. }) = self.blocks.last_mut()
            && last == &id
        {
            body.push_str(first);
            self.changed(self.blocks.len() - 1);
        } else {
            self.add(Block::Text {
                id: id.clone(),
                body: first.into(),
                first: true,
                fenced: false,
            })
        }
        for part in parts {
            let fenced = matches!(self.blocks.last(),Some(Block::Text{body,fenced,..}) if *fenced!=body.starts_with("```"));
            self.add(Block::Text {
                id: id.clone(),
                body: part.into(),
                first: false,
                fenced,
            });
        }
    }
    pub fn tool(&mut self, id: String, op: String, target: String) {
        let tool = Tool {
            id,
            op: clean(&op),
            target: clean(&target),
            result: None,
            since: Instant::now(),
        };
        if let Some(Block::Tools(v)) = self.blocks.last_mut()
            && v[0].explore() == tool.explore()
        {
            v.push(tool);
            let slot = v.len() - 1;
            self.running.push((self.blocks.len() - 1, slot));
            self.changed(self.blocks.len() - 1)
        } else {
            self.running.push((self.blocks.len(), 0));
            self.add(Block::Tools(vec![tool]))
        }
    }
    pub fn result(&mut self, id: &str, ok: bool, detail: String) {
        for (index, &(block, slot)) in self.running.iter().enumerate().rev() {
            if let Block::Tools(tools) = &mut self.blocks[block]
                && tools[slot].id == id
            {
                tools[slot].result = Some((ok, clean(&detail)));
                self.running.remove(index);
                self.changed(block);
                break;
            }
        }
    }
    pub fn active(&self) -> Option<&Tool> {
        let &(block, slot) = self.running.last()?;
        match &self.blocks[block] {
            Block::Tools(tools) => Some(&tools[slot]),
            _ => unreachable!(),
        }
    }
    pub fn finish(&mut self) {
        while let Some(t) = self.active() {
            self.result(&t.id.clone(), false, "stopped".into())
        }
    }
    pub fn rows(&mut self, w: usize, h: usize, spinner: &str) -> Vec<Row> {
        if self.width != w {
            self.width = w;
            self.invalidate(0)
        }
        if let Some(from) = self.dirty.take() {
            let anchor = if self.scroll.mode == ScrollMode::ReadingHistory
                && self.scroll.offset < self.cache.len()
            {
                let index = self
                    .offsets
                    .partition_point(|&start| start <= self.scroll.offset)
                    - 1;
                (index >= from).then(|| {
                    let pos: usize = self.cache[self.offsets[index]..self.scroll.offset]
                        .iter()
                        .map(anchor_len)
                        .sum();
                    (index, pos)
                })
            } else {
                None
            };
            self.cache
                .truncate(self.offsets.get(from).copied().unwrap_or(self.cache.len()));
            self.offsets.truncate(from);
            for b in &self.blocks[from..] {
                self.offsets.push(self.cache.len());
                if !self.cache.is_empty() && !matches!(b, Block::Text { first: false, .. }) {
                    self.cache.push(Row::default())
                }
                match b {
                    Block::User(t) => {
                        self.cache.push(line("│ USER", BRAND).bold());
                        self.cache.extend(
                            wrap(t, w - 2)
                                .into_iter()
                                .map(|v| Line::from(vec![s("│ ", BRAND), s(v, TEXT)])),
                        );
                    }
                    Block::Text {
                        body,
                        first,
                        fenced,
                        ..
                    } => {
                        if *first {
                            self.cache.push(if body.starts_with("**") {
                                rule(w)
                            } else {
                                line("  ORBIT", MUTED).bold()
                            });
                        }
                        self.cache.extend(markdown_rows(body, *fenced, w - 2));
                    }
                    Block::Notice(t, c) => {
                        for v in wrap(t, w - 2) {
                            let mut l = Row::from("  ");
                            for part in v.split_inclusive(' ') {
                                l.push_span(s(
                                    part,
                                    if part.starts_with('+') {
                                        OK
                                    } else if part.starts_with('-') {
                                        FAIL
                                    } else {
                                        *c
                                    },
                                ))
                            }
                            self.cache.push(l)
                        }
                    }
                    Block::Tools(v) => {
                        if v[0].explore() && v.iter().all(|t| matches!(t.result, Some((true, _)))) {
                            let n = v
                                .iter()
                                .filter(|t| matches!(t.op.as_str(), "Search" | "Search code"))
                                .count();
                            let label = format!(
                                "Explored {} files and {n} search{}",
                                v.len() - n,
                                if n == 1 { "" } else { "es" }
                            );
                            let secs: f64 = v
                                .iter()
                                .filter_map(|t| {
                                    t.result
                                        .as_ref()?
                                        .1
                                        .split_whitespace()
                                        .last()?
                                        .trim_end_matches('s')
                                        .parse::<f64>()
                                        .ok()
                                })
                                .sum();
                            self.cache.push(pair(
                                Line::from(vec![
                                    s(if self.expanded { "  ▾ " } else { "  ▸ " }, BRAND),
                                    s(label, TEXT),
                                    s("  (Tab to toggle)", MUTED),
                                ]),
                                line(format!("{secs:.2}s"), MUTED),
                                w,
                            ));
                            if !self.expanded {
                                continue;
                            }
                        }
                        for t in v {
                            let (mut row, separate) = t.row(w);
                            let target = row.width() > w || t.target.contains('\n');
                            if target {
                                row.spans.truncate(2);
                                self.cache.push(row);
                                self.cache.extend(
                                    wrap(&t.target, w - 4)
                                        .into_iter()
                                        .map(|v| Line::from(vec![s("    ", TEXT), s(v, CYAN)])),
                                );
                            } else {
                                self.cache.push(row);
                            }
                            if let Some((ok, detail)) = &t.result
                                && (self.expanded || !t.explore() || !ok)
                                && separate
                            {
                                self.cache.extend(wrap(detail, w - 4).into_iter().map(|v| {
                                    Line::from(vec![
                                        s("    ", TEXT),
                                        s(v, if *ok { MUTED } else { FAIL }),
                                    ])
                                }));
                            }
                        }
                    }
                }
            }
            if let Some((index, mut pos)) = anchor {
                let start = self.offsets[index];
                let end = self
                    .offsets
                    .get(index + 1)
                    .copied()
                    .unwrap_or(self.cache.len());
                for i in start..end {
                    self.scroll.offset = i;
                    let len = anchor_len(&self.cache[i]);
                    if pos < len {
                        break;
                    }
                    pos -= len;
                }
            }
        }
        self.scroll.layout(self.cache.len(), h);
        let mut rows = self.cache[self.scroll.offset..]
            .iter()
            .take(h)
            .cloned()
            .collect::<Vec<_>>();
        for l in &mut rows {
            if let Some(icon) = l.spans.first_mut()
                && icon.content == "  ⠋ "
            {
                icon.content = format!("  {spinner} ").into()
            }
        }
        rows
    }
}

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
    let mut l = line("  ", TEXT);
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
pub struct Tool {
    pub id: String,
    pub op: String,
    pub target: String,
    pub result: Option<(bool, String)>,
    pub since: Instant,
}
impl Tool {
    fn explore(&self) -> bool {
        matches!(self.op.as_str(), "Read" | "Search" | "List")
    }
    fn row(&self, w: usize) -> Row {
        let (icon, color, detail) = match &self.result {
            Some((true, d)) => ("✓", OK, d.as_str()),
            Some((false, d)) => ("✗", FAIL, d.as_str()),
            None => ("⠋", ACTIVE, "running"),
        };
        pair(
            Line::from(vec![
                s(format!("  {icon} "), color),
                s(
                    format!("{:<8}", self.op),
                    if self.result.is_none() {
                        ACTIVE
                    } else {
                        SECOND
                    },
                ),
                s(&self.target, if self.op == "Run" { TEXT } else { CYAN }),
            ]),
            line(detail, if color == FAIL { FAIL } else { MUTED }),
            w,
        )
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
#[derive(Default)]
pub struct Conversation {
    blocks: Vec<Block>,
    cache: Vec<Row>,
    width: usize,
    dirty: Option<usize>,
    offsets: Vec<usize>,
    pub top: Option<usize>,
    pub bottom: usize,
    pub expanded: bool,
}
impl Conversation {
    fn invalidate(&mut self, i: usize) {
        self.dirty = Some(self.dirty.unwrap_or(i).min(i))
    }
    fn add(&mut self, b: Block) {
        self.invalidate(self.blocks.len());
        self.blocks.push(b)
    }
    pub fn toggle(&mut self) {
        self.expanded = !self.expanded;
        self.invalidate(0)
    }
    pub fn user(&mut self, text: String) {
        self.add(Block::User(clean(&text)));
        self.top = None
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
            self.invalidate(self.blocks.len() - 1);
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
            self.invalidate(self.blocks.len() - 1)
        } else {
            self.add(Block::Tools(vec![tool]))
        }
    }
    pub fn result(&mut self, id: &str, ok: bool, detail: String) {
        for (i, b) in self.blocks.iter_mut().enumerate().rev() {
            if let Block::Tools(v) = b
                && let Some(t) = v.iter_mut().find(|t| t.id == id && t.result.is_none())
            {
                t.result = Some((ok, clean(&detail)));
                self.invalidate(i);
                break;
            }
        }
    }
    pub fn active(&self) -> Option<&Tool> {
        self.blocks.iter().rev().find_map(|b| match b {
            Block::Tools(v) => v.iter().rev().find(|t| t.result.is_none()),
            _ => None,
        })
    }
    pub fn finish(&mut self) {
        while let Some(t) = self.active() {
            self.result(&t.id.clone(), false, "stopped".into())
        }
    }
    pub fn scroll(&mut self, n: isize) {
        let y = self.top.unwrap_or(self.bottom).saturating_add_signed(n);
        self.top = (y < self.bottom).then_some(y);
    }
    pub fn rows(&mut self, w: usize, h: usize, spinner: &str) -> Vec<Row> {
        if self.width != w {
            self.width = w;
            self.invalidate(0)
        }
        if let Some(from) = self.dirty.take() {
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
                        for v in wrap(body, w - 2) {
                            self.cache.push(markdown(&v, *fenced))
                        }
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
                            let n = v.iter().filter(|t| t.op == "Search").count();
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
                        self.cache.extend(v.iter().map(|t| t.row(w)))
                    }
                }
            }
        }
        self.bottom = self.cache.len().saturating_sub(h);
        let start = self.top.unwrap_or(self.bottom).min(self.bottom);
        let mut rows = self.cache[start..]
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
        if start < self.bottom
            && let Some(last) = rows.last_mut()
        {
            *last = line("  ↓ More below · End to follow", CYAN)
        }
        rows
    }
}

use crate::{
    protocol::{Patch, clean},
    theme::*,
};
use crossterm::event::KeyCode::{self, *};
use ratatui::prelude::*;
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

struct Hunk {
    title: String,
    closed: bool,
    lines: Vec<(String, String, String)>,
}
struct File {
    path: String,
    raw: String,
    counts: Row,
    hunks: Vec<Hunk>,
}
#[derive(Default)]
pub struct Diff {
    files: Vec<File>,
    index: usize,
    top: usize,
    x: usize,
}

fn number(s: &str) -> usize {
    s.get(1..)
        .unwrap_or("")
        .split(',')
        .next()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0)
}
impl From<Patch> for File {
    fn from(p: Patch) -> Self {
        let mut hunks = Vec::<Hunk>::new();
        let (mut old, mut new) = (0, 0);
        for raw in clean(&p.patch).lines() {
            if raw.starts_with("@@") {
                let mut parts = raw.split_whitespace().skip(1);
                old = number(parts.next().unwrap_or(""));
                new = number(parts.next().unwrap_or(""));
                hunks.push(Hunk {
                    title: raw.into(),
                    closed: false,
                    lines: vec![],
                });
            } else if let Some(h) = hunks.last_mut() {
                let mut a = String::new();
                let mut b = String::new();
                if raw.starts_with([' ', '-']) {
                    a = old.to_string();
                    old += 1
                }
                if raw.starts_with([' ', '+']) {
                    b = new.to_string();
                    new += 1
                }
                h.lines.push((a, b, raw.into()));
            }
        }
        if hunks.is_empty() {
            hunks.push(Hunk {
                title: if p.patch.is_empty() {
                    "Empty file".into()
                } else {
                    clean(&p.patch).replace('\n', " ")
                },
                closed: false,
                lines: vec![],
            })
        }
        Self {
            path: clean(&p.path),
            raw: crate::protocol::plain(&p.patch),
            counts: Line::from(vec![
                s(format!("+{} ", p.added), OK),
                s(format!("-{}", p.removed), FAIL),
            ]),
            hunks,
        }
    }
}
fn code((a, b, text): &(String, String, String), x: usize, w: usize) -> Row {
    let (fg, bg) = match text.as_bytes().first() {
        Some(b'+') => (ADD, ADD_BG),
        Some(b'-') => (DEL, DEL_BG),
        _ => (SECOND, BG),
    };
    let mut row = line(format!("{a:>3} {b:>3} "), SECOND).bg(bg);
    row.push_span(s(format!("{} ", text.chars().next().unwrap_or(' ')), fg));
    let mut col = 0;
    let mut visible = String::new();
    for g in text.get(1..).unwrap_or("").graphemes(true) {
        if col >= x {
            visible.push_str(g)
        }
        col += g.width();
        if col >= x + w {
            break;
        }
    }
    for word in visible.split_word_bounds() {
        row.push_span(s(
            word,
            match word {
                "import" | "export" | "from" | "const" | "let" | "fn" | "interface" | "if"
                | "return" | "async" | "await" | "new" | "number" | "string" => AMBER,
                _ => fg,
            },
        ))
    }
    row
}
impl Diff {
    pub fn current_patch(&self) -> String {
        let Some(file) = self.files.get(self.index) else {
            return String::new();
        };
        if file.raw.starts_with("@@") {
            format!(
                "--- a/{}\n+++ b/{}\n{}\n",
                file.path,
                file.path,
                file.raw.trim_end_matches('\n')
            )
        } else {
            file.raw.clone()
        }
    }
    pub fn load(&mut self, p: Vec<Patch>) {
        *self = Self {
            files: p.into_iter().map(File::from).collect(),
            ..Self::default()
        }
    }
    pub fn scroll(&mut self, delta: isize) {
        self.top = self.top.saturating_add_signed(delta)
    }
    pub fn key(&mut self, k: KeyCode) {
        let len = self.files.len();
        if len == 0 {
            return;
        }
        let file = &mut self.files[self.index];
        match k {
            Tab | BackTab => {
                self.index = (self.index + if k == Tab { 1 } else { len - 1 }) % len;
                self.top = 0;
                self.x = 0
            }
            Left => self.x = self.x.saturating_sub(4),
            Right => self.x += 4,
            Up => self.top = self.top.saturating_sub(1),
            Down => self.top = self.top.saturating_add(1),

            Char(' ') => {
                let mut start = 0;
                for h in &mut file.hunks {
                    let end = start + 1 + if h.closed { 0 } else { h.lines.len() };
                    if self.top < end {
                        h.closed = !h.closed;
                        self.top = start;
                        break;
                    }
                    start = end;
                }
            }
            _ => {}
        }
    }
    pub fn rows(&mut self, w: usize, height: usize) -> Vec<Row> {
        let Some(file) = self.files.get(self.index) else {
            return vec![line(
                "No Orbit file changes in this session.   Esc Return",
                MUTED,
            )];
        };
        let mut tabs = line(format!("▸ {}", file.path), BRAND).bold();
        for f in self
            .files
            .iter()
            .cycle()
            .skip(self.index + 1)
            .take(self.files.len() - 1)
        {
            if tabs.width() + f.path.width() + file.counts.width() + 4 > w {
                break;
            }
            tabs.push_span(s(format!("  {}", f.path), MUTED));
        }
        let mut rows = vec![pair(tabs, file.counts.clone(), w), rule(w)];
        let len: usize = file
            .hunks
            .iter()
            .map(|h| 1 + if h.closed { 0 } else { h.lines.len() })
            .sum();
        self.top = self
            .top
            .min(len.saturating_sub(height.saturating_sub(4).max(1)));
        let mut skip = self.top;
        let limit = height.saturating_sub(2);
        for h in &file.hunks {
            if rows.len() >= limit {
                break;
            }
            if skip == 0 {
                rows.push(line(
                    format!(
                        " {}{}",
                        h.title,
                        if h.closed { "  ··· collapsed" } else { "" }
                    ),
                    CYAN,
                ))
            } else {
                skip -= 1
            }
            if h.closed {
                continue;
            }
            if skip >= h.lines.len() {
                skip -= h.lines.len();
                continue;
            }
            rows.extend(
                h.lines[skip..]
                    .iter()
                    .take(limit.saturating_sub(rows.len()))
                    .map(|l| code(l, self.x, w)),
            );
            skip = 0;
        }
        if let Some(next) = self
            .files
            .get(self.index + 1)
            .filter(|_| rows.len() + 7 <= limit)
            && let Some(h) = next.hunks.last()
        {
            rows.push(rule(w));
            rows.push(line(format!(" ··· unchanged lines ({}) ···", next.path), MUTED).bg(SURFACE));
            rows.push(line(format!(" {} {}", h.title, next.path), CYAN));
            rows.extend(h.lines.iter().take(4).map(|l| code(l, self.x, w)));
        }
        rows.push(rule(w));
        rows.push(line(if w<95{"Tab / Shift+Tab Files · Space Fold · ←/→ Pan · Esc Return"}else{"Tab Next file   Shift+Tab Previous file   Space Collapse or expand   Esc Return to conversation"},MUTED));
        rows
    }
}

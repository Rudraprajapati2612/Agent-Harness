use crate::layout::width;
use crate::protocol::plain;
use crossterm::event::{KeyCode::*, KeyEvent, KeyModifiers as M};
use std::{cell::RefCell, rc::Rc};
use unicode_segmentation::UnicodeSegmentation;

type Snapshot = (String, usize, Option<usize>);
#[derive(Default)]
pub struct Editor {
    pub text: String,
    pub pos: usize,
    pub expanded: bool,
    pub area: ratatui::layout::Rect,
    pub top: usize,
    pub anchor: Option<usize>,
    pub dragging: bool,
    manual: bool,
    preferred: Option<usize>,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    history: Vec<String>,
    index: usize,
    draft: String,
    wrapped: RefCell<Option<WrapCache>>,
}
struct WrapCache {
    width: usize,
    starts: Rc<Vec<usize>>,
    // Logical line and grapheme column at each soft wrap.
    logical: Vec<(usize, usize)>,
    chars: usize,
}

pub struct Layout {
    pub starts: Rc<Vec<usize>>,
    pub lines: usize,
    pub chars: usize,
    pub ln: usize,
    pub col: usize,
    pub x: usize,
    pub y: usize,
}
impl Editor {
    pub fn take(&mut self, remember: bool) -> String {
        self.wrapped.take();
        self.pos = 0;
        self.undo.clear();
        self.redo.clear();
        self.anchor = None;
        self.top = 0;
        self.follow();
        if remember {
            self.history.push(self.text.clone());
        }
        self.index = self.history.len();
        std::mem::take(&mut self.text)
    }
    pub fn insert(&mut self, value: &str) {
        self.wrapped.take();
        let s = plain(&value.replace("\r\n", "\n").replace('\r', "\n"));
        self.record();
        self.index = self.history.len();
        self.remove_selection();
        self.text.insert_str(self.pos, &s);
        self.pos += s.len();
        self.snap();
    }
    pub fn follow(&mut self) {
        self.manual = false;
        self.preferred = None
    }
    pub fn scroll(&mut self, d: isize, w: usize) {
        self.manual = true;
        self.top = self.top.saturating_add_signed(d).min(
            self.layout(w)
                .starts
                .len()
                .saturating_sub(self.area.height as usize),
        )
    }
    pub fn viewport(&mut self, y: usize, total: usize, h: usize) {
        if !self.manual {
            self.top = self.top.min(y).max((y + 1).saturating_sub(h))
        }
        self.top = self.top.min(total.saturating_sub(h));
    }
    pub fn selection(&self) -> Option<std::ops::Range<usize>> {
        self.anchor
            .filter(|a| *a != self.pos)
            .map(|a| a.min(self.pos)..a.max(self.pos))
    }
    fn remove_selection(&mut self) -> bool {
        let r = self.selection();
        self.anchor = None;
        if let Some(r) = r {
            self.pos = r.start;
            self.text.drain(r);
            true
        } else {
            false
        }
    }
    fn snapshot(&self) -> Snapshot {
        (self.text.clone(), self.pos, self.anchor)
    }
    fn record(&mut self) {
        self.follow();
        self.redo.clear();
        while !self.undo.is_empty()
            && (self.undo.len() >= 128
                || self.undo.iter().map(|v| v.0.len()).sum::<usize>() > 8_000_000)
        {
            self.undo.remove(0);
        }
        self.undo.push(self.snapshot());
    }
    pub fn reuse(&mut self, s: &str) {
        self.record();
        self.index = self.history.len();
        self.text = s.into();
        self.pos = s.len();
        self.anchor = None;
        self.wrapped.take();
    }
    pub fn place(&mut self, l: &Layout, y: usize, x: usize) {
        self.pos = l.starts[y.min(l.starts.len() - 1)];
        let mut col = 0;
        for g in self.text[self.pos..].graphemes(true) {
            col += width(g);
            if g == "\n" || col > x || l.starts.get(y + 1) == Some(&(self.pos + g.len())) {
                break;
            }
            self.pos += g.len();
        }
    }
    fn snap(&mut self) {
        if self.pos < self.text.len() {
            self.pos = self
                .text
                .grapheme_indices(true)
                .find(|(i, _)| *i >= self.pos)
                .map_or(self.text.len(), |v| v.0);
        }
    }
    pub fn layout(&self, w: usize) -> Layout {
        let mut cache = self.wrapped.borrow_mut();
        if cache.as_ref().is_none_or(|v| v.width != w) {
            let mut starts = vec![0];
            let (mut ln, mut col, mut chars) = (1, 1, 0);
            let mut logical = vec![(ln, col)];
            let mut x = 0;
            for (i, g) in self.text.grapheme_indices(true) {
                let n = width(g);
                chars += g.chars().count();
                if g == "\n" {
                    starts.push(i + 1);
                    ln += 1;
                    col = 1;
                    logical.push((ln, col));
                    x = 0;
                    continue;
                }
                if x + n > w {
                    starts.push(i);
                    logical.push((ln, col));
                    x = 0
                }
                x += n;
                col += 1;
            }
            if x == w && w > 0 {
                starts.push(self.text.len());
                logical.push((ln, col))
            }
            *cache = Some(WrapCache {
                width: w,
                starts: Rc::new(starts),
                logical,
                chars,
            });
        }
        let cached = cache.as_ref().unwrap();
        let starts = cached.starts.clone();
        let y = starts.partition_point(|i| *i <= self.pos) - 1;
        let (ln, col) = cached.logical[y];
        Layout {
            lines: cached.logical.last().unwrap().0,
            chars: cached.chars,
            ln,
            col: col + self.text[starts[y]..self.pos].graphemes(true).count(),
            x: self.text[starts[y]..self.pos]
                .graphemes(true)
                .map(width)
                .sum(),
            y,
            starts,
        }
    }
    pub fn key(&mut self, k: KeyEvent, w: usize) {
        let shift = k.modifiers.contains(M::SHIFT);
        self.manual = false;
        if !matches!(k.code, Up | Down) {
            self.preferred = None
        }
        if k.modifiers.contains(M::CONTROL) && matches!(k.code, Char('z' | 'y')) {
            let undo = k.code == Char('z');
            if let Some(prev) = if undo {
                self.undo.pop()
            } else {
                self.redo.pop()
            } {
                let now = self.snapshot();
                if undo {
                    self.redo.push(now)
                } else {
                    self.undo.push(now)
                }
                (self.text, self.pos, self.anchor) = prev;
                self.wrapped.take();
            }
            return;
        }
        if matches!(k.code, Up | Down | Left | Right | Home | End)
            || k.modifiers.contains(M::CONTROL) && matches!(k.code, Char('a' | 'e'))
        {
            self.anchor = if shift {
                Some(self.anchor.unwrap_or(self.pos))
            } else {
                None
            };
        }
        if matches!(k.code, Delete | Backspace)
            || k.modifiers.contains(M::CONTROL) && matches!(k.code, Char('u' | 'w'))
        {
            self.record();
            self.index = self.history.len();
            if self.remove_selection() {
                self.wrapped.take();
                self.snap();
                return;
            }
        }
        let before = &self.text[..self.pos];
        let after = &self.text[self.pos..];
        let left = before.grapheme_indices(true).next_back().map_or(0, |x| x.0);
        let right = self.pos + after.graphemes(true).next().map_or(0, str::len);
        let start = before.rfind('\n').map_or(0, |i| i + 1);
        let ctrl = k.modifiers.contains(M::CONTROL);
        match k.code {
            Left => self.pos = left,
            Right => self.pos = right,
            Home | Char('a') if ctrl || k.code == Home => self.pos = start,
            End | Char('e') if ctrl || k.code == End => {
                self.pos += after.find('\n').unwrap_or(after.len())
            }
            Delete => {
                self.wrapped.take();
                self.text.drain(self.pos..right);
                self.snap()
            }
            Backspace | Char('u' | 'w') if ctrl || k.code == Backspace => {
                let i = match k.code {
                    Char('u') => start,
                    Char('w') => before
                        .trim_end()
                        .grapheme_indices(true)
                        .rev()
                        .find(|(_, g)| g.trim().is_empty())
                        .map_or(0, |(i, g)| i + g.len()),
                    _ => left,
                };
                self.wrapped.take();
                self.text.drain(i..self.pos);
                self.pos = i;
                self.snap()
            }
            Up | Down => {
                let l = self.layout(w);
                let dy = if k.code == Up { -1 } else { 1 };
                let x = *self.preferred.get_or_insert(l.x);
                if !k.modifiers.contains(M::ALT)
                    && let Some(y) = l.y.checked_add_signed(dy).filter(|y| *y < l.starts.len())
                {
                    self.place(&l, y, x);
                } else if !shift
                    && !self.expanded
                    && (l.starts.len() == 1
                        || self.index < self.history.len()
                        || k.modifiers.contains(M::ALT))
                    && let Some(i) = self
                        .index
                        .checked_add_signed(dy)
                        .filter(|i| *i <= self.history.len())
                {
                    if self.index == self.history.len() {
                        self.draft = self.text.clone()
                    }
                    self.record();
                    self.index = i;
                    self.wrapped.take();
                    self.text = self.history.get(i).unwrap_or(&self.draft).clone();
                    self.pos = self.text.len();
                }
            }
            Enter | Char('j') if ctrl || k.code == Enter => self.insert("\n"),
            Char(c) if !ctrl => self.insert(&c.to_string()),
            _ => {}
        }
    }
}

use crate::layout::width;
use crate::protocol::plain;
use crossterm::event::{KeyCode::*, KeyEvent, KeyModifiers as M};
use std::{cell::RefCell, rc::Rc};
use unicode_segmentation::UnicodeSegmentation;

#[derive(Default)]
pub struct Editor {
    pub text: String,
    pub pos: usize,
    history: Vec<String>,
    index: usize,
    draft: String,
    wrapped: RefCell<Option<(usize, Rc<Vec<usize>>)>>,
}

pub struct Layout {
    pub starts: Rc<Vec<usize>>,
    pub x: usize,
    pub y: usize,
}
impl Editor {
    pub fn take(&mut self, remember: bool) -> String {
        self.wrapped.take();
        self.pos = 0;
        if remember {
            self.history.push(self.text.clone());
        }
        self.index = self.history.len();
        std::mem::take(&mut self.text)
    }
    pub fn insert(&mut self, value: &str) {
        self.wrapped.take();
        let s = plain(&value.replace("\r\n", "\n").replace('\r', "\n"));
        self.text.insert_str(self.pos, &s);
        self.pos += s.len();
        self.snap();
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
        if cache.as_ref().is_none_or(|(width, _)| *width != w) {
            let mut starts = vec![0];
            let mut x = 0;
            for (i, g) in self.text.grapheme_indices(true) {
                let n = width(g);
                if g == "\n" {
                    starts.push(i + 1);
                    x = 0;
                    continue;
                }
                if x + n > w {
                    starts.push(i);
                    x = 0
                }
                x += n;
            }
            if x == w && w > 0 {
                starts.push(self.text.len())
            }
            *cache = Some((w, Rc::new(starts)));
        }
        let starts = cache.as_ref().unwrap().1.clone();
        let y = starts.partition_point(|i| *i <= self.pos) - 1;
        Layout {
            x: self.text[starts[y]..self.pos]
                .graphemes(true)
                .map(width)
                .sum(),
            y,
            starts,
        }
    }
    pub fn key(&mut self, k: KeyEvent, w: usize) {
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
                if let Some(y) = l.y.checked_add_signed(dy).filter(|y| *y < l.starts.len()) {
                    self.pos = l.starts[y];
                    let mut col = 0;
                    for g in self.text[self.pos..].graphemes(true) {
                        col += width(g);
                        if g == "\n" || col > l.x || col >= w {
                            break;
                        }
                        self.pos += g.len();
                    }
                } else if let Some(i) = self
                    .index
                    .checked_add_signed(dy)
                    .filter(|i| *i <= self.history.len())
                {
                    if self.index == self.history.len() {
                        self.draft = self.text.clone()
                    }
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

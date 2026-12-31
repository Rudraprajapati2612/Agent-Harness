use crate::{
    app::*,
    clipboard::Action,
    conversation::{Mode, ScrollMode},
    document::{FILE, Kind},
    protocol::clean,
    theme::*,
};
use crossterm::event::{
    KeyCode::*,
    KeyEvent, KeyModifiers as M,
    MouseButton::Left as Button,
    MouseEvent,
    MouseEventKind::{Down as Press, Drag, ScrollDown, ScrollUp, Up as Release},
};
use ratatui::prelude::Stylize;
use std::{
    fs,
    time::{Duration, Instant},
};
use unicode_segmentation::UnicodeSegmentation;
#[derive(serde::Serialize, serde::Deserialize)]
struct Preferences {
    mouse: bool,
    view: Mode,
    width: usize,
}
pub struct Find {
    pub mode: ScrollMode,
    pub offset: usize,
}
#[derive(Default)]
pub struct Preview {
    pub choices: Vec<(String, usize)>,
    ends: Vec<usize>,
    pub x: usize,
    pub marked: Option<(usize, usize)>,
    source: Vec<String>,
    pub index: usize,
    highlighted: std::collections::HashMap<usize, Row>,
    pub opened: bool,
    max_width: usize,
    warning: Option<&'static str>,
    pub top: usize,
    pub link: Option<String>,
}
impl App {
    pub fn load_preferences(&mut self) {
        let Ok(dir) = crate::auth::directory() else {
            return;
        };
        let file = dir.join("ui.json");
        if let Ok(bytes) = fs::read(&file)
            && let Ok(p) = serde_json::from_slice::<Preferences>(&bytes)
        {
            self.mouse.capture = p.mouse;
            self.chat.configure(p.view, p.width)
        }
        self.preferences = Some(file)
    }
    pub fn save_preferences(&mut self) {
        let Some(file) = &self.preferences else {
            return;
        };
        if self.demo {
            return;
        }
        let p = Preferences {
            mouse: self.mouse.capture,
            view: self.chat.mode,
            width: self.chat.prose,
        };
        let tmp = file.with_extension(format!("{}.tmp", std::process::id()));
        let write = || -> std::io::Result<()> {
            use std::io::Write;
            fs::create_dir_all(file.parent().unwrap())?;
            let mut f = fs::File::create_new(&tmp)?;
            f.write_all(&serde_json::to_vec(&p)?)?;
            fs::rename(&tmp, file)
        };
        if write().is_err() {
            self.notify("Could not save Orbit display preferences")
        }
    }
    pub fn notify(&mut self, s: &str) {
        self.flash = Some((s.into(), Instant::now() + Duration::from_secs(2)))
    }
    pub fn copy_text(&mut self, t: String) {
        self.flash = None;
        if t.is_empty() {
            self.notify("Nothing to copy yet")
        } else {
            self.clipboard = Some(Action::Copy(t))
        }
    }
    pub fn completion(&mut self, summary: &str) {
        let summary = clean(summary);
        if let Some((duration, status)) = summary.split_once(" · exit ") {
            let ok = status == "0";
            self.chat.notice(
                format!(
                    "{} in {duration} · exit {status}",
                    if ok { "✓ Completed" } else { "Failed" }
                ),
                if ok { OK } else { FAIL },
            );
            return;
        }
        let Some((left, right)) = summary.split_once("↓ ") else {
            self.chat.notice(summary, SECOND);
            return;
        };
        let Some((prefix, input)) = left.rsplit_once(" · ") else {
            self.chat.notice(summary, SECOND);
            return;
        };
        let (output, cost) = right.split_once('↑').unwrap_or((right, ""));
        let (changes, time) = prefix.rsplit_once(' ').unwrap_or(("", prefix));
        let mut details = vec![];
        let calls = self.usage.requests.saturating_sub(self.baseline.requests);
        let tools = self.usage.tools.saturating_sub(self.baseline.tools);
        if calls > 0 {
            details.push(format!("{calls} model calls"))
        }
        if tools > 0 {
            details.push(format!("{tools} tool calls"))
        }
        let short = |s: &str| {
            s.parse()
                .map(|n| crate::ui::short(Some(n)))
                .unwrap_or_else(|_| s.into())
        };
        details.push(format!("{} in · {} out{cost}", short(input), short(output)));
        let mut text = match self.outcome.as_str() {
            "partial" => format!("◐ Partial · Execution finished in {time}"),
            "unverified" => format!("? Verification incomplete · Execution finished in {time}"),
            _ => format!("✓ Completed in {time} · execution"),
        };
        if !changes.is_empty() {
            text.push_str(&format!(" · {}", changes.trim_end_matches([' ', '·'])))
        }
        text.push_str(&format!("\n{}", details.join(" · ")));
        let mut extra = Vec::new();
        if let Some(n) = self
            .usage
            .cached
            .zip(self.baseline.cached)
            .and_then(|(a, b)| a.checked_sub(b))
        {
            extra.push(format!("{n} cache reads"));
        }
        if let Some(n) = self
            .usage
            .cache_write
            .zip(self.baseline.cache_write)
            .and_then(|(a, b)| a.checked_sub(b))
        {
            extra.push(format!("{n} cache writes"));
        }
        if let Some((used, capacity)) = self.usage.used.zip(self.usage.capacity) {
            extra.push(format!("Last context {used}/{capacity}"));
        }
        if !self.coverage.is_empty() {
            text.push_str(" · Review coverage (Tab)");
            for (name, status) in &self.coverage {
                let icon = match status.as_str() {
                    "verified" => "✓",
                    "partial" => "◐",
                    "skipped" => "○",
                    _ => "?",
                };
                extra.push(format!("{icon} {}", clean(name)))
            }
        }
        self.chat.summary(text, extra.join(" · "))
    }
    pub fn pointer(&mut self, m: MouseEvent) {
        if !self.mouse.capture {
            return;
        }
        if self.permission.is_none() && self.panel.is_some() {
            if matches!(m.kind, ScrollUp | ScrollDown) {
                let down = m.kind == ScrollDown;
                if matches!(self.panel, Some(crate::panels::Panel::Outline(_)))
                    && self.width >= 116
                    && (m.column as usize) < self.width - 36
                {
                    self.chat.scroll.move_by(if down { 3 } else { -3 });
                    if let Some(crate::panels::Panel::Outline(mut o)) = self.panel.take() {
                        o.sync(self);
                        self.panel = Some(crate::panels::Panel::Outline(o))
                    }
                } else {
                    let code = match (m.modifiers.contains(M::SHIFT), down) {
                        (true, true) => Right,
                        (true, false) => Left,
                        (false, true) => Down,
                        _ => Up,
                    };
                    self.panel_key(KeyEvent::new(code, M::NONE))
                }
            }
            return;
        }
        if self.permission.is_none()
            && let Some(p) = &mut self.preview
            && !p.source.is_empty()
            && m.row >= 4
        {
            let j = (p.top + (m.row - 4) as usize).min(p.source.len() - 1);
            match m.kind {
                Press(Button) => p.marked = Some((j, j)),
                Drag(Button) => {
                    if let Some(r) = &mut p.marked {
                        r.1 = j
                    }
                }
                _ => {}
            }
        }
        let area = self.edit.area;
        let inside = area.contains((m.column, m.row).into());
        if self.permission.is_none()
            && self.view == View::Main
            && self.preview.is_none()
            && self.find.is_none()
        {
            if matches!(m.kind, Release(Button)) {
                self.edit.dragging = false
            }
            if self.menu.is_empty()
                && (inside || self.edit.expanded)
                && matches!(m.kind, ScrollDown | ScrollUp)
            {
                self.edit.scroll(
                    if m.kind == ScrollDown {
                        self.mouse.speed
                    } else {
                        -self.mouse.speed
                    },
                    self.width,
                );
                return;
            }
            if inside
                && (matches!(m.kind, Press(Button))
                    || self.edit.dragging && matches!(m.kind, Drag(Button)))
            {
                self.chat.focus = None;
                self.chat.selection = None;
                self.drag = None;
                self.drag_edge = None;
                let l = self.edit.layout(self.width);
                let y = self.edit.top + (m.row - area.y) as usize;
                self.edit.follow();
                self.edit
                    .place(&l, y, m.column.saturating_sub(area.x + 3) as usize);
                if matches!(m.kind, Press(Button)) {
                    self.edit.anchor = Some(self.edit.pos);
                    self.edit.dragging = true
                }
                self.filter();
                return;
            }
            if self.edit.expanded && self.menu.is_empty() {
                return;
            }
        }
        if matches!(m.kind, ScrollDown | ScrollUp) {
            if self.permission.is_none()
                && let Some(p) = &mut self.preview
            {
                p.move_by(if m.kind == ScrollDown { 3 } else { -3 })
            } else if self.permission.is_some()
                || self.view != View::Main
                || self.welcome()
                || !self.menu.is_empty()
                || self.conversation_area.contains((m.column, m.row).into())
            {
                self.wheel(m.kind)
            }
            return;
        }
        if self.permission.is_some()
            || self.view != View::Main
            || self.preview.is_some()
            || m.modifiers.contains(M::SHIFT)
        {
            return;
        }
        let x = (m.column as usize).saturating_sub(2);
        let y = m.row as usize;
        let h = self.chat.scroll.height;
        if h == 0 {
            return;
        }
        let edge = if y < 2 {
            -1
        } else if y >= h + 2 {
            1
        } else {
            0
        };
        let row = self.chat.scroll.offset + y.saturating_sub(2).min(h - 1);
        match m.kind {
            Press(Button) => {
                self.drag = None;
                self.drag_edge = None;
                self.chat.selection = None;
                self.edit.anchor = None;
                if edge != 0 {
                    return;
                }
                let Some(v) = self.chat.cache.get(row) else {
                    return;
                };
                if let Some(t) = self.chat.original(v.block)
                    && v.parts.is_empty()
                {
                    if v.action.is_some() {
                        self.chat.prompt_toggle(v.block);
                        return;
                    }
                    if v.prefix.to_string().contains("USER") {
                        let d = self.width + 4 - x.min(self.width + 4);
                        if d <= 4 {
                            self.edit.reuse(t);
                            self.chat.focus = None;
                            self.edit.expanded = true;
                            self.menu.clear()
                        } else if d <= 12 {
                            self.edit.reuse(t);
                            self.chat.focus = None;
                            self.filter()
                        } else if d <= 19 {
                            self.copy_text(t.into())
                        } else {
                            self.chat.prompt_toggle(v.block)
                        }
                        return;
                    }
                }
                if let Some(id) = v.action {
                    if v.copy.is_some_and(|c| x >= c)
                        && let Kind::Header { source, .. } = &self.chat.docs[id.0].lines[id.1].kind
                    {
                        self.copy_text(source.clone());
                        return;
                    }
                    if x >= 4
                        && matches!(&self.chat.docs[id.0].lines[id.1].kind,Kind::Header{lang,..} if matches!(lang.as_str(),"mermaid"|"orbit-diagram"))
                    {
                        self.diagram("/diagram", Some(id));
                        return;
                    }
                    if x < 4 || v.parts.is_empty() {
                        self.chat.toggle_fold(id, !self.chat.folds.contains(&id));
                        return;
                    }
                }
                let lines = &self.chat.docs[v.block].lines;
                let Some(hit) = v.hit(lines, x) else { return };
                let count = self
                    .click
                    .filter(|(t, p, _)| *p == hit && t.elapsed() < Duration::from_millis(400))
                    .map_or(1, |(_, _, n)| n % 3 + 1);
                self.click = Some((Instant::now(), hit, count));
                self.drag = Some(hit);
                let (b, l, n) = hit.0;
                let text = &lines[l].text;
                if count == 3 {
                    self.chat.selection = Some(((b, l, 0), (b, l, text.len())))
                }
                if count == 2
                    && let Some((start, w)) = text
                        .split_word_bound_indices()
                        .find(|(i, s)| *i <= n && n < i + s.len())
                {
                    self.chat.selection = Some(((b, l, start), (b, l, start + w.len())))
                }
            }
            Drag(Button) | Release(Button) => {
                self.drag_edge = (edge != 0 && self.drag.is_some() && m.kind == Drag(Button))
                    .then_some((edge, x));
                if m.kind == Release(Button)
                    && edge == 0
                    && self.chat.selection.is_none()
                    && let Some(v) = self.chat.cache.get(row)
                    && let Some(hit) = v.hit(&self.chat.docs[v.block].lines, x)
                    && Some(hit) == self.drag
                {
                    self.drag = None;
                    let (b, j, k) = hit.0;
                    let l = &self.chat.docs[b].lines[j];
                    if let Some(m) = FILE
                        .find_iter(&l.text)
                        .find(|m| m.range().contains(&k) && m.as_str().contains(':'))
                    {
                        let t = m.as_str().to_owned();
                        self.reference(Some(&t));
                        return;
                    }
                    if matches!(l.kind, Kind::Cell { .. }) {
                        self.table_view(Some((b, j)));
                        return;
                    }
                }
                self.extend(row, x);
                if m.kind == Release(Button) {
                    self.drag = None
                }
            }
            _ => {}
        }
    }
    fn extend(&mut self, row: usize, x: usize) {
        let Some(a) = self.drag else { return };
        let Some(v) = self.chat.cache.get(row) else {
            return;
        };
        if let Some(b) = v.hit(&self.chat.docs[v.block].lines, x)
            && b != a
        {
            self.chat.selection = Some((a.0.min(b.0), a.1.max(b.1)));
        }
    }
    pub fn auto_scroll(&mut self) {
        if let Some((d, x)) = self.drag_edge {
            if self.permission.is_some()
                || self.panel.is_some()
                || self.edit.expanded
                || self.preview.is_some()
                || self.drag.is_none()
                || self.view != View::Main
            {
                self.drag_edge = None;
                return;
            }
            self.chat.scroll.move_by(d);
            self.extend(
                self.chat.scroll.offset
                    + if d < 0 {
                        0
                    } else {
                        self.chat.scroll.height.saturating_sub(1)
                    },
                x,
            )
        }
    }
    pub fn begin_find(&mut self) {
        self.menu.clear();
        self.chat.focus = None;
        self.find = Some(Find {
            mode: self.chat.scroll.mode,
            offset: self.chat.scroll.offset,
        });
        self.chat.search(String::new());
        self.chat.invalidate(0)
    }
    fn navigate_document(&mut self, down: bool, headings: bool) {
        let c = &mut self.chat;
        let top = c.scroll.offset;
        let current = c.focus.and_then(|(i, j)| c.locate((i, j, 0)));
        let mut target = c.cache.iter().enumerate().filter_map(|(n, v)| {
            let id = v.action?;
            if Some(id) == c.focus || headings && v.parts.is_empty() {
                return None;
            }
            let eligible = if down {
                n >= current.map_or(top, |v| v + 1)
            } else {
                n < current.unwrap_or(top)
            };
            eligible.then_some(id)
        });
        let id = if down {
            target.next()
        } else {
            target.next_back()
        };
        if let Some(id) = id.or_else(|| {
            c.focus
                .is_none()
                .then(|| c.cache.iter().rev().find_map(|v| v.action))
                .flatten()
        }) {
            c.focus = Some(id);
            c.destination = Some((id.0, id.1, 0))
        } else if c.focus.is_none() {
            self.notify("No sections or code blocks")
        }
    }
    pub fn local_key(&mut self, k: KeyEvent) -> bool {
        let ctrl = k.modifiers == M::CONTROL;
        let alt = k.modifiers == M::ALT;
        let shift = k.modifiers.contains(M::SHIFT);
        let copy = (ctrl && k.code == Char('c')) || (alt && k.code == Char('y'));
        if self.view == View::Diff && alt && k.code == Char('y') {
            self.copy_text(self.diff.current_patch());
            return true;
        }
        if self.view != View::Main || ctrl && k.code == Char('d') || k.code == F(6) {
            return false;
        }
        if self.preview.is_some() {
            if ctrl
                && k.code == Char('c')
                && self.preview.as_ref().is_some_and(|p| p.marked.is_some())
            {
                return self.preview_key(KeyEvent::new(Char('y'), M::NONE), false);
            }
            if ctrl && k.code == Char('c') {
                return false;
            }
            return self.preview_key(k, copy);
        }
        if let Some(sel) = self.chat.selection {
            if copy {
                self.copy_text(self.chat.collect(Some(sel)));
                return true;
            }
            if k.code == Esc {
                self.chat.selection = None;
                self.drag = None;
                self.drag_edge = None;
                return true;
            }
        }
        if ctrl && k.code == Char('c') {
            return false;
        }
        if alt && k.code == Char('y') {
            if let Some((i, j)) = self.chat.focus
                && let Some(Kind::Header {
                    source, complete, ..
                }) = self
                    .chat
                    .docs
                    .get(i)
                    .and_then(|d| d.lines.get(j))
                    .map(|l| &l.kind)
            {
                if *complete {
                    self.copy_text(source.clone())
                } else {
                    self.notify("Code block still streaming")
                }
            } else {
                self.copy_text(self.copies.response.clone())
            }
            return true;
        }
        if let Some(f) = &self.find {
            let mut query = self.chat.query.clone().unwrap_or_default();
            match k.code {
                Esc => {
                    self.chat.restore = Some((f.mode, f.offset));
                    self.chat.query = None;
                    self.chat.hits.clear();
                    self.chat.invalidate(0);
                    self.find = None;
                    self.filter()
                }
                Enter => {
                    let n = self.chat.hits.len();
                    if n > 0 {
                        let i = (self.chat.active_hit + if shift { n - 1 } else { 1 }) % n;
                        self.chat.active_hit = i;
                        self.chat.destination = Some(self.chat.hits[i].0)
                    }
                }
                Backspace => {
                    query.pop();
                    self.chat.search(query)
                }
                Char(c) if !ctrl && !alt => {
                    query.push(c);
                    self.chat.search(query)
                }
                _ => {}
            }
            return true;
        }
        match k.code {
            Char('f') if ctrl => self.begin_find(),
            F(11) => self.outline(),
            F(3) => self.references(),
            F(5) => {
                self.chat.numbers = !self.chat.numbers;
                self.chat.invalidate(0)
            }
            F(2) => {
                if self.chat.focus.take().is_none() {
                    self.navigate_document(true, false)
                }
            }
            Char('p' | 'n') if alt => {
                self.edit.key(
                    KeyEvent::new(if k.code == Char('p') { Up } else { Down }, M::ALT),
                    self.width.max(1),
                );
                self.filter()
            }
            Up | Down if alt => self.chat.jump(k.code == Down, true),
            Home if alt => self.chat.jump(false, false),
            Right if alt => self.navigate_document(true, true),
            _ if self.chat.focus.is_some() => {
                let id = self.chat.focus.unwrap();
                match k.code {
                    Esc => self.chat.focus = None,
                    Enter if matches!(&self.chat.docs[id.0].lines[id.1].kind,Kind::Header{lang,..} if matches!(lang.as_str(),"mermaid"|"orbit-diagram")) => {
                        self.diagram("/diagram", Some(id))
                    }
                    Char(' ') | Enter if self.chat.original(id.0).is_some() => {
                        self.chat.prompt_toggle(id.0)
                    }
                    Char('r' | 'e' | 'y') if self.chat.original(id.0).is_some() => {
                        let t = self.chat.original(id.0).unwrap().to_owned();
                        if k.code == Char('y') {
                            self.copy_text(t)
                        } else {
                            self.edit.reuse(&t);
                            self.edit.expanded = k.code == Char('e');
                            self.chat.focus = None
                        }
                    }
                    Up | Down => self.navigate_document(k.code == Down, false),
                    Left | Right if shift => {
                        self.chat.folds.clear();
                        if k.code == Left {
                            for (i, d) in self.chat.docs.iter().enumerate() {
                                for (j, l) in d.lines.iter().enumerate() {
                                    if matches!(l.kind, Kind::Heading(_) | Kind::Header { .. }) {
                                        self.chat.folds.insert((i, j));
                                    }
                                }
                            }
                        }
                        self.chat.invalidate(0);
                        self.chat.destination = Some((id.0, id.1, 0))
                    }
                    Left | Right | Char(' ') => self.chat.toggle_fold(
                        id,
                        k.code == Left || k.code == Char(' ') && !self.chat.folds.contains(&id),
                    ),
                    PageUp | PageDown | F(6..=10) => return false,
                    _ => {}
                }
            }
            _ => return false,
        }
        true
    }
    fn references(&mut self) {
        self.reference(None)
    }
    fn reference(&mut self, clicked: Option<&str>) {
        let mut p = Preview::default();
        let mut seen = std::collections::HashSet::new();
        for v in self
            .chat
            .cache
            .iter()
            .skip(self.chat.scroll.offset)
            .take(self.chat.scroll.height)
        {
            for part in &v.parts {
                let line = &self.chat.docs[v.block].lines[part.line].text;
                for m in FILE
                    .find_iter(line)
                    .filter(|m| m.start() < part.bytes.end && m.end() > part.bytes.start)
                {
                    if clicked.is_some_and(|v| v != m.as_str()) {
                        continue;
                    }
                    let (path, range) = m.as_str().rsplit_once(':').unwrap_or((m.as_str(), "1"));
                    let (start, end) = range.split_once('-').unwrap_or((range, range));
                    let (Ok(line), Ok(end)) = (start.parse::<usize>(), end.parse::<usize>()) else {
                        continue;
                    };
                    if line == 0 || end < line {
                        continue;
                    }
                    let path = path.strip_prefix("./").unwrap_or(path);
                    if !seen.insert((path, line, end)) {
                        continue;
                    }
                    let suffix = format!("/{path}");
                    for file in self
                        .files
                        .iter()
                        .filter(|f| *f == path || f.ends_with(&suffix))
                    {
                        p.ends.push(end);
                        p.choices.push((file.clone(), line))
                    }
                }
            }
        }
        if p.choices.is_empty() {
            self.notify("No indexed file references in view")
        } else {
            let open = clicked.is_some() && p.choices.len() == 1;
            self.preview = Some(p);
            if open {
                self.preview_key(KeyEvent::new(Enter, M::NONE), false);
            }
        }
    }
    fn preview_key(&mut self, k: KeyEvent, copy: bool) -> bool {
        let idle = !self.busy() && !self.demo;
        let p = self.preview.as_mut().unwrap();
        let (path, line_number) = p.choices[p.index].clone();
        if copy {
            self.copy_text(path);
            return true;
        }
        match k.code {
            Esc => self.preview = None,
            Left => p.x = p.x.saturating_sub(6),
            Right => p.x = (p.x + 6).min(p.max_width.saturating_sub(1)),
            Char('y') if !p.source.is_empty() => {
                let (a, b) = p.marked.unwrap_or((line_number - 1, p.ends[p.index] - 1));
                if let Some(rows) = p.source.get(a.min(b)..=a.max(b)) {
                    let text = rows.join("\n");
                    self.copy_text(text)
                }
            }
            Char('e') if idle && p.link.is_some() => {
                self.external = read_workspace(&path).map(|v| v.1)
            }
            Char('e') => self.notify("Editor requires an idle local session and a valid preview"),
            Up => p.move_by(-1),
            Down => p.move_by(1),
            PageUp => p.move_by(-(self.page as isize)),
            PageDown => p.move_by(self.page as isize),
            Enter if !p.opened => {
                p.opened = true;
                let text = if self.demo {
                    Some(crate::demo::SOURCE.into())
                } else {
                    read_workspace(&path).map(|(text, full)| {
                        p.link = Some(file_uri(&full));
                        text
                    })
                };
                if let Some(text) = text {
                    p.source = crate::protocol::plain(&text)
                        .lines()
                        .map(str::to_owned)
                        .collect();
                    p.max_width = p
                        .source
                        .iter()
                        .map(|s| s.graphemes(true).map(crate::layout::width).sum::<usize>())
                        .max()
                        .unwrap_or(0)
                        + 8;
                    let end = p.ends[p.index];
                    p.top = (line_number - 1).min(p.source.len()).saturating_sub(4);
                    if end > p.source.len() {
                        self.flash = Some((
                            "Range outside current file · source may have changed".into(),
                            Instant::now() + Duration::from_secs(4),
                        ))
                    }
                    if p.source.is_empty() {
                        p.warning = Some("Empty file")
                    }
                } else {
                    p.warning = Some("Preview unavailable · missing, blocked, binary or over 1 MiB")
                }
            }
            _ => {}
        }
        true
    }
}
impl Preview {
    pub fn rows(&mut self, count: usize) -> Vec<Row> {
        if let Some(warning) = self.warning {
            return vec![line(warning, WARN)];
        }
        if self.highlighted.len() > 1024 {
            self.highlighted.clear()
        }
        let (path, start) = &self.choices[self.index];
        let end = self.ends[self.index];
        let lang = path.rsplit('.').next().unwrap_or("");
        (self.top..self.source.len())
            .take(count)
            .map(|i| {
                let r = self.highlighted.entry(i).or_insert_with(|| {
                    let mut r = line(format!("{:>6}  ", i + 1), MUTED);
                    r.spans
                        .extend(crate::syntax::highlight(&clean(&self.source[i]), lang).spans);
                    if (*start..=end).contains(&(i + 1)) {
                        r = r.bg(SELECT)
                    }
                    r
                });
                let row = crate::panels::slice(r, self.x);
                if self
                    .marked
                    .is_some_and(|(a, b)| (a.min(b)..=a.max(b)).contains(&i))
                {
                    row.bg(BRAND).fg(BG)
                } else {
                    row
                }
            })
            .collect()
    }
    pub fn move_by(&mut self, d: isize) {
        if !self.opened {
            self.index = self
                .index
                .saturating_add_signed(d)
                .min(self.choices.len() - 1)
        } else {
            self.top = self
                .top
                .saturating_add_signed(d)
                .min(self.source.len().saturating_sub(1))
        }
    }
}
// Only paths from Orbit's workspace index can reach here. Check the open
// handle on Linux as well, in case a path was swapped after indexing.
fn read_workspace(path: &str) -> Option<(String, std::path::PathBuf)> {
    use std::io::Read;
    let root = std::env::current_dir().ok()?.canonicalize().ok()?;
    let full = root.join(path).canonicalize().ok()?;
    let rel = full.strip_prefix(&root).ok()?;
    if rel.iter().any(|s| s.to_string_lossy().starts_with('.'))
        || matches!(rel.extension()?.to_str()?, "pem" | "key")
        || !full.is_file()
    {
        return None;
    }
    let f = fs::File::open(&full).ok()?;
    #[cfg(target_os = "linux")]
    {
        use std::os::fd::AsRawFd;
        if fs::read_link(format!("/proc/self/fd/{}", f.as_raw_fd())).ok()? != full {
            return None;
        }
    }
    let mut data = String::new();
    f.take(1048577).read_to_string(&mut data).ok()?;
    (data.len() <= 1048576 && !data.contains('\0')).then_some((data, full))
}

// Only a canonical path accepted by read_workspace can produce a link.
// Never forward a model-supplied URI or terminal control sequence.
fn file_uri(path: &std::path::Path) -> String {
    use std::fmt::Write;
    let mut uri = "file://".to_string();
    for &b in path.as_os_str().as_encoded_bytes() {
        if b.is_ascii_alphanumeric() || b"/-._~".contains(&b) {
            uri.push(b as char)
        } else {
            let _ = write!(uri, "%{b:02X}");
        }
    }
    uri
}

#[cfg(test)]
#[test]
fn bounded_preview_and_uri() {
    assert!(read_workspace("../anthropic/package.json").is_none());
    assert!(read_workspace(".env").is_none());
    assert!(read_workspace("src/main.rs").is_some());
    assert_eq!(
        file_uri(std::path::Path::new("/a b#\x1b.rs")),
        "file:///a%20b%23%1B.rs"
    );
}

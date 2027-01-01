use crate::{app::App, diagram::Graph, document::Kind, layout::Id, theme::*};
use crossterm::event::{KeyCode::*, KeyEvent};
use ratatui::prelude::*;
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;
pub fn slice(r: &Row, mut skip: usize) -> Row {
    let mut out = Row::default().style(r.style);
    for span in &r.spans {
        let mut t = span.content.as_ref();
        while skip > 0 && !t.is_empty() {
            let g = t.graphemes(true).next().unwrap();
            if g.width() > skip {
                out.push_span(" ".repeat(g.width() - skip))
            }
            skip = skip.saturating_sub(g.width());
            t = &t[g.len()..]
        }
        if !t.is_empty() {
            out.push_span(Span::styled(t.to_owned(), span.style))
        }
    }
    out
}
pub enum Panel {
    Diagram(Viewer),
    Outline(Outline),
    Table(Table),
}
pub struct Viewer {
    pub ids: Vec<Id>,
    pub index: usize,
    pub picking: bool,
    pub source: String,
    lang: String,
    graph: Option<Graph>,
    node: Option<usize>,
    mode: u8,
    details: bool,
    rows: Vec<Row>,
    x: usize,
    y: usize,
    width: usize,
    height: usize,
    max: usize,
}
impl Viewer {
    fn load(&mut self, a: &App) {
        let (i, j) = self.ids[self.index];
        let l = &a.chat.docs[i].lines[j];
        if let Kind::Header { source, lang, .. } = &l.kind {
            self.source = source.clone();
            self.lang = lang.clone();
            self.graph = l.graph.as_ref().map(|v| v.0.clone());
            self.mode = if self.graph.is_none() { 2 } else { 0 };
            self.node = None;
            self.details = false;
            self.rebuild()
        }
    }
    fn rebuild(&mut self) {
        self.x = 0;
        self.y = 0;
        self.rows = if let Some(g) = self.graph.as_ref().filter(|_| self.mode != 2) {
            if self.mode == 3 {
                g.relations(None)
            } else if self.details
                && let Some(i) = self.node
            {
                let n = &g.nodes[i];
                let mut r = vec![line(
                    format!(
                        "{} · {}  {}  {}",
                        n.label.replace('\n', " "),
                        if n.kind.is_empty() {
                            "component"
                        } else {
                            &n.kind
                        },
                        n.technology,
                        if n.status.is_empty() {
                            "status unknown"
                        } else {
                            &n.status
                        }
                    ),
                    BRAND,
                )];
                r.extend(
                    n.sources
                        .iter()
                        .map(|s| line(format!("{}:{}-{}", s.path, s.start, s.end), CYAN)),
                );
                r.extend(g.relations(Some(i)));
                r
            } else {
                let d = if g.is_sequence() && self.width > 0 {
                    g.sequence_layout(
                        self.width.max(30 + 5 * g.nodes.len()),
                        self.node,
                        self.mode == 1,
                    )
                } else {
                    g.layout(self.node, self.mode == 1)
                };
                if let Some(i) = self.node {
                    let (x, y) = d.centers[i];
                    self.x = x.saturating_sub(self.width / 2);
                    self.y = y.saturating_sub(self.height / 2)
                }
                d.rows
            }
        } else {
            self.source.lines().map(|s| line(s, SECOND)).collect()
        };
        self.max = self.rows.iter().map(Row::width).max().unwrap_or(0);
    }
    fn export(&self, a: &mut App) {
        if a.demo {
            a.notify("Export disabled in offline demos");
            return;
        }
        let path = if self.lang == "mermaid" {
            "orbit-diagram.mmd"
        } else {
            "orbit-diagram.json"
        };
        use std::io::Write;
        match std::fs::File::create_new(path).and_then(|mut f| f.write_all(self.source.as_bytes()))
        {
            Ok(_) => a.notify(&format!("✓ Exported {path}")),
            Err(e) => a.notify(&format!("Export failed · {e}")),
        }
    }
}
pub struct Outline {
    items: Vec<(Id, u8, String)>,
    matches: Vec<usize>,
    index: usize,
    filter: String,
    typing: bool,
    original: (crate::conversation::ScrollMode, usize),
}
impl Outline {
    fn search(&mut self) {
        let q = self.filter.to_lowercase();
        self.matches = self
            .items
            .iter()
            .enumerate()
            .filter_map(|(i, v)| v.2.to_lowercase().contains(&q).then_some(i))
            .collect();
        self.index = 0
    }
    pub fn sync(&mut self, a: &App) {
        self.index = self
            .matches
            .iter()
            .rposition(|&i| {
                let (b, j) = self.items[i].0;
                a.chat
                    .locate((b, j, 0))
                    .is_some_and(|p| p <= a.chat.scroll.offset)
            })
            .unwrap_or(0);
    }
}
pub struct Table {
    data: Vec<Vec<String>>,
    source: String,
    row: usize,
    col: usize,
    x: usize,
    anchor: Option<usize>,
    widths: Vec<usize>,
}
impl Table {
    fn text(&self, start: usize, end: usize) -> String {
        self.data[start..=end]
            .iter()
            .map(|r| r.join("\t"))
            .collect::<Vec<_>>()
            .join("\n")
    }
}
impl App {
    pub fn diagram(&mut self, cmd: &str, id: Option<Id>) {
        let mut ids = vec![];
        for (i, d) in self.chat.docs.iter().enumerate() {
            for (j, l) in d.lines.iter().enumerate() {
                if let Kind::Header {
                    lang,
                    complete: true,
                    ..
                } = &l.kind
                    && matches!(lang.as_str(), "mermaid" | "orbit-diagram")
                {
                    ids.push((i, j))
                }
            }
        }
        if ids.is_empty() {
            self.notify("No finished diagrams");
            return;
        }
        let index = id
            .and_then(|v| ids.iter().position(|t| *t == v))
            .unwrap_or(ids.len() - 1);
        let mut v = Viewer {
            index,
            picking: ids.len() > 1 && id.is_none() && cmd == "/diagram",
            ids,
            source: String::new(),
            lang: String::new(),
            graph: None,
            node: None,
            mode: 0,
            details: false,
            rows: vec![],
            x: 0,
            y: 0,
            width: 0,
            height: 0,
            max: 0,
        };
        v.load(self);
        match cmd {
            "/diagram copy" => {
                self.copy_text(v.source);
                return;
            }
            "/diagram export mermaid" => {
                if v.lang != "mermaid" {
                    let Some(src) = v.graph.as_ref().and_then(|g| g.mermaid()) else {
                        self.notify("Cannot represent diagram safely in Mermaid");
                        return;
                    };
                    v.source = src;
                    v.lang = "mermaid".into();
                }
                v.export(self);
                return;
            }
            "/diagram export" => {
                v.export(self);
                return;
            }
            "/diagram source" => {
                v.mode = 2;
                v.rebuild()
            }
            _ => {}
        }
        self.panel = Some(Panel::Diagram(v))
    }
    pub fn outline(&mut self) {
        let items: Vec<_> = self
            .chat
            .docs
            .iter()
            .enumerate()
            .flat_map(|(i, d)| {
                d.lines.iter().enumerate().filter_map(move |(j, l)| {
                    if let Kind::Heading(n) = l.kind {
                        Some(((i, j), n, l.text.clone()))
                    } else {
                        None
                    }
                })
            })
            .collect();
        if items.is_empty() {
            self.notify("No response headings");
            return;
        }
        let mut o = Outline {
            items,
            matches: vec![],
            index: 0,
            filter: String::new(),
            typing: false,
            original: (self.chat.scroll.mode, self.chat.scroll.offset),
        };
        o.search();
        o.sync(self);
        self.panel = Some(Panel::Outline(o))
    }
    pub fn table_view(&mut self, id: Option<Id>) {
        for (i, d) in self.chat.docs.iter().enumerate().rev() {
            for (j, l) in d.lines.iter().enumerate().rev() {
                if let Kind::Cell {
                    first: true, cols, ..
                } = l.kind
                    && id.is_none_or(|(b, k)| b == i && k >= j)
                {
                    let mut cells = vec![l.text.clone()];
                    cells.extend(
                        d.lines[j + 1..]
                            .iter()
                            .take_while(|l| matches!(l.kind, Kind::Cell { first: false, .. }))
                            .map(|l| l.text.clone()),
                    );
                    let data: Vec<_> = cells.chunks(cols.max(1)).map(|c| c.to_vec()).collect();
                    let widths = (0..cols)
                        .map(|j| {
                            data.iter()
                                .filter_map(|r| r.get(j))
                                .map(|s| s.width())
                                .max()
                                .unwrap_or(0)
                                + 3
                        })
                        .collect();
                    self.panel = Some(Panel::Table(Table {
                        data,
                        widths,
                        source: l.table.clone().unwrap_or_default(),
                        row: 0,
                        col: 0,
                        x: 0,
                        anchor: None,
                    }));
                    return;
                }
            }
        }
        self.notify("No Markdown table")
    }
    pub fn panel_key(&mut self, k: KeyEvent) {
        let mut panel = self.panel.take().unwrap();
        match &mut panel {
            Panel::Diagram(v) => {
                if k.code == Esc {
                    return;
                }
                if v.picking {
                    match k.code {
                        Up => v.index = v.index.saturating_sub(1),
                        Down => v.index = (v.index + 1).min(v.ids.len() - 1),
                        Enter => {
                            v.picking = false;
                            v.load(self)
                        }
                        _ => {}
                    }
                } else {
                    match k.code {
                        Left => v.x = v.x.saturating_sub(4),
                        Right => v.x = (v.x + 4).min(v.max.saturating_sub(v.width)),
                        Up => v.y = v.y.saturating_sub(1),
                        Down => v.y = (v.y + 1).min(v.rows.len().saturating_sub(v.height)),
                        PageUp => v.y = v.y.saturating_sub(v.height),
                        PageDown => {
                            v.y = (v.y + v.height).min(v.rows.len().saturating_sub(v.height))
                        }
                        Char('y') => self.copy_text(v.source.clone()),
                        Char('e') => v.export(self),
                        Tab | BackTab if v.graph.is_some() => {
                            let n = v.graph.as_ref().unwrap().nodes.len();
                            v.node = Some(if k.code == Tab {
                                v.node.map_or(0, |i| (i + 1) % n)
                            } else {
                                (v.node.unwrap_or(0) + n - 1) % n
                            });
                            v.mode = 0;
                            v.rebuild()
                        }
                        Char(' ') if v.graph.is_some() => {
                            v.node.get_or_insert(0);
                            v.mode = 0;
                            v.details = !v.details;
                            v.rebuild()
                        }
                        Char(c @ ('s' | '+' | '-' | 'l')) if v.graph.is_some() => {
                            v.details = false;
                            v.mode = match c {
                                's' if v.mode != 2 => 2,
                                '-' => 1,
                                'l' if v.mode != 3 => 3,
                                _ => 0,
                            };
                            v.rebuild()
                        }
                        _ => {}
                    }
                }
            }
            Panel::Outline(o) => {
                if o.typing {
                    match k.code {
                        Esc | Enter => o.typing = false,
                        Backspace => {
                            o.filter.pop();
                            o.search()
                        }
                        Char(c) => {
                            o.filter.push(c);
                            o.search()
                        }
                        _ => {}
                    }
                } else {
                    match k.code {
                        Esc => {
                            self.chat.restore = Some(o.original);
                            return;
                        }
                        Char('/') => o.typing = true,
                        Up => o.index = o.index.saturating_sub(1),
                        Down => o.index = (o.index + 1).min(o.matches.len().saturating_sub(1)),
                        Enter | Char(' ') if !o.matches.is_empty() => {
                            let ((b, j), level, _) = o.items[o.matches[o.index]];
                            if k.code == Enter {
                                let mut parent = level;
                                for l in (0..j).rev() {
                                    if let Kind::Heading(n) = self.chat.docs[b].lines[l].kind
                                        && n < parent
                                    {
                                        self.chat.folds.remove(&(b, l));
                                        parent = n
                                    }
                                }
                                self.chat.toggle_fold((b, j), false);
                                self.chat.destination = Some((b, j, 0));
                                self.chat.focus = None;
                                return;
                            } else {
                                self.chat
                                    .toggle_fold((b, j), !self.chat.folds.contains(&(b, j)));
                                self.chat.destination = None
                            }
                        }
                        _ => {}
                    }
                }
            }
            Panel::Table(t) => match k.code {
                Esc => return,
                Up | Down => {
                    if k.modifiers.contains(crossterm::event::KeyModifiers::SHIFT) {
                        t.anchor.get_or_insert(t.row);
                    } else {
                        t.anchor = None
                    }
                    t.row = if k.code == Up {
                        t.row.saturating_sub(1)
                    } else {
                        (t.row + 1).min(t.data.len() - 1)
                    }
                }
                Left => t.x = t.x.saturating_sub(6),
                Right => t.x = (t.x + 6).min(t.widths.iter().sum::<usize>().saturating_sub(1)),
                Tab | BackTab => {
                    let n = t.widths.len();
                    t.col = (t.col + if k.code == Tab { 1 } else { n - 1 }) % n;
                    t.x = t.widths[..t.col].iter().sum()
                }
                Char('m') => self.copy_text(t.source.clone()),
                Char('t') => self.copy_text(t.text(0, t.data.len() - 1)),
                Char('r') => {
                    let r = t.anchor.unwrap_or(t.row);
                    self.copy_text(t.text(r.min(t.row), r.max(t.row)))
                }
                Char('y') => self.copy_text(t.data[t.row].get(t.col).cloned().unwrap_or_default()),
                _ => {}
            },
        }
        self.panel = Some(panel)
    }
}
impl Panel {
    pub fn rows(&mut self, a: &crate::conversation::Conversation, w: usize, h: usize) -> Vec<Row> {
        match self {
            Panel::Diagram(v) => {
                if v.picking {
                    let mut r = vec![line(
                        "Diagrams · ↑↓ Choose · Enter Open · Esc Return",
                        BRAND,
                    )];
                    for (k, &(i, j)) in v
                        .ids
                        .iter()
                        .enumerate()
                        .skip((v.index + 2).saturating_sub(h))
                    {
                        let l = &a.docs[i].lines[j];
                        let item = line(
                            format!(
                                "  {:02}  {}",
                                k + 1,
                                l.graph.as_ref().map_or_else(
                                    || "Source · unsupported".into(),
                                    |(g, _)| format!(
                                        "{} · {} · {}",
                                        g.title(),
                                        g.nodes[0].label.replace('\n', " "),
                                        g.summary()
                                    )
                                )
                            ),
                            SECOND,
                        );
                        r.push(if k == v.index { item.bg(SELECT) } else { item })
                    }
                    return r;
                }
                let resized = v.width != w;
                v.width = w;
                v.height = h.saturating_sub(2);
                if resized
                    && v.graph.as_ref().is_some_and(Graph::is_sequence)
                    && v.mode <= 1
                    && !v.details
                {
                    v.rebuild();
                }
                v.x = v.x.min(v.max.saturating_sub(w));
                v.y = v.y.min(v.rows.len().saturating_sub(v.height));
                let name = v.graph.as_ref().map_or("Source fallback".to_owned(), |g| {
                    format!(
                        "{}  {}",
                        g.summary(),
                        v.node.map_or("", |i| g.nodes[i].label.as_str())
                    )
                });
                let mut r = vec![
                    line(
                        format!(
                            "{}  {}/{} · {name}",
                            v.graph.as_ref().map_or("Diagram", Graph::title),
                            v.index + 1,
                            v.ids.len()
                        ),
                        BRAND,
                    ),
                    line(
                        "↔↕ Pan  Tab Node  Space Info  ± IDs  S Source  L List  Y Copy  E Export  Esc",
                        SECOND,
                    ),
                ];
                r.extend(
                    v.rows
                        .iter()
                        .skip(v.y)
                        .take(v.height)
                        .map(|r| slice(r, v.x)),
                );
                r
            }
            Panel::Outline(o) => {
                let mut r = vec![
                    line("Outline · Enter Jump · Space Fold", BRAND),
                    line(
                        format!(
                            "/ Filter  {}{}",
                            o.filter,
                            if o.typing { "▏" } else { "  · Esc Back" }
                        ),
                        SECOND,
                    ),
                ];
                for (k, &i) in o
                    .matches
                    .iter()
                    .enumerate()
                    .skip((o.index + 3).saturating_sub(h))
                    .take(h.saturating_sub(2))
                {
                    let (id, n, t) = &o.items[i];
                    let t = t
                        .split_once(' ')
                        .filter(|(number, _)| {
                            number.trim_end_matches('.').parse::<usize>().ok() == Some(i + 1)
                        })
                        .map_or(t.as_str(), |(_, s)| s.trim_start());
                    let row = line(
                        format!(
                            "{:02} {}{} {t}",
                            i + 1,
                            " ".repeat(*n as usize - 1),
                            if a.folds.contains(id) { "▸" } else { "▾" }
                        ),
                        if k == o.index { CYAN } else { SECOND },
                    );
                    r.push(if k == o.index { row.bg(SELECT) } else { row })
                }
                r
            }
            Panel::Table(t) => {
                let mut r = vec![line(
                    "Tab Cell  ←→ Pan  Shift+↑↓ Select  Y Cell  R Rows  M Markdown  T TSV  Esc",
                    BRAND,
                )];
                let sel = t.anchor.unwrap_or(t.row);
                for i in std::iter::once(0)
                    .chain((t.row + 3).saturating_sub(h).max(1)..t.data.len())
                    .take(h.saturating_sub(1))
                {
                    let mut row = Row::default();
                    for (j, c) in t.data[i].iter().enumerate() {
                        let value = s(
                            format!("{c}{}", " ".repeat(t.widths[j] - c.width())),
                            if i == 0 { CYAN } else { TEXT },
                        );
                        row.push_span(if t.row == i && t.col == j {
                            value.bg(BRAND).fg(BG)
                        } else {
                            value
                        })
                    }
                    r.push(slice(
                        &if (sel.min(t.row)..=sel.max(t.row)).contains(&i) {
                            row.bg(SELECT)
                        } else {
                            row
                        },
                        t.x,
                    ))
                }
                r
            }
        }
    }
}

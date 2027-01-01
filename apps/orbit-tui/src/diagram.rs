// A deliberately small data grammar. No directives, links, styles or evaluation.
mod sequence;
use crate::{conversation::wrap, theme::*};
use ratatui::prelude::*;
use regex::Regex;
use serde::Deserialize;
use std::sync::LazyLock;
use unicode_width::UnicodeWidthStr;

#[derive(Deserialize, Clone)]
pub struct Source {
    pub path: String,
    pub start: usize,
    pub end: usize,
}
#[derive(Deserialize, Clone)]
pub struct Node {
    pub id: String,
    pub label: String,
    #[serde(default, rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub technology: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub sources: Vec<Source>,
    #[serde(skip)]
    group: Option<usize>,
}
#[derive(Deserialize, Clone)]
pub struct Edge {
    pub from: String,
    pub to: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub status: String,
}
#[derive(Deserialize, Clone)]
pub struct Graph {
    version: u8,
    direction: String,
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
    #[serde(skip)]
    groups: Vec<Group>,
    #[serde(skip)]
    sequence: Vec<sequence::Step>,
}

#[derive(Clone)]
struct Group {
    id: Option<String>,
    title: String,
    parent: Option<usize>,
}
static ID: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[A-Za-z_][A-Za-z_0-9]*(?:-[A-Za-z_0-9]+)*").unwrap());

// A closing shape delimiter only has meaning outside a quoted label.
// Match multi-character openers before the rectangle prefix.
const SHAPES: [(&str, &str, &str); 7] = [
    ("[(", ")]", "database"),
    ("[[", "]]", "external"),
    ("[", "]", "service"),
    ("{", "}", "decision"),
    ("((", "))", "external"),
    ("([", "])", "service"),
    ("(", ")", "service"),
];

fn read_label<'a>(input: &'a str, close: &str) -> Option<(String, &'a str)> {
    let input = input.trim_start();
    let (label, rest) = if let Some(quoted) = input.strip_prefix('"') {
        let (label, tail) = quoted.split_once('"')?;
        (label, tail.trim_start().strip_prefix(close)?)
    } else {
        let (label, tail) = input.split_once(close)?;
        if label.contains('"') {
            return None;
        }
        (label.trim(), tail)
    };
    let label = normalize_label(label)?;
    Some((label, rest.trim_start()))
}

fn read_arrow(input: &str) -> Option<(String, &'static str, &str)> {
    for (arrow, status) in [("-->", ""), ("==>", ""), ("-.->", "unverified")] {
        if let Some(tail) = input.strip_prefix(arrow) {
            let tail = tail.trim_start();
            if let Some(inner) = tail.strip_prefix('|') {
                let (text, rest) = read_label(inner, "|")?;
                return Some((text.replace('\n', " "), status, rest));
            }
            return Some((String::new(), status, tail));
        }
    }
    // Mermaid also permits labels between the two halves of an arrow.
    for (open, close, status) in [
        ("-- ", "-->", ""),
        ("-. ", ".->", "unverified"),
        ("== ", "==>", ""),
    ] {
        if let Some(inner) = input.strip_prefix(open) {
            let (text, rest) = read_label(inner, close)?;
            return Some((text.replace('\n', " "), status, rest));
        }
    }
    None
}

fn normalize_label(label: &str) -> Option<String> {
    static BREAK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)<br */?>").unwrap());
    if label.len() > 256 || label.contains('\n') {
        return None;
    }
    let text = BREAK.replace_all(label, "\n");
    (!text.trim().is_empty() && text.split('\n').all(safe)).then(|| text.trim().to_owned())
}

fn group_header(t: &str, parent: Option<usize>) -> Option<Group> {
    let t = t.trim();
    let (id, title) = if let Some((id, inner)) = t.split_once('[') {
        let id = id.trim();
        if !ID.find(id).is_some_and(|m| m.as_str() == id) || !safe(id) {
            return None;
        }
        let (title, rest) = read_label(inner, "]")?;
        if !rest.is_empty() {
            return None;
        }
        (Some(id.to_owned()), title)
    } else {
        let id = ID.find(t).filter(|m| m.as_str() == t).map(|_| t.to_owned());
        let title = if t.starts_with('"') {
            t.strip_prefix('"')?.strip_suffix('"')?
        } else {
            t
        };
        if title.contains('"') {
            return None;
        }
        (id, normalize_label(title)?)
    };
    Some(Group {
        id,
        title: title.replace('\n', " "),
        parent,
    })
}
fn safe(t: &str) -> bool {
    t.len() <= 256 && !t.contains(['<', '>', '\n', '\t']) && crate::protocol::plain(t) == t
}
impl Graph {
    fn node<'a>(&mut self, t: &'a str, group: Option<usize>) -> Option<(String, &'a str)> {
        let id = ID.find(t)?.as_str().to_owned();
        let mut rest = t[id.len()..].trim_start();
        let mut kind = "";
        let mut label = id.clone();
        for (open, close, shape) in SHAPES {
            if let Some(inner) = rest.strip_prefix(open) {
                (label, rest) = read_label(inner, close)?;
                kind = shape;
                break;
            }
        }
        let n = Node {
            id: id.clone(),
            label,
            kind: kind.into(),
            technology: String::new(),
            status: String::new(),
            sources: vec![],
            group,
        };
        if let Some(old) = self.nodes.iter_mut().find(|v| v.id == id) {
            if !kind.is_empty() {
                if !old.kind.is_empty() && (old.label != n.label || old.kind != n.kind) {
                    return None;
                }
                *old = Node {
                    group: group.or(old.group),
                    ..n
                }
            }
        } else {
            self.nodes.push(n)
        }
        Some((id, rest))
    }
    pub fn parse(lang: &str, src: &str) -> Option<Self> {
        if src.len() > 32768 {
            return None;
        }
        let g: Self = if lang == "orbit-diagram" {
            serde_json::from_str(src).ok()?
        } else {
            let mut lines = src
                .lines()
                .map(|s| s.trim().trim_end_matches(';').trim())
                .filter(|s| !s.is_empty() && (!s.starts_with("%%") || s.starts_with("%%{")));
            let first = lines.next()?;
            if first == "sequenceDiagram" {
                return Self::parse_sequence(lines);
            }
            let (header, dir) = first.split_once(char::is_whitespace)?;
            if !matches!(header, "flowchart" | "graph") {
                return None;
            }
            let direction = dir.trim().into();
            let mut g = Graph {
                version: 1,
                direction,
                nodes: vec![],
                edges: vec![],
                groups: vec![],
                sequence: vec![],
            };
            let mut group = None;
            for t in lines {
                if let Some(title) = t
                    .strip_prefix("subgraph")
                    .and_then(|v| v.strip_prefix(char::is_whitespace))
                {
                    let entry = group_header(title, group)?;
                    if g.groups.len() >= 64
                        || entry.id.is_some() && g.groups.iter().any(|prev| prev.id == entry.id)
                    {
                        return None;
                    }
                    group = Some(g.groups.len());
                    g.groups.push(entry);
                    continue;
                }
                if t == "end" {
                    group = g.groups[group?].parent;
                    continue;
                }
                if group.is_some()
                    && matches!(
                        t,
                        "direction LR"
                            | "direction TB"
                            | "direction TD"
                            | "direction RL"
                            | "direction BT"
                    )
                {
                    continue;
                }
                let (mut from, mut rest) = g.node(t, group)?;
                while !rest.is_empty() {
                    let (label, status, tail) = read_arrow(rest)?;
                    let (to, next) = g.node(tail, group)?;
                    g.edges.push(Edge {
                        from,
                        to: to.clone(),
                        label,
                        status: status.into(),
                    });
                    from = to;
                    rest = next;
                    if g.edges.len() > 96 {
                        return None;
                    }
                }
                if g.nodes.len() > 64 {
                    return None;
                }
            }
            if group.is_some() {
                return None;
            }
            // A link to a subgraph is a link to the group as a whole.
            // Never guess which internal service receives that edge.
            for node in &mut g.nodes {
                if let Some(entry) = g.groups.iter().find(|v| v.id.as_ref() == Some(&node.id)) {
                    if !node.kind.is_empty() {
                        return None;
                    }
                    node.kind = "group".into();
                    node.label.clone_from(&entry.title);
                    node.group = entry.parent;
                }
            }
            g
        };
        if g.version != 1
            || !matches!(g.direction.as_str(), "TD" | "TB" | "LR")
            || g.nodes.is_empty()
            || g.nodes.len() > 64
            || g.edges.len() > 96
        {
            return None;
        }
        let mut ids = std::collections::HashSet::new();
        for n in &g.nodes {
            if !ids.insert(&n.id)
                || !ID.find(&n.id).is_some_and(|m| m.as_str() == n.id)
                || n.label.trim().is_empty()
                || !(safe(&n.label)
                    || (lang == "mermaid" && n.label.len() <= 256 && n.label.split('\n').all(safe)))
                || ![&n.id, &n.kind, &n.status, &n.technology]
                    .iter()
                    .all(|s| safe(s))
                || n.sources
                    .iter()
                    .any(|s| !safe(&s.path) || s.start == 0 || s.end < s.start)
            {
                return None;
            }
        }
        for e in &g.edges {
            if !ids.contains(&e.from) || !ids.contains(&e.to) || !safe(&e.label) || !safe(&e.status)
            {
                return None;
            }
        }
        Some(g)
    }
    pub fn is_sequence(&self) -> bool {
        !self.sequence.is_empty()
    }
    pub fn title(&self) -> &'static str {
        if self.is_sequence() {
            "Sequence"
        } else {
            "Architecture"
        }
    }
    pub fn summary(&self) -> String {
        let (node, edge) = if self.is_sequence() {
            ("participant", "message")
        } else {
            ("component", "connection")
        };
        let count = |n, noun| format!("{n} {noun}{}", if n == 1 { "" } else { "s" });
        format!(
            "{} · {}",
            count(self.nodes.len(), node),
            count(self.edges.len(), edge)
        )
    }
    pub fn mermaid(&self) -> Option<String> {
        if self.is_sequence() {
            return None;
        }
        let mut src = format!("flowchart {}\n", self.direction);
        for n in &self.nodes {
            if n.label.contains('"') {
                return None;
            }
            let (l, r) = match n.kind.as_str() {
                "cache" | "database" => ("[(", ")]"),
                "external" => ("[[", "]]"),
                "decision" => ("{", "}"),
                _ => ("[", "]"),
            };
            src += &format!("  {}{l}\"{}\"{r}\n", n.id, n.label.replace('\n', "<br/>"));
        }
        for e in &self.edges {
            if e.label.contains('|') {
                return None;
            }
            let arrow = if e.dashed() { "-.->" } else { "-->" };
            let label = if e.label.is_empty() {
                String::new()
            } else {
                format!("|{}|", e.label)
            };
            src += &format!("  {} {arrow}{label} {}\n", e.from, e.to)
        }
        Self::parse("mermaid", &src).map(|_| src)
    }
    pub fn relations(&self, focus: Option<usize>) -> Vec<Row> {
        self.edges
            .iter()
            .filter(|e| {
                focus.is_none_or(|i| self.nodes[i].id == e.from || self.nodes[i].id == e.to)
            })
            .map(|e| {
                let dashed = e.dashed();
                let label = if dashed { "┄→" } else { "→" };
                line(
                    format!(
                        "  {} {label} {}  {} {}",
                        self.name(&e.from).replace('\n', " "),
                        self.name(&e.to).replace('\n', " "),
                        e.label,
                        if self.is_sequence() { "" } else { &e.status }
                    ),
                    if dashed { MUTED } else { SECOND },
                )
            })
            .collect()
    }
    fn index(&self, id: &str) -> usize {
        self.nodes.iter().position(|n| n.id == id).unwrap()
    }
    fn name(&self, id: &str) -> &str {
        &self.nodes[self.index(id)].label
    }
    // Work in (cross-axis, flow-axis) coordinates. Each connection has a
    // shared outgoing track per source between ranks. Back and skipping edges use outside lanes.
    pub fn layout(&self, focus: Option<usize>, compact: bool) -> Drawing {
        if self.is_sequence() {
            return self.sequence_layout(200, focus, compact);
        }
        self.draw(focus, compact, self.direction == "LR")
    }
    fn draw(&self, focus: Option<usize>, compact: bool, lr: bool) -> Drawing {
        let n = self.nodes.len();
        let edges: Vec<_> = self
            .edges
            .iter()
            .map(|e| (self.index(&e.from), self.index(&e.to)))
            .collect();
        let mut rank = vec![0; n];
        let mut done = vec![false; n];
        for _ in 0..n {
            let i = (0..n)
                .filter(|i| !done[*i])
                .min_by_key(|i| edges.iter().filter(|(a, b)| b == i && !done[*a]).count())
                .unwrap();
            done[i] = true;
            for &(a, b) in &edges {
                if a == i && !done[b] {
                    rank[b] = rank[b].max(rank[i] + 1)
                }
            }
        }
        let layers = *rank.iter().max().unwrap() + 1;
        let mut counts = vec![0; layers];
        let mut tracks = vec![0; layers + 1];
        for &r in &rank {
            counts[r] += 1
        }
        let mut sent = vec![false; n];
        for &(a, b) in &edges {
            if !sent[a] {
                tracks[rank[a] + 1] += 1;
                sent[a] = true
            }
            if rank[b] != rank[a] + 1 {
                tracks[rank[b]] += 1
            }
        }
        let labels: Vec<_> = self
            .nodes
            .iter()
            .map(|v| wrap(if compact { &v.id } else { &v.label }, 22))
            .collect();
        let bw = labels
            .iter()
            .flatten()
            .map(|s| s.width())
            .max()
            .unwrap_or(1)
            .max(5)
            + 4;
        let bh = labels.iter().map(Vec::len).max().unwrap_or(1) + 2;
        let (span, depth) = if lr { (bh, bw) } else { (bw, bh) };
        let breadth = counts.iter().max().unwrap() * (span + 3);
        let mut next = vec![0; layers];
        let mut origin = vec![];
        let mut lane = vec![];
        let mut len = 0;
        for &number in &tracks {
            lane.push(len + 1);
            if number > 0 {
                len += number + 2
            }
            origin.push(len);
            len += depth;
        }
        len -= depth;
        let mut pos = vec![];
        for &r in &rank {
            pos.push((
                (breadth - counts[r] * (span + 3)) / 2 + next[r] * (span + 3) + span / 2,
                origin[r],
            ));
            next[r] += 1
        }
        let xy = |u, v| if lr { (v, u) } else { (u, v) };
        let centers = pos.iter().map(|&(u, v)| xy(u, v + depth / 2)).collect();
        let mut outer = breadth;
        let mut paths = vec![];
        let mut outgoing_track = vec![None; n];
        for &(a, b) in &edges {
            let (x, y) = pos[a];
            let (p, q) = pos[b];
            let r = rank[a] + 1;
            let t = *outgoing_track[a].get_or_insert_with(|| {
                let track = lane[r];
                lane[r] += 1;
                track
            });
            let mut path = vec![(x, y + depth - 1), (x, t)];
            if rank[b] != r {
                let s = lane[rank[b]];
                lane[rank[b]] += 1;
                path.extend([(outer, t), (outer, s), (p, s)]);
                outer += 2;
            } else {
                path.push((p, t))
            }
            path.push((p, q));
            paths.push(path);
        }
        let (w, h) = xy(outer, len);
        let mut drawing = Drawing {
            rows: vec![],
            graph_height: 0,
            centers,
            preview: Default::default(),
        };
        if w * h > 120000 || w > 2000 || h > 1600 {
            drawing.centers = vec![(0, 0); n];
            drawing.rows.push(line("Large graph · connections", WARN));
            drawing.rows.extend(
                self.nodes
                    .iter()
                    .map(|n| line(format!("{}  {}", n.id, n.label.replace('\n', " ")), CYAN)),
            );
            drawing.rows.extend(self.relations(None));
            return drawing;
        }
        let mut ink = vec![(0u8, true, false, false); w * h];
        for (i, path) in paths.iter().enumerate() {
            let (a, b) = edges[i];
            let lit = focus.is_none_or(|f| a == f || b == f);
            for seg in path.windows(2) {
                let (mut x, mut y) = xy(seg[0].0, seg[0].1);
                let (p, q) = xy(seg[1].0, seg[1].1);
                while (x, y) != (p, q) {
                    let (dx, dy, out, back) = if x < p {
                        (1, 0, 2, 8)
                    } else if x > p {
                        (-1, 0, 8, 2)
                    } else if y < q {
                        (0, 1, 4, 1)
                    } else {
                        (0, -1, 1, 4)
                    };
                    let k = &mut ink[y * w + x];
                    k.0 |= out;
                    k.1 &= self.edges[i].dashed();
                    k.2 |= lit;
                    x = x.saturating_add_signed(dx);
                    y = y.saturating_add_signed(dy);
                    ink[y * w + x].0 |= back;
                }
            }
            let (x, y) = xy(pos[b].0, pos[b].1 - 1);
            ink[y * w + x].3 = true;
        }
        // Place short labels beside isolated vertical runs. Anything that
        // cannot fit goes into the relationship key below the drawing.
        let mut captions = std::collections::BTreeMap::new();
        let mut placed = vec![false; edges.len()];
        if !lr && !compact {
            for (i, &(a, b)) in edges.iter().enumerate() {
                let e = &self.edges[i];
                let (x, y) = paths[i][1];
                if e.label.is_empty()
                    || e.dashed()
                    || rank[b] != rank[a] + 1
                    || pos[b].0 != x
                    || edges.iter().filter(|v| v.0 == a).count() != 1
                {
                    continue;
                }
                if ink[y * w..(y + 1) * w].iter().filter(|p| p.0 != 0).count() == 1 {
                    captions.insert(y, (x + 2, e.label.clone()));
                    placed[i] = true;
                }
            }
        }
        let mut boxes = vec![vec![]; h];
        for (i, &(u, v)) in pos.iter().enumerate() {
            let (x, y) = xy(u - span / 2, v);
            let node = &self.nodes[i];
            let color = if focus == Some(i) { OK } else { node.color() };
            let mut top = format!("┌{}┐", "─".repeat(bw - 2));
            let mut bottom = format!("└{}┘", "─".repeat(bw - 2));
            let incoming = edges.iter().any(|e| e.1 == i);
            let outgoing = edges.iter().any(|e| e.0 == i);
            if !lr {
                if incoming {
                    top.replace_range(bw / 2 * 3..bw / 2 * 3 + 3, "┴")
                }
                if outgoing {
                    bottom.replace_range(bw / 2 * 3..bw / 2 * 3 + 3, "┬")
                }
            }
            boxes[y].push((x, top, color));
            for j in 0..bh - 2 {
                let offset = (bh - 2 - labels[i].len()) / 2;
                let t = j
                    .checked_sub(offset)
                    .and_then(|k| labels[i].get(k))
                    .map_or("", String::as_str);
                let pad = bw - 2 - t.width();
                let mid = lr && j + 1 == bh / 2;
                boxes[y + j + 1].push((
                    x,
                    format!(
                        "{}{}{t}{}{}",
                        if mid && incoming { "┤" } else { "│" },
                        " ".repeat(pad / 2),
                        " ".repeat(pad - pad / 2),
                        if mid && outgoing { "├" } else { "│" }
                    ),
                    color,
                ))
            }
            boxes[y + bh - 1].push((x, bottom, color))
        }
        for (y, boxes) in boxes.into_iter().enumerate() {
            let mut row = Row::default();
            let mut x = 0;
            let mut it = boxes.into_iter().peekable();
            while x < w {
                if it.peek().is_some_and(|b| b.0 == x) {
                    let (_, t, c) = it.next().unwrap();
                    row.push_span(s(t, c).bg(CODE));
                    x += bw;
                    continue;
                }
                let (mask, dash, lit, arrow) = ink[y * w + x];
                if mask == 0 {
                    let start = x;
                    while x < w && ink[y * w + x].0 == 0 && it.peek().is_none_or(|b| b.0 != x) {
                        x += 1
                    }
                    row.push_span(" ".repeat(x - start));
                    continue;
                }
                let ch = if arrow {
                    if lr { "▶" } else { "▼" }
                } else {
                    match mask {
                        5 if dash => "┊",
                        10 if dash => "┄",
                        _ => [
                            " ", "│", "─", "└", "│", "│", "┌", "├", "─", "┘", "─", "┴", "┐", "┤",
                            "┬", "┼",
                        ][mask as usize],
                    }
                };
                row.push_span(s(
                    ch,
                    if !lit {
                        BORDER
                    } else if dash {
                        MUTED
                    } else if focus.is_some() {
                        CYAN
                    } else {
                        SECOND
                    },
                ));
                x += 1
            }
            if let Some((at, label)) = captions.remove(&y) {
                while row.width() > at
                    && row
                        .spans
                        .last()
                        .is_some_and(|s| s.content.trim().is_empty())
                {
                    row.spans.pop();
                }
                row.push_span(" ".repeat(at.saturating_sub(row.width())));
                row.push_span(s(label, SECOND))
            }
            if row
                .spans
                .last()
                .is_some_and(|s| s.content.trim().is_empty())
            {
                row.spans.pop();
            }
            drawing.rows.push(row)
        }
        drawing.graph_height = drawing.rows.len();
        if compact || !self.groups.is_empty() {
            for (i, group) in self.groups.iter().enumerate() {
                let parent = group
                    .parent
                    .map(|p| format!("{} / ", self.groups[p].title))
                    .unwrap_or_default();
                drawing
                    .rows
                    .push(line(format!("  {parent}{}", group.title), BRAND));
                for n in self.nodes.iter().filter(|n| n.group == Some(i)) {
                    drawing.rows.push(component_key(n));
                }
            }
            if compact {
                if !self.groups.is_empty() && self.nodes.iter().any(|n| n.group.is_none()) {
                    drawing.rows.push(line("  Top level", BRAND));
                }
                drawing.rows.extend(
                    self.nodes
                        .iter()
                        .filter(|n| n.group.is_none())
                        .map(component_key),
                );
            }
        }
        if compact {
            for e in &self.edges {
                if !e.label.is_empty() || e.dashed() {
                    let arrow = if e.dashed() { "┄→" } else { "→" };
                    drawing.rows.push(line(
                        format!("  {} {arrow} {}  {} {}", e.from, e.to, e.label, e.status),
                        SECOND,
                    ));
                }
            }
        } else {
            drawing.rows.extend(
                self.relations(None)
                    .into_iter()
                    .zip(&self.edges)
                    .enumerate()
                    .filter(|(i, (_, e))| !placed[*i] && (!e.label.is_empty() || e.dashed()))
                    .map(|(_, (r, _))| r),
            );
        }
        drawing
    }
}
fn component_key(n: &Node) -> Row {
    line(
        format!("    {}  {}", n.id, n.label.replace('\n', " ")),
        CYAN,
    )
}
impl Edge {
    fn dashed(&self) -> bool {
        !matches!(self.status.as_str(), "" | "verified")
    }
}
impl Node {
    fn color(&self) -> Color {
        match self.status.as_str() {
            "failed" => FAIL,
            "warning" => WARN,
            _ => match self.kind.as_str() {
                "database" => CYAN,
                "cache" => PATH,
                "queue" => KEYWORD,
                "external" => Color::Blue,
                "frontend" => TEXT,
                _ => BRAND,
            },
        }
    }
}
impl Drawing {
    fn inline_width(&self) -> usize {
        if !(1..=160).contains(&self.graph_height) {
            return usize::MAX;
        }
        self.rows[..self.graph_height]
            .iter()
            .map(Row::width)
            .max()
            .unwrap_or(0)
    }
    pub fn fits(&self, width: usize) -> bool {
        self.inline_width() <= width
    }
    pub fn inline(&self, graph: &Graph, width: usize) -> &Drawing {
        if self.fits(width) {
            return self;
        }
        self.preview.get_or_init(|| {
            let lr = graph.direction == "LR";
            let first = graph.draw(None, true, lr);
            let other = graph.draw(None, true, !lr);
            Box::new(if other.inline_width() < first.inline_width() {
                other
            } else {
                first
            })
        })
    }
}
pub struct Drawing {
    preview: std::cell::OnceCell<Box<Drawing>>,
    /// Rows below this boundary are prose labels and can wrap independently.
    pub graph_height: usize,
    pub rows: Vec<Row>,
    pub centers: Vec<(usize, usize)>,
}

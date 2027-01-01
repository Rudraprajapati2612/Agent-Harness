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
}
enum Block {
    User(String),
    Text {
        id: String,
        body: String,
        literal: bool,
    },
    Tools(Vec<Tool>),
    Notice(String, Color),
    Summary(String, String),
}
#[derive(Default, Debug, Clone, Copy, PartialEq)]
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

use crate::{
    document::{Document, Kind, Logical},
    layout::*,
    protocol::plain,
};
use std::collections::BTreeSet;
#[derive(Default, Clone, Copy, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Compact,
    #[default]
    Normal,
    Focus,
    Verbose,
}

#[derive(Default)]
pub struct Conversation {
    blocks: Vec<Block>,
    running: Vec<(usize, usize)>,
    changed_blocks: BTreeSet<usize>,
    pub docs: Vec<Document>,
    pub cache: Vec<Visual>,
    width: usize,
    dirty: Option<usize>,
    // First visual row of the unfinished top-level Markdown node.
    resume: Option<(usize, usize, usize)>,
    offsets: Vec<usize>,
    pub scroll: ConversationScroll,
    pub expanded: bool,
    pub numbers: bool,
    activity: std::collections::BTreeMap<usize, usize>,
    open_prompts: BTreeSet<usize>,
    pub mode: Mode,
    pub prose: usize,
    pub selection: Option<Selection>,
    pub folds: BTreeSet<Id>,
    pub focus: Option<Id>,
    pub hits: Vec<Selection>,
    pub active_hit: usize,
    pub query: Option<String>,
    pub destination: Option<Pos>,
    pub restore: Option<(ScrollMode, usize)>,
}
impl Conversation {
    pub fn invalidate(&mut self, i: usize) {
        self.resume = None;
        self.mark_dirty(i)
    }
    fn mark_dirty(&mut self, i: usize) {
        self.dirty = Some(self.dirty.unwrap_or(i).min(i))
    }
    fn changed(&mut self, i: usize) {
        self.changed_blocks.insert(i);
        if self.scroll.mode == ScrollMode::ReadingHistory {
            self.scroll.unread = true;
        }
        self.mark_dirty(i)
    }
    fn add(&mut self, b: Block) {
        self.changed(self.blocks.len());
        self.blocks.push(b);
        self.docs.push(Document::default())
    }
    pub fn toggle(&mut self) {
        self.expanded = !self.expanded;
        self.invalidate(0)
    }
    pub fn original(&self, i: usize) -> Option<&str> {
        match self.blocks.get(i)? {
            Block::User(t) => Some(t),
            _ => None,
        }
    }
    pub fn prompt_toggle(&mut self, i: usize) {
        if !self.open_prompts.insert(i) {
            self.open_prompts.remove(&i);
        }
        self.invalidate(i)
    }
    pub fn user(&mut self, text: String) {
        self.add(Block::User(plain(&text)))
    }
    pub fn summary(&mut self, text: String, extra: String) {
        self.add(Block::Summary(text, extra))
    }
    pub fn notice(&mut self, text: String, c: Color) {
        self.add(Block::Notice(plain(&text), c))
    }
    pub fn delta(&mut self, id: String, text: String) {
        self.append(id, text, false)
    }
    pub fn append(&mut self, id: String, text: String, literal: bool) {
        if let Some(Block::Text { id: last, body, .. }) = self.blocks.last_mut()
            && last == &id
        {
            body.push_str(&text);
            self.changed(self.blocks.len() - 1)
        } else {
            self.add(Block::Text {
                id,
                body: text,
                literal,
            })
        }
    }
    // Only collapse short planning sentences at a real tool boundary. Any
    // substantive content, mixed messages and unrecognized forms stay visible.
    pub fn progress(&mut self, message: &str) {
        static PLAN: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
            regex::Regex::new(r"(?i)^(?:I['’]ll|I will|Let me|I['’]m going to) (?:start by |continue |now )?(?:read|inspect|map|check|explore|trace|review|verify|search|record)(?:ing)? [\w /-]{1,110}\.?$").unwrap()
        });
        if let Some(Block::Text {
            id,
            body,
            literal: false,
        }) = self.blocks.last()
            && id == message
            && PLAN.is_match(body.trim())
            && !body.to_lowercase().split_whitespace().any(|v| {
                matches!(
                    v,
                    "failure"
                        | "failed"
                        | "error"
                        | "warning"
                        | "risk"
                        | "missing"
                        | "permission"
                        | "but"
                        | "because"
                        | "denied"
                        | "unsafe"
                )
            })
        {
            let i = self.blocks.len() - 1;
            self.activity.insert(i, 1);
            self.invalidate(i)
        }
    }
    pub fn group_activity(&mut self) {
        let start = self
            .blocks
            .iter()
            .rposition(|v| matches!(v, Block::User(_)))
            .map_or(0, |i| i + 1);
        let mut items = vec![];
        for i in start..self.blocks.len() {
            if self.activity.contains_key(&i)
                || matches!(&self.blocks[i],Block::Tools(v) if v.iter().all(|t|t.explore()&&matches!(t.result,Some((true,_)))))
            {
                items.push(i)
            }
        }
        if items.len() > 1 {
            let first = items[0];
            let count = items.len();
            for i in items {
                self.activity.insert(i, if i == first { count } else { 0 });
            }
            self.invalidate(first)
        }
    }
    pub fn tool(&mut self, id: String, op: String, target: String) {
        let tool = Tool {
            id,
            op: clean(&op),
            target: plain(&target),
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
    pub fn result(&mut self, id: &str, ok: bool, detail: String) -> Option<String> {
        let mut command = None;
        for (index, &(block, slot)) in self.running.iter().enumerate().rev() {
            if let Block::Tools(tools) = &mut self.blocks[block]
                && tools[slot].id == id
            {
                if tools[slot].op == "Run" && (ok || detail.starts_with("exit ")) {
                    command = Some(tools[slot].target.clone())
                }
                tools[slot].result = Some((ok, plain(&detail)));
                self.running.remove(index);
                self.changed(block);
                break;
            }
        }
        command
    }
    pub fn active(&self) -> Option<&Tool> {
        let &(block, slot) = self.running.last()?;
        match &self.blocks[block] {
            Block::Tools(tools) => Some(&tools[slot]),
            _ => unreachable!(),
        }
    }
    pub fn finish(&mut self) {
        // Reference definitions may affect earlier paragraphs.
        if let Some(Block::Text { body, .. }) = self.blocks.last()
            && body.contains("]:")
        {
            self.docs.last_mut().unwrap().finalize();
            self.resume = None;
            self.changed(self.blocks.len() - 1)
        }
        while let Some(t) = self.active() {
            self.result(&t.id.clone(), false, "stopped".into());
        }
    }
    pub fn reset(&mut self) {
        *self = Self {
            mode: self.mode,
            prose: self.prose,
            expanded: self.mode == Mode::Verbose,
            numbers: self.numbers,
            ..Default::default()
        }
    }
    pub fn configure(&mut self, mode: Mode, prose: usize) {
        self.mode = mode;
        self.prose = prose;
        self.expanded = mode == Mode::Verbose;
        self.invalidate(0)
    }
    pub fn collect(&self, range: Option<Selection>) -> String {
        let (a, b) = range.unwrap_or(((0, 0, 0), (usize::MAX, usize::MAX, usize::MAX)));
        let mut text = String::new();
        let mut prev = None;
        for (i, doc) in self
            .docs
            .iter()
            .enumerate()
            .take(b.0.saturating_add(1))
            .skip(a.0)
        {
            for (j, l) in doc.lines.iter().enumerate() {
                if !l.visible
                    || matches!(l.kind, Kind::Header { .. } | Kind::Rule)
                    || (i, j) < (a.0, a.1)
                    || (i, j) > (b.0, b.1)
                {
                    continue;
                }
                let start = if (i, j) == (a.0, a.1) { a.2 } else { 0 };
                let end = if (i, j) == (b.0, b.1) {
                    b.2.min(l.text.len())
                } else {
                    l.text.len()
                };
                if let Some(value) = l.text.get(start..end) {
                    if let Some(last) = prev {
                        if i != last || l.gap {
                            text.push('\n')
                        }
                        text.push(if matches!(l.kind, Kind::Cell { col: 1.., .. }) {
                            '\t'
                        } else {
                            '\n'
                        })
                    }
                    if start == 0 && !matches!(l.kind, Kind::Tool) && !l.prefix.contains('│') {
                        text.push_str(&l.prefix)
                    }
                    text.push_str(value);
                    prev = Some(i);
                }
            }
        }
        text
    }
    pub fn locate(&self, pos: Pos) -> Option<usize> {
        let start = *self.offsets.get(pos.0)?;
        let end = self
            .offsets
            .get(pos.0 + 1)
            .copied()
            .unwrap_or(self.cache.len());
        let mut fallback = start;
        for (i, row) in self.cache.iter().enumerate().take(end).skip(start) {
            if row.action == Some((pos.0, pos.1)) && row.parts.is_empty() {
                return Some(i);
            }
            if row.anchor() <= pos {
                fallback = i
            }
            if row
                .parts
                .iter()
                .any(|p| p.line == pos.1 && (p.bytes.contains(&pos.2) || p.bytes.start == pos.2))
            {
                return Some(i);
            }
        }
        Some(fallback)
    }
    pub fn jump(&mut self, forward: bool, user: bool) {
        let top = self.scroll.offset;
        let mut targets = self.blocks.iter().enumerate().filter_map(|(i, b)| {
            if matches!(
                (b, user),
                (Block::User(_), true) | (Block::Text { .. }, false)
            ) {
                self.offsets.get(i).copied()
            } else {
                None
            }
        });
        let dest = if forward {
            targets.find(|&v| v > top)
        } else {
            targets.rfind(|&v| v < top)
        };
        if let Some(n) = dest {
            self.scroll.offset = n;
            self.scroll.move_by(0)
        }
    }
    pub fn toggle_fold(&mut self, id: Id, closed: bool) {
        if closed {
            self.folds.insert(id);
        } else {
            self.folds.remove(&id);
        }
        self.scroll.mode = ScrollMode::ReadingHistory;
        self.invalidate(id.0)
    }
    pub fn search(&mut self, query: String) {
        self.query = Some(query);
        self.active_hit = 0;
        self.find_matches();
        self.destination = self.hits.first().map(|m| m.0);
    }
    fn find_matches(&mut self) {
        self.hits.clear();
        let Some(q) = self.query.as_ref().filter(|v| !v.is_empty()) else {
            return;
        };
        let Ok(re) = regex::RegexBuilder::new(&regex::escape(q))
            .case_insensitive(true)
            .build()
        else {
            return;
        };
        for (i, d) in self.docs.iter().enumerate() {
            for (j, l) in d.lines.iter().enumerate() {
                self.hits.extend(
                    re.find_iter(&l.text)
                        .map(|m| ((i, j, m.start()), (i, j, m.end()))),
                )
            }
        }
    }
    fn parse(&mut self, i: usize) {
        let d = &mut self.docs[i];
        match &self.blocks[i] {
            Block::User(t) => *d = Document::literal(t, TEXT),
            Block::Notice(t, c) => *d = Document::literal(t, *c),
            Block::Summary(t, extra) => {
                *d = Document::literal(t, SECOND);
                d.lines[0].spans =
                    line(&d.lines[0].text, if t.starts_with('✓') { OK } else { WARN });
                if !extra.is_empty() {
                    d.lines
                        .push(Logical::new(Kind::Literal, line(extra, MUTED)))
                }
            }
            Block::Text { body, literal, .. } => {
                let text = plain(body);
                if *literal {
                    *d = Document::literal(&text, TEXT)
                } else {
                    // An unfinished inline marker can disappear or a paragraph
                    // can turn into table cells. Recover a selected run by
                    // matching its literal text in the affected document.
                    let selected = self.selection.and_then(|(a, b)| {
                        if a.0 != i || b.0 != i || a.1 != b.1 || a.2 == b.2 {
                            return None;
                        }
                        Some((a, b, d.lines.get(a.1)?.text.get(a.2..b.2)?.to_owned()))
                    });
                    d.update(&text);
                    if let Some((a, b, value)) = selected
                        && d.lines.get(a.1).and_then(|l| l.text.get(a.2..b.2))
                            != Some(value.as_str())
                    {
                        self.selection = d
                            .lines
                            .iter()
                            .enumerate()
                            .skip(a.1.saturating_sub(1))
                            .filter_map(|(j, l)| {
                                l.text
                                    .match_indices(&value)
                                    .min_by_key(|(n, _)| n.abs_diff(a.2))
                                    .map(|(n, _)| ((i, j, n), (i, j, n + value.len())))
                            })
                            .min_by_key(|(p, _)| p.1.abs_diff(a.1))
                    }
                }
            }
            Block::Tools(v) => {
                d.lines.clear();
                for t in v {
                    let (icon, color) = match t.result {
                        Some((true, _)) => ("✓", OK),
                        Some((false, _)) => ("✗", FAIL),
                        None => ("⠋", ACTIVE),
                    };
                    let mut target = t.target.split('\n');
                    let mut l = Logical::new(
                        Kind::Tool,
                        Line::from(vec![
                            s(format!("{} ", t.op), SECOND),
                            s(
                                target.next().unwrap_or(""),
                                if t.op == "Run" { TEXT } else { CYAN },
                            ),
                        ]),
                    );
                    l.prefix = icon.into();
                    l.spans.style = l.spans.style.fg(color);
                    d.lines.push(l);
                    for v in target {
                        d.lines.push(Logical::new(Kind::Literal, line(v, TEXT)))
                    }
                    if let Some((ok, detail)) = &t.result {
                        for v in detail.split('\n') {
                            d.lines.push(Logical::new(
                                Kind::Literal,
                                line(v, if *ok { MUTED } else { FAIL }),
                            ))
                        }
                    }
                }
            }
        }
    }
    fn layout_block(&mut self, i: usize, w: usize, first: usize) {
        let b = &self.blocks[i];
        let rows = &mut self.cache;
        let keep = self.docs[i].keep;
        let lines = &mut self.docs[i].lines;
        let dense = matches!(self.mode, Mode::Compact | Mode::Focus);
        let search = self.query.is_some();
        let add = |r| Visual::decoration(i, r);
        if !search
            && !self.expanded
            && let Some(count) = self.activity.get(&i)
        {
            if *count > 0 {
                rows.push(add(line(
                    format!("  ▸ Activity · {count} updates · Tab to expand"),
                    SECOND,
                )))
            }
            for l in lines {
                l.visible = false
            }
            return;
        }
        if first == 0 {
            if !rows.is_empty() && !dense {
                rows.push(add(Row::default()))
            }
            match b {
                Block::User(_) => rows.push(add(pair(
                    line("│ USER", BRAND).bold(),
                    line("Copy · Reuse · Edit", SECOND),
                    w,
                ))),
                Block::Text { literal: false, .. } if !dense => {
                    rows.push(add(line("  ORBIT", MUTED).bold()))
                }
                Block::Tools(v) => {
                    let explore = v[0].explore();
                    if (explore || dense)
                        && v.iter().all(|t| matches!(t.result, Some((true, _))))
                        && !search
                    {
                        let n = v
                            .iter()
                            .filter(|t| matches!(t.op.as_str(), "Search" | "Search code"))
                            .count();
                        let label = if explore {
                            format!(
                                "Explored {} files and {n} search{}",
                                v.len() - n,
                                if n == 1 { "" } else { "es" }
                            )
                        } else {
                            format!("{} operations", v.len())
                        };
                        rows.push(add(line(
                            format!(
                                "  {} {label}  (Tab to toggle)",
                                if self.expanded { "▾" } else { "▸" }
                            ),
                            SECOND,
                        )));
                        if !self.expanded {
                            for l in lines {
                                l.visible = false
                            }
                            return;
                        }
                    }
                }
                _ => {}
            }
        }
        let prose = match (self.mode, self.prose) {
            (_, usize::MAX) => w,
            (_, n) if n > 0 => n.saturating_add(2).min(w),
            (Mode::Focus, _) => w.min(86),
            _ => w.min(match w + 4 {
                0..=109 => 98,
                110..=139 => 112,
                140..=189 => 122,
                _ => 132,
            }),
        };
        let body_start = rows.len();
        let mut hide = None;
        let mut skip_code = false;
        let mut number = 0usize;
        let mut j = first;
        while j < lines.len() {
            if j == keep
                && keep != 0
                && self.folds.is_empty()
                && !self.numbers
                && i + 1 == self.blocks.len()
            {
                self.resume = Some((i, j, rows.len()))
            }
            let id = (i, j);
            let closed = !search && self.folds.contains(&id);
            let l = &mut lines[j];
            if let Kind::Heading(n) = l.kind
                && hide.is_some_and(|level| n <= level)
            {
                hide = None
            }
            if !matches!(l.kind, Kind::Code) {
                skip_code = false
            }
            l.visible = hide.is_none() && !skip_code;
            if matches!(b, Block::Summary(..)) && !search {
                l.visible = self.expanded
                    || match self.mode {
                        Mode::Focus | Mode::Compact => j == 0,
                        Mode::Normal => j <= 1,
                        Mode::Verbose => true,
                    }
            }
            if !l.visible {
                j += 1;
                continue;
            }
            if l.gap && !dense && j > 0 {
                rows.push(add(Row::default()))
            }
            let arrow = if closed { "▸" } else { "▾" };
            match &l.kind {
                Kind::Heading(n) => {
                    if closed {
                        hide = Some(*n)
                    }
                    flow(
                        rows,
                        id,
                        l,
                        prose,
                        line(format!("  {arrow} "), MUTED),
                        line("    ", MUTED),
                    )
                }
                Kind::Header {
                    lang,
                    source,
                    complete,
                } => {
                    if *complete && matches!(lang.as_str(), "mermaid" | "orbit-diagram") && !search
                    {
                        let mut header = add(Row::default());
                        header.action = Some(id);
                        header.copy = Some(w.saturating_sub(4));
                        if let Some((g, d)) = &l.graph {
                            skip_code = true;
                            header.prefix = pair(
                                line(format!("  {arrow} {} · {}", g.title(), g.summary()), BRAND),
                                line("Open · Copy", CYAN),
                                w,
                            )
                            .bg(SURFACE);
                            rows.push(header);
                            if !closed {
                                let resized;
                                let d = if g.is_sequence() {
                                    if d.fits(w) {
                                        d
                                    } else {
                                        resized = g.sequence_layout(w, None, false);
                                        &resized
                                    }
                                } else {
                                    d.inline(g, w)
                                };
                                if !g.is_sequence() && !d.fits(w) {
                                    rows.push(add(line(
                                        format!(
                                            "  Preview · {} of {} edges · /diagram for full layout",
                                            g.edges.len().min(12),
                                            g.edges.len()
                                        ),
                                        SECOND,
                                    )));
                                    if g.edges.is_empty() {
                                        for n in &g.nodes {
                                            rows.extend(
                                                wrap(&n.label, w)
                                                    .into_iter()
                                                    .map(|t| add(line(t, CYAN))),
                                            )
                                        }
                                    }
                                    for row in g.relations(None).iter().take(12) {
                                        rows.extend(
                                            wrap(&row.to_string(), w)
                                                .into_iter()
                                                .map(|t| add(line(t, SECOND))),
                                        )
                                    }
                                } else {
                                    rows.extend(d.rows[..d.graph_height].iter().cloned().map(add));
                                    for key in &d.rows[d.graph_height..] {
                                        if key.width() <= w {
                                            rows.push(add(key.clone()))
                                        } else {
                                            let color = key
                                                .spans
                                                .first()
                                                .and_then(|s| s.style.fg)
                                                .unwrap_or(SECOND);
                                            rows.extend(
                                                wrap(&key.to_string(), w)
                                                    .into_iter()
                                                    .map(|t| add(line(t, color))),
                                            );
                                        }
                                    }
                                }
                            }
                        } else {
                            header.prefix = pair(
                                line(format!("  {arrow} Unsupported diagram · source"), WARN),
                                line("Open · Copy", CYAN),
                                w,
                            );
                            rows.push(header);
                            number = 0;
                            skip_code = closed;
                        }
                        j += 1;
                        continue;
                    }
                    skip_code = closed;
                    number = 0;
                    let label = format!(
                        "{}{} lines  ",
                        if *complete { "Copy · " } else { "" },
                        source.lines().count()
                    );
                    let left = format!(
                        "  {arrow} {}",
                        lang.graphemes(true)
                            .take(w.saturating_sub(label.width() + 5) / 2)
                            .collect::<String>()
                    );
                    let mut row =
                        add(pair(line(left, SECOND).bold(), line(&label, CYAN), w).bg(SURFACE));
                    row.action = Some(id);
                    row.copy = complete.then_some(w.saturating_sub(label.width()));
                    rows.push(row)
                }
                Kind::Code => {
                    number += 1;
                    let prefix = if self.numbers {
                        format!("{number:>5}  ")
                    } else {
                        "  ".into()
                    };
                    flow(
                        rows,
                        id,
                        l,
                        w,
                        line(&prefix, MUTED).bg(CODE),
                        line(" ".repeat(prefix.len()), MUTED).bg(CODE),
                    )
                }
                Kind::Cell { cols, .. } => {
                    let cols = *cols;
                    let count = 1 + lines[j + 1..]
                        .iter()
                        .take_while(|l| matches!(l.kind, Kind::Cell { first: false, .. }))
                        .count();
                    for cell in &mut lines[j..j + count] {
                        cell.visible = true
                    }
                    table(rows, i, j, &lines[j..j + count], cols.max(1), w);
                    j += count;
                    continue;
                }
                Kind::Rule => rows.push(add(rule(w))),
                Kind::Tool => flow(
                    rows,
                    id,
                    l,
                    w,
                    line(
                        format!("  {} ", l.prefix),
                        l.spans.style.fg.unwrap_or(MUTED),
                    ),
                    line("    ", MUTED),
                ),
                _ => {
                    let prefix = match b {
                        Block::User(_) => "│ ".into(),
                        Block::Tools(_) => "    ".into(),
                        _ => format!("  {}", l.prefix),
                    };
                    let limit = if matches!(l.kind, Kind::Prose)
                        && !l
                            .text
                            .split_whitespace()
                            .any(|s| s.len() > prose / 2 && s.contains('/'))
                    {
                        prose
                    } else {
                        w
                    };
                    let rest = " ".repeat(prefix.width());
                    flow(
                        rows,
                        id,
                        l,
                        limit,
                        line(
                            prefix,
                            if matches!(b, Block::User(_)) {
                                BRAND
                            } else {
                                MUTED
                            },
                        ),
                        line(rest, MUTED),
                    )
                }
            }
            j += 1;
        }
        if matches!(b, Block::User(_)) && !search && rows.len() - body_start > 8 {
            let n = rows.len() - body_start - 5;
            let open = self.open_prompts.contains(&i);
            if !open {
                rows.truncate(body_start + 5);
                if let Some(last) = rows.last().and_then(|v| v.parts.last()) {
                    for l in lines.iter_mut().skip(last.line + 1) {
                        l.visible = false
                    }
                }
            }
            let mut r = add(line(
                if open {
                    "  ▾ Collapse prompt".into()
                } else {
                    format!("  ▸ Show full prompt · {n} more rows")
                },
                CYAN,
            ));
            r.action = Some((i, 0));
            rows.push(r);
        }
    }
    pub fn rows(&mut self, w: usize, h: usize, spinner: &str) -> Vec<Row> {
        if self.width != w {
            self.width = w;
            self.invalidate(0)
        }
        if let Some(from) = self.dirty.take() {
            let anchor = if self.scroll.mode == ScrollMode::ReadingHistory {
                self.cache
                    .get(self.scroll.offset)
                    .filter(|r| r.block >= from)
                    .map(|r| {
                        (
                            r.anchor(),
                            (r.parts.is_empty() && r.action.is_none())
                                .then_some(self.scroll.offset - self.offsets[r.block]),
                        )
                    })
            } else {
                None
            };
            let resume = self
                .resume
                .take()
                .filter(|(i, _, _)| *i == from && self.changed_blocks.contains(i));
            let offset = self.offsets.get(from).copied().unwrap_or(self.cache.len());
            self.cache.truncate(resume.map_or(offset, |(_, _, n)| n));
            self.offsets.truncate(from);
            for i in from..self.blocks.len() {
                self.offsets
                    .push(if i == from { offset } else { self.cache.len() });
                if self.changed_blocks.remove(&i) {
                    self.parse(i)
                }
                self.layout_block(i, w, resume.filter(|t| t.0 == i).map_or(0, |t| t.1))
            }
            if self.query.is_some() {
                self.find_matches()
            }
            if let Some((pos, decoration)) = anchor {
                self.scroll.offset = if let Some(delta) = decoration {
                    (self.offsets[pos.0] + delta).min(
                        self.offsets
                            .get(pos.0 + 1)
                            .copied()
                            .unwrap_or(self.cache.len())
                            .saturating_sub(1),
                    )
                } else {
                    self.locate(pos).unwrap_or(0)
                }
            }
        }
        if let Some(pos) = self.destination.take()
            && let Some(n) = self.locate(pos)
        {
            self.scroll.mode = ScrollMode::ReadingHistory;
            self.scroll.offset = n.saturating_sub(h / 3);
        }
        if let Some((mode, n)) = self.restore.take() {
            self.scroll.mode = mode;
            self.scroll.offset = n
        }
        self.scroll.layout(self.cache.len(), h);
        self.cache[self.scroll.offset..]
            .iter()
            .take(h)
            .map(|v| {
                let lines = &self.docs[v.block].lines;
                let mut row = v.paint(
                    lines,
                    self.selection,
                    &self.hits,
                    self.hits.get(self.active_hit).copied(),
                    self.focus,
                );
                if let Some(icon) = row.spans.first_mut()
                    && icon.content == "  ⠋ "
                {
                    icon.content = format!("  {spinner} ").into()
                }
                row
            })
            .collect()
    }
}

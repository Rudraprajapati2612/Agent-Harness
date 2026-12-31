use crate::{
    app::ViewScroll,
    protocol::{Usage, clean},
    theme::*,
    ui::{context_color, pct, short, stats},
};
use crossterm::event::KeyCode::{self, *};
use ratatui::prelude::*;
use std::collections::BTreeMap;

#[derive(Default, serde::Deserialize, Debug)]
#[serde(default)]
pub struct Metric {
    pub kind: String,
    pub name: String,
    pub request: u64,
    pub message: String,
    pub stop: String,
    pub ms: Option<f64>,
    pub ttft: Option<f64>,
    pub input: Option<u64>,
    pub output: Option<u64>,
    pub read: Option<u64>,
    pub write: Option<u64>,
    pub path: Option<String>,
    pub offset: Option<u64>,
    pub limit: Option<u64>,
    pub ok: Option<bool>,
    pub duplicate: bool,
    pub bytes: Option<u64>,
    pub estimated: Option<u64>,
    pub margin: Option<u64>,
    pub before: Option<u64>,
    pub after: Option<u64>,
    pub reserved: Option<u64>,
    pub pruned: Option<u64>,
    pub compacted: Option<u64>,
    pub parts: BTreeMap<String, u64>,
    pub format: Option<String>,
}
impl Metric {
    fn used(&self) -> Option<u64> {
        Some(self.input?.saturating_add(self.output?))
    }
    fn label(&self, capacity: Option<u64>, growth: bool) -> Row {
        let head = format!(" R{:<3} ", self.request);
        match self.kind.as_str() {
            "model" => {
                let used = self.used();
                let p = pct(used, capacity);
                let mut row = line(head, CYAN);
                row.push_span(s(
                    if growth {
                        format!("{:>7}  ", short(used))
                    } else {
                        format!(
                            "{}↓ {}↑  {}  ",
                            short(self.input),
                            short(self.output),
                            ms(self.ms)
                        )
                    },
                    TEXT,
                ));
                row.push_span(s(
                    bar(used, capacity, if growth { 24 } else { 10 }),
                    context_color(p),
                ));
                row.push_span(s(
                    if growth {
                        format!("  {}", clean(&self.stop))
                    } else {
                        format!("  {}  {}", short(used), clean(&self.stop))
                    },
                    SECOND,
                ));
                row
            }
            "tool" => line(
                format!(
                    "{head}  {} {}  {}  {} B  {}",
                    if self.ok == Some(true) { "✓" } else { "✗" },
                    clean(&self.name),
                    ms(self.ms),
                    num(self.bytes),
                    clean(self.path.as_deref().unwrap_or(""))
                ),
                if self.ok == Some(false) { FAIL } else { SECOND },
            ),
            "context" => line(
                format!(
                    "{head}{} · ~{} input · {} pruned · {} compacted {}",
                    clean(&self.name),
                    short(self.estimated),
                    num(self.pruned),
                    num(self.compacted),
                    if self.before.is_some() {
                        "· checkpoint"
                    } else {
                        ""
                    }
                ),
                if self.before.is_some() { CYAN } else { SECOND },
            ),
            _ => line(format!("{head}{}", clean(&self.name)), WARN),
        }
    }
    fn details(&self) -> Vec<Row> {
        let mut rows = vec![];
        let mut add = |v: String| rows.push(line(format!("       {v}"), SECOND));
        match self.kind.as_str() {
            "context" => {
                add(format!(
                    "~{} input · {} output reserve · {} safety",
                    num(self.estimated),
                    num(self.reserved),
                    num(self.margin)
                ));
                if let Some(b) = self.before {
                    add(format!("Reset / checkpoint  ~{b} → ~{}", num(self.after)))
                }
                if let Some(f) = &self.format {
                    add(format!("Format  {}", clean(f)))
                }
                for (name, n) in &self.parts {
                    if *n > 0 {
                        add(format!("{}  ~{n}", clean(name)))
                    }
                }
            }
            "model" => {
                add(format!(
                    "{} · First text {} · {}",
                    clean(&self.name),
                    ms(self.ttft),
                    clean(&self.stop)
                ));
                add(format!(
                    "{} in · {} out · {} cache read · {} written",
                    num(self.input),
                    num(self.output),
                    num(self.read),
                    num(self.write)
                ));
            }
            "tool" => {
                add(format!(
                    "{} · {} B · {}{}",
                    clean(&self.name),
                    num(self.bytes),
                    ms(self.ms),
                    if self.duplicate { " · duplicate" } else { "" }
                ));
                if let Some(path) = &self.path {
                    add(format!(
                        "{}  offset {}  limit {}",
                        clean(path),
                        num(self.offset),
                        num(self.limit)
                    ))
                }
            }
            _ => {}
        }
        rows
    }
}
fn num(n: Option<u64>) -> String {
    n.map_or("—".into(), |n| n.to_string())
}
fn ms(n: Option<f64>) -> String {
    n.map_or("—".into(), |n| format!("{n:.0}ms"))
}
fn bar(n: Option<u64>, total: Option<u64>, width: usize) -> String {
    if let Some(p) = pct(n, total) {
        let k = (p.min(100) as usize * width + 50) / 100;
        format!("{}{} {p}%", "█".repeat(k), "░".repeat(width - k))
    } else {
        "—".into()
    }
}
#[derive(Default)]
pub struct Analytics {
    pub tab: usize,
    pub index: usize,
    pub open: bool,
    events: Vec<Metric>,
    models: Vec<usize>,
    tools: Vec<usize>,
    requests: BTreeMap<u64, Vec<usize>>,
    tool_cache: std::cell::RefCell<Option<(u64, Vec<Row>)>>,
    detail_top: usize,
}
impl Analytics {
    pub fn terminal(&mut self, label: &str) {
        let request = self.events.last().map_or(0, |m| m.request);
        self.push(Metric {
            kind: "outcome".into(),
            name: label.into(),
            request,
            ..Default::default()
        })
    }
    pub fn push(&mut self, m: Metric) {
        match m.kind.as_str() {
            "model" => self.models.push(self.events.len()),
            "tool" => {
                self.tool_cache.take();
                self.tools.push(self.events.len())
            }
            _ => {}
        }
        self.requests
            .entry(m.request)
            .or_default()
            .push(self.events.len());
        self.events.push(m)
    }
    pub fn selectable(&self) -> bool {
        matches!(self.tab, 2 | 4 | 5)
    }
    fn len(&self) -> usize {
        if self.tab == 5 {
            self.events.len()
        } else {
            self.models.len()
        }
    }
    pub fn move_by(&mut self, d: isize) {
        self.index = self
            .index
            .saturating_add_signed(d)
            .min(self.len().saturating_sub(1));
        self.detail_top = 0
    }
    pub fn key(&mut self, k: KeyCode, scroll: &mut ViewScroll) -> bool {
        match k {
            Tab | BackTab => {
                self.tab = if self.tab == 5 {
                    0
                } else {
                    (self.tab + if k == Tab { 1 } else { 4 }) % 5
                };
                *scroll = ViewScroll::default();
                self.open = false;
                self.index = 0;
                self.detail_top = 0
            }
            Enter | Char(' ') if self.selectable() => {
                self.open = !self.open;
                self.detail_top = 0
            }
            Left | Right if self.open => {
                self.detail_top = if k == Left {
                    self.detail_top.saturating_sub(1)
                } else {
                    self.detail_top + 1
                }
            }
            _ => return false,
        }
        true
    }
    fn tools(&self, u: &Usage) -> Vec<Row> {
        let mut names = BTreeMap::new();
        let mut reads = BTreeMap::new();
        let mut passed = 0;
        let mut failed = 0;
        let mut duplicates = 0;
        let mut total = 0.;
        let mut largest = vec![];
        for &i in &self.tools {
            let m = &self.events[i];
            *names.entry(&m.name).or_insert(0) += 1;
            if matches!(m.name.as_str(), "Read" | "Read local")
                && let Some(path) = &m.path
            {
                *reads.entry(path).or_insert(0usize) += 1
            }
            if m.ok == Some(true) {
                passed += 1
            } else if m.ok == Some(false) {
                failed += 1
            }
            if m.duplicate {
                duplicates += 1
            }
            total += m.ms.unwrap_or_default();
            if let Some(bytes) = m.bytes {
                largest.push((bytes, i))
            }
        }
        let mut r = vec![line(
            format!(
                "{} tool calls in session · {} measured in this trace",
                u.tools,
                self.tools.len()
            ),
            TEXT,
        )];
        if self.tools.is_empty() {
            return r;
        }
        r.push(line(format!("{passed} succeeded · {failed} failed · {duplicates} duplicates · {total:.0}ms summed"),CYAN));
        let mut names: Vec<_> = names.into_iter().collect();
        names.sort_by_key(|v| std::cmp::Reverse(v.1));
        for (k, n) in names {
            r.push(line(format!("  {n:>3}  {}", clean(k)), SECOND))
        }
        let repeated: usize = reads.values().map(|n| n - 1).sum();
        r.push(line(
            format!("Files · {repeated} repeated reads by path"),
            BRAND,
        ));
        let mut reads: Vec<_> = reads.into_iter().collect();
        reads.sort_by_key(|v| std::cmp::Reverse(v.1));
        for (k, n) in reads {
            r.push(line(format!("  {n:>3}  {}", clean(k)), CYAN))
        }
        largest.sort_unstable();
        r.push(line("Largest results", BRAND));
        for (_, i) in largest.into_iter().rev().take(5) {
            r.push(self.events[i].label(None, false))
        }
        r
    }
    pub fn rows(&self, u: &Usage, w: usize, h: usize) -> Vec<Row> {
        let mut tabs = Row::default();
        for (i, t) in ["Overview", "Tokens", "Context", "Tools", "Timeline"]
            .iter()
            .enumerate()
        {
            tabs.push_span(
                s(format!(" {t} "), if self.tab == i { BRAND } else { SECOND })
                    .bg(if self.tab == i { SURFACE } else { BG }),
            )
        }
        let mut r = vec![pair(tabs, line("Tab / ⇧Tab · Esc", MUTED), w)];
        match self.tab {
            0 => {
                let mut overview = stats(u, w);
                overview[0] = r.remove(0);
                if !self.models.is_empty() && h > overview.len() + 3 {
                    let count = self.models.len().min(h - overview.len() - 2).min(10);
                    overview.push(rule(w));
                    overview.push(line(
                        "Recent requests · provider input ↓  output ↑ · context occupancy",
                        BRAND,
                    ));
                    overview.extend(
                        self.models
                            .iter()
                            .rev()
                            .take(count)
                            .rev()
                            .map(|&i| self.events[i].label(u.capacity, false)),
                    );
                }
                return overview;
            }
            1 => {
                r.push(line(
                    "Session tokens · input includes cache reads and writes",
                    BRAND,
                ));
                let combined = u.input.zip(u.output).map(|(a, b)| a.saturating_add(b));
                let uncached = u
                    .input
                    .zip(u.cached)
                    .zip(u.cache_write)
                    .and_then(|((n, r), wr)| n.checked_sub(r)?.checked_sub(wr));
                for (name, n, d) in [
                    ("Input", u.input, combined),
                    ("Output", u.output, combined),
                    ("Cache reads", u.cached, u.input),
                    ("Cache writes", u.cache_write, u.input),
                    ("Uncached input", uncached, u.input),
                    ("Combined", combined, combined),
                ] {
                    r.push(line(
                        format!(
                            "  {name:<17} {:>10}  {}",
                            num(n),
                            bar(n, d, 32.min(w.saturating_sub(39)))
                        ),
                        CYAN,
                    ))
                }
                r.push(line(
                    format!(
                        "Cache hit ratio  {} · {} requests",
                        pct(u.cached, u.input).map_or("—".into(), |v| format!("{v}%")),
                        u.requests
                    ),
                    TEXT,
                ));
                if u.requests > 0 {
                    r.push(line(
                        format!(
                            "Mean per request  {} in · {} out",
                            num(u.input.map(|v| v / u.requests)),
                            num(u.output.map(|v| v / u.requests))
                        ),
                        TEXT,
                    ))
                }
            }
            3 => {
                let mut cache = self.tool_cache.borrow_mut();
                if cache.as_ref().is_none_or(|v| v.0 != u.tools) {
                    *cache = Some((u.tools, self.tools(u)))
                }
                r.extend(cache.as_ref().unwrap().1.iter().cloned())
            }
            _ => {
                let context = self.tab == 2;
                if self.tab == 5 {
                    r[0] = line("Execution trace · current run · Esc Return", BRAND)
                }
                if context {
                    let latest = self.events.iter().rev().find(|m| m.kind == "context");
                    let remaining = u.capacity.zip(u.used).map(|(n, v)| n.saturating_sub(v));
                    r.push(line(
                        format!(
                            "Context growth · last {}/{} · peak {} · {} left",
                            num(u.used),
                            num(u.capacity),
                            num(u.peak),
                            num(remaining)
                        ),
                        context_color(pct(u.used, u.capacity)),
                    ));
                    r.push(line(
                        format!(
                            "Output reserve {} · safety {} · session resets {}",
                            num(u.reserved.or_else(|| latest.and_then(|m| m.reserved))),
                            num(latest.and_then(|m| m.margin)),
                            num(u.resets)
                        ),
                        SECOND,
                    ));
                    if latest.is_some() {
                        let sum = |f: fn(&Metric) -> Option<u64>| {
                            self.events.iter().filter_map(f).sum::<u64>()
                        };
                        r.push(line(format!("Trace · Checkpoints {} · Results pruned {} · Exchanges compacted {}",self.events.iter().filter(|m|m.before.is_some()).count(),sum(|m|m.pruned),sum(|m|m.compacted)),SECOND))
                    }
                }
                r.push(line(
                    "↑↓ Request · Enter Details · ←→ Scroll details · bars show context",
                    MUTED,
                ));
                if self.len() == 0 {
                    r.push(line("No request measurements in this trace", SECOND));
                    return r;
                }
                let visible = h.saturating_sub(r.len()).max(1);
                let start = (self.index + 1).saturating_sub(if self.open { 1 } else { visible });
                for i in (start..self.len()).take(visible) {
                    let j = if self.tab == 5 { i } else { self.models[i] };
                    let m = &self.events[j];
                    let mut row = m.label(u.capacity, context);
                    if context
                        && let Some(c) = self.requests[&m.request]
                            .iter()
                            .map(|&j| &self.events[j])
                            .find(|e| e.kind == "context")
                    {
                        if c.before.is_some() {
                            row.push_span(s(" · checkpoint", CYAN))
                        }
                        if c.pruned.unwrap_or_default() > 0 {
                            row.push_span(s(" · pruned", MUTED))
                        }
                        if c.compacted.unwrap_or_default() > 0 {
                            row.push_span(s(" · compacted", MUTED))
                        }
                    }
                    r.push(if i == self.index { row.bg(SELECT) } else { row });
                    if i == self.index && self.open {
                        let mut info = vec![];
                        for &k in &self.requests[&m.request] {
                            info.extend(self.events[k].details());
                        }
                        let top = self
                            .detail_top
                            .min(info.len().saturating_sub(visible.saturating_sub(1)));
                        r.extend(info.into_iter().skip(top).take(visible.saturating_sub(1)))
                    }
                }
            }
        }
        r
    }
}

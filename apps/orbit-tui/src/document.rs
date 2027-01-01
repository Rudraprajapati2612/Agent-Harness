use crate::{protocol::plain, syntax::highlight, theme::*};
use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag, TagEnd};
use ratatui::prelude::*;
use regex::Regex;
use std::sync::LazyLock;
use unicode_width::UnicodeWidthStr;

pub static FILE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?:[\w./-]+/)?[\w-]+\.[a-zA-Z][\w-]*(?::\d+(?:-\d+)?)?").unwrap()
});

#[derive(Default, Debug)]
pub enum Kind {
    #[default]
    Prose,
    Heading(u8),
    Header {
        lang: String,
        source: String,
        complete: bool,
    },
    Code,
    Cell {
        cols: usize,
        col: usize,
        first: bool,
    },
    Rule,
    Literal,
    Tool,
}
#[derive(Default)]
pub struct Logical {
    pub kind: Kind,
    pub text: String,
    pub spans: Row,
    pub prefix: String,
    pub gap: bool,
    pub visible: bool,
    pub table: Option<String>,
    pub graph: Option<(crate::diagram::Graph, crate::diagram::Drawing)>,
}
impl Logical {
    pub fn new(kind: Kind, spans: Row) -> Self {
        Self {
            kind,
            text: spans.to_string(),
            spans,
            ..Default::default()
        }
    }
    fn push(&mut self, t: &str, style: Style) {
        if t.is_empty() {
            return;
        }
        self.text.push_str(t);
        self.spans.push_span(Span::styled(t.to_owned(), style))
    }
    fn inline(&mut self, t: &str, style: Style) {
        let mut last = 0;
        for m in FILE.find_iter(t) {
            self.push(&t[last..m.start()], style);
            let (path, n) = m.as_str().split_at(m.as_str().find(':').unwrap_or(m.len()));
            // A dotted identifier alone is weak evidence of a path.
            if n.is_empty()
                && !path.contains('/')
                && !matches!(
                    path.rsplit('.').next(),
                    Some(
                        "rs" | "ts"
                            | "js"
                            | "tsx"
                            | "jsx"
                            | "py"
                            | "json"
                            | "yaml"
                            | "yml"
                            | "md"
                            | "toml"
                            | "sh"
                            | "html"
                            | "css"
                            | "sql"
                            | "sol"
                            | "go"
                            | "c"
                            | "h"
                            | "cpp"
                            | "java"
                            | "txt"
                    )
                )
            {
                self.push(m.as_str(), style);
                last = m.end();
                continue;
            }
            self.push(path, style.fg(CYAN));
            self.push(n, style.fg(REF));
            last = m.end();
        }
        self.push(&t[last..], style);
    }
    pub fn width(&self) -> usize {
        self.text.replace('\t', "    ").width()
    }
}
#[derive(Default)]
pub struct Document {
    pub lines: Vec<Logical>,
    // The last top-level node may still change type (e.g. paragraph to table).
    restart: usize,
    pub keep: usize,
}
impl Document {
    pub fn literal(t: &str, c: Color) -> Self {
        Self {
            lines: t
                .split('\n')
                .map(|v| Logical::new(Kind::Literal, line(v, c)))
                .collect(),
            ..Default::default()
        }
    }
    pub fn codes(&self) -> Vec<String> {
        self.lines
            .iter()
            .filter_map(|l| match &l.kind {
                Kind::Header {
                    source,
                    complete: true,
                    ..
                } => Some(source.clone()),
                _ => None,
            })
            .collect()
    }
    pub fn text(&self) -> String {
        let mut result = String::new();
        for l in &self.lines {
            if matches!(l.kind, Kind::Header { .. } | Kind::Rule) {
                continue;
            }
            if !result.is_empty() {
                result.push(if matches!(l.kind, Kind::Cell { col: 1.., .. }) {
                    '\t'
                } else {
                    '\n'
                });
                if l.gap {
                    result.push('\n')
                }
            }
            result.push_str(&l.prefix);
            result.push_str(&l.text);
        }
        result
    }
    pub fn markdown(raw: &str) -> Self {
        let mut d = Self::default();
        d.update(raw);
        d
    }
    pub fn finalize(&mut self) {
        self.restart = 0;
        self.keep = 0;
    }
    pub fn update(&mut self, raw: &str) {
        let base = self.restart;
        self.lines.truncate(self.keep);
        // Accept a standalone bold line with whitespace just inside the
        // closing delimiter. Keep byte offsets and literal code unchanged.
        let adjusted;
        let mut raw = &raw[base..];
        if raw.starts_with("**") && raw.ends_with(" **") && !raw.contains('\n') {
            adjusted = format!("{}** ", &raw[..raw.len() - 3]);
            raw = &adjusted;
        }
        let mut current = Logical::default();
        let mut styles = vec![Style::default().fg(TEXT)];
        let mut lists: Vec<Option<u64>> = vec![];
        let mut quote = 0;
        let mut depth = 0usize;
        let mut table = None;
        let mut col = 0;
        let mut first_cell = false;

        let mut code = None;
        let mut source = String::new();
        let mut gap = base > 0;
        let flush = |l: &mut Logical, lines: &mut Vec<Logical>| {
            if !l.text.is_empty() || !l.prefix.is_empty() || matches!(l.kind, Kind::Cell { .. }) {
                lines.push(std::mem::take(l))
            }
        };
        for (e, range) in Parser::new_ext(
            raw,
            Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS,
        )
        .into_offset_iter()
        {
            if let Event::Start(_) = &e {
                if depth == 0 && raw[..range.start].ends_with("\n\n") {
                    self.restart = base + range.start;
                    self.keep = self.lines.len()
                }
                depth += 1
            }
            let style = *styles.last().unwrap();
            let inline = matches!(e, Event::Code(_));
            let e = if matches!(&e, Event::InlineHtml(t) if matches!(t.to_ascii_lowercase().as_str(), "<br>" | "<br/>" | "<br />"))
            {
                Event::HardBreak
            } else {
                e
            };
            match e {
                Event::Start(tag) => {
                    let mut next = style;
                    match tag {
                        Tag::Heading { level, .. } => {
                            let n = level as u8;
                            current.kind = Kind::Heading(n);
                            current.gap = !self.lines.is_empty();
                            next = style.bold().fg(CYAN).fg(match n {
                                1 => BRAND,
                                2 => TEXT,
                                3 => AMBER,
                                _ => SECOND,
                            })
                        }
                        Tag::Paragraph => {
                            current.gap = gap && lists.is_empty();
                            gap = false;
                        }
                        Tag::Emphasis => next = style.italic(),
                        Tag::Strong => next = style.bold(),
                        Tag::Strikethrough => next = style.crossed_out(),
                        Tag::Link { .. } => next = style.fg(CYAN).underlined(),
                        Tag::BlockQuote(_) => {
                            quote += 1;
                            next = style.fg(SECOND)
                        }
                        Tag::List(start) => {
                            flush(&mut current, &mut self.lines);
                            lists.push(start)
                        }
                        Tag::Item => {
                            let indent = "  ".repeat(lists.len().saturating_sub(1));
                            let label = if let Some(Some(n)) = lists.last_mut() {
                                let v = format!("{n}. ");
                                *n += 1;
                                v
                            } else {
                                "• ".into()
                            };
                            current.prefix = indent + &label;
                        }
                        Tag::CodeBlock(kind) => {
                            flush(&mut current, &mut self.lines);
                            let (lang, complete) = match kind {
                                CodeBlockKind::Indented => ("text".into(), true),
                                CodeBlockKind::Fenced(info) => {
                                    let block = &raw[range.clone()];
                                    let first = block.lines().next().unwrap_or("").trim_start();
                                    let fence: String = first
                                        .chars()
                                        .take_while(|c| *c == '`' || *c == '~')
                                        .collect();
                                    let closed = block.split_once('\n').is_some_and(|(_, tail)| {
                                        tail.lines().last().is_some_and(|l| {
                                            let end = l.trim().trim_start_matches(['>', ' ']);
                                            !fence.is_empty()
                                                && end.starts_with(&fence)
                                                && end.trim_start_matches(&fence[..1]).is_empty()
                                        })
                                    });
                                    (
                                        plain(info.split_whitespace().next().unwrap_or("text"))
                                            .to_ascii_lowercase(),
                                        closed,
                                    )
                                }
                            };
                            code = Some((lang, complete));
                        }
                        Tag::Table(cols) => {
                            current.table = Some(raw[range.clone()].to_owned());
                            table = Some(cols.len());
                            first_cell = true;
                        }
                        Tag::TableHead => {
                            col = 0;
                            next = style.bold().fg(CYAN)
                        }
                        Tag::TableRow => col = 0,
                        Tag::TableCell => {
                            current.kind = Kind::Cell {
                                cols: table.unwrap_or(1),
                                col,
                                first: std::mem::take(&mut first_cell),
                            };
                            col += 1;
                        }
                        _ => {}
                    }
                    styles.push(next)
                }
                Event::End(tag) => {
                    depth -= 1;
                    styles.pop();
                    match tag {
                        TagEnd::CodeBlock => {
                            let (lang, complete) = code.take().unwrap();
                            let mut header = Logical::new(
                                Kind::Header {
                                    lang: lang.clone(),
                                    source: std::mem::take(&mut source),
                                    complete,
                                },
                                Row::default(),
                            );
                            if let Kind::Header {
                                source,
                                complete: true,
                                ..
                            } = &header.kind
                                && matches!(lang.as_str(), "mermaid" | "orbit-diagram")
                            {
                                header.graph =
                                    crate::diagram::Graph::parse(&lang, source).map(|g| {
                                        let d = g.layout(None, false);
                                        (g, d)
                                    });
                            }
                            header.gap = !self.lines.is_empty();
                            self.lines.push(header);
                            let Kind::Header { source, .. } = &self.lines.last().unwrap().kind
                            else {
                                unreachable!()
                            };
                            let rows = source
                                .lines()
                                .map(|l| Logical::new(Kind::Code, highlight(l, &lang)))
                                .collect::<Vec<_>>();
                            self.lines.extend(rows);
                            gap = true;
                        }
                        TagEnd::Paragraph
                        | TagEnd::Item
                        | TagEnd::Heading(_)
                        | TagEnd::TableCell => {
                            flush(&mut current, &mut self.lines);
                            gap = true;
                        }
                        TagEnd::List(_) => {
                            lists.pop();
                        }
                        TagEnd::BlockQuote(_) => quote -= 1,

                        TagEnd::Table => table = None,
                        _ => {}
                    }
                }
                Event::Text(t) if code.is_some() => source.push_str(&t),
                Event::HardBreak | Event::SoftBreak => {
                    if table.is_some() {
                        current.push("\n", style)
                    } else {
                        flush(&mut current, &mut self.lines);
                        current.prefix = "│ ".repeat(quote) + &"  ".repeat(lists.len());
                    }
                }
                Event::Text(t) | Event::Html(t) | Event::InlineHtml(t) | Event::Code(t) => {
                    if quote > 0 && current.prefix.is_empty() {
                        current.prefix = "│ ".repeat(quote)
                    }
                    let t = plain(&t);
                    let style = if inline {
                        style.fg(INLINE).bg(CODE)
                    } else {
                        style
                    };
                    for (i, v) in t.split('\n').enumerate() {
                        if i > 0 {
                            flush(&mut current, &mut self.lines)
                        }
                        current.inline(v, style)
                    }
                }
                Event::TaskListMarker(on) => {
                    current.prefix.push_str(if on { "[x] " } else { "[ ] " })
                }
                Event::Rule => self.lines.push(Logical::new(Kind::Rule, Row::default())),
                _ => {}
            }
        }
        flush(&mut current, &mut self.lines)
    }
}

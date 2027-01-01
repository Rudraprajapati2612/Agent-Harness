use super::*;

#[derive(Clone)]
pub(super) enum Step {
    Message(usize),
    Annotation(String),
}

impl Graph {
    fn participant(&mut self, id: &str, alias: Option<&str>, kind: &str) -> Option<()> {
        if ID.find(id)?.as_str() != id || !safe(id) {
            return None;
        }
        let label = normalize_label(alias.unwrap_or(id))?.replace('\n', " ");
        if let Some(n) = self.nodes.iter_mut().find(|n| n.id == id) {
            if alias.is_some() {
                if n.label != id && n.label != label {
                    return None;
                }
                n.label = label;
                n.kind = kind.into();
            }
        } else {
            if self.nodes.len() >= 64 {
                return None;
            }
            self.nodes.push(Node {
                id: id.into(),
                label,
                kind: kind.into(),
                technology: String::new(),
                status: String::new(),
                sources: vec![],
                group: None,
            });
        }
        Some(())
    }

    pub(super) fn parse_sequence<'a>(lines: impl Iterator<Item = &'a str>) -> Option<Self> {
        static MESSAGE: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"^([\w-]+?)\s*(--?>>?|--?\))\s*[+-]?\s*([\w-]+)\s*:\s*(.+)$").unwrap()
        });
        let mut graph = Graph {
            version: 1,
            direction: String::new(),
            nodes: vec![],
            edges: vec![],
            groups: vec![],
            sequence: vec![],
        };
        let mut blocks = Vec::new();
        for t in lines {
            if graph.sequence.len() >= 192 {
                return None;
            }
            let (keyword, rest) = t.split_once(char::is_whitespace).unwrap_or((t, ""));
            match keyword {
                "participant" | "actor" => {
                    let (id, alias) = match rest.trim().split_once(char::is_whitespace) {
                        Some((id, tail)) => {
                            (id, Some(tail.trim_start().strip_prefix("as ")?.trim()))
                        }
                        None => (rest.trim(), None),
                    };
                    graph.participant(id, alias, keyword)?;
                    continue;
                }
                "autonumber" if rest.is_empty() => continue,
                "alt" | "loop" | "opt" | "par" | "critical" | "break" => blocks.push(keyword),
                "else" if blocks.last() == Some(&"alt") => (),
                "and" if blocks.last() == Some(&"par") => (),
                "option" if blocks.last() == Some(&"critical") => (),
                "end" if rest.is_empty() => {
                    blocks.pop()?;
                }
                "Note" | "note" if rest.contains(':') => (),
                "activate" | "deactivate" => graph.participant(rest.trim(), None, "participant")?,
                _ => {
                    let m = MESSAGE.captures(t)?;
                    graph.participant(&m[1], None, "participant")?;
                    graph.participant(&m[3], None, "participant")?;
                    if graph.edges.len() >= 96 {
                        return None;
                    }
                    graph.sequence.push(Step::Message(graph.edges.len()));
                    graph.edges.push(Edge {
                        from: m[1].into(),
                        to: m[3].into(),
                        label: normalize_label(&m[4])?.replace('\n', " "),
                        status: if m[2].starts_with("--") {
                            "dashed".into()
                        } else {
                            String::new()
                        },
                    });
                    continue;
                }
            }
            graph
                .sequence
                .push(Step::Annotation(normalize_label(t)?.replace('\n', " ")));
        }
        (blocks.is_empty() && !graph.edges.is_empty()).then_some(graph)
    }

    // Lifelines occupy the left columns. Keep the message text in its own
    // column so a long call never overwrites a participant or another arrow.
    pub fn sequence_layout(&self, width: usize, focus: Option<usize>, compact: bool) -> Drawing {
        let count = self.nodes.len();
        let mut rows = vec![];
        let lane = (width.saturating_sub(30) / count).min(if compact { 9 } else { 19 });
        if lane < 5 {
            for step in &self.sequence {
                let text = match step {
                    Step::Annotation(t) => t.clone(),
                    Step::Message(i) => {
                        let e = &self.edges[*i];
                        let arrow = if e.dashed() { "┄→" } else { "→" };
                        format!(
                            "{:02}  {} {arrow} {}  {}",
                            i + 1,
                            self.name(&e.from),
                            self.name(&e.to),
                            e.label
                        )
                    }
                };
                rows.extend(wrap(&text, width).into_iter().map(|t| line(t, SECOND)));
            }
            return Drawing {
                graph_height: rows.len(),
                rows,
                centers: vec![(0, 0); count],
                preview: Default::default(),
            };
        }
        let ids = compact || lane < 12;
        let labels: Vec<_> = self
            .nodes
            .iter()
            .map(|n| {
                let text = if ids { &n.id } else { &n.label };
                if text.width() > lane - 2
                    && let Some((name, detail)) = text.split_once(" (")
                {
                    return wrap(&format!("{name}\n({detail}"), lane - 2);
                }
                wrap(text, lane - 2)
            })
            .collect();
        let height = labels.iter().map(Vec::len).max().unwrap();
        let center = |i: usize| i * lane + lane / 2;
        for y in 0..height {
            let mut row = Row::default();
            for (i, label) in labels.iter().enumerate() {
                let text = label.get(y).map_or("", String::as_str).trim();
                let pad = lane - text.width();
                let left = lane / 2 - text.width() / 2;
                let color = if focus == Some(i) { OK } else { BRAND };
                row.push_span(
                    s(
                        format!("{}{text}{}", " ".repeat(left), " ".repeat(pad - left)),
                        color,
                    )
                    .bg(CODE),
                );
            }
            rows.push(row);
        }
        let span = count * lane;
        let mut lifelines = vec![' '; span];
        for i in 0..count {
            lifelines[center(i)] = '│';
        }
        let blank: String = lifelines.iter().collect();
        rows.push(line(&blank, MUTED));
        for step in &self.sequence {
            let (path, caption, color) = match step {
                Step::Annotation(t) => (lifelines.clone(), format!("    {t}"), AMBER),
                Step::Message(i) => {
                    let e = &self.edges[*i];
                    let (a, b) = (self.index(&e.from), self.index(&e.to));
                    let (x, y) = (center(a), center(b));
                    let mut path = lifelines.clone();
                    let color = if focus.is_some_and(|j| j != a && j != b) {
                        MUTED
                    } else if e.dashed() {
                        SECOND
                    } else {
                        CYAN
                    };
                    let stroke = if e.dashed() { '┄' } else { '─' };
                    if x == y {
                        path[x] = '├';
                        path[x + 1] = stroke;
                        path[x + 2] = '┐';
                        rows.push(line(path.iter().collect::<String>(), color));
                        path[x] = '│';
                        path[x + 1] = '◀';
                        path[x + 2] = '┘';
                    } else {
                        path[x] = if x < y { '├' } else { '┤' };
                        for p in &mut path[x.min(y) + 1..x.max(y)] {
                            *p = if *p == '│' { '┼' } else { stroke };
                        }
                        if x < y {
                            path[y - 1] = '▶';
                        } else {
                            path[y + 1] = '◀';
                        }
                    }
                    (path, format!("{:02}  {}", i + 1, e.label), color)
                }
            };
            for (i, t) in wrap(&caption, width - span - 6).into_iter().enumerate() {
                let mut row = if i == 0 {
                    line(path.iter().collect::<String>(), color)
                } else {
                    line(&blank, MUTED)
                };
                row.push_span(s(
                    format!("{}{t}", if i == 0 { "  " } else { "      " }),
                    if color == CYAN { TEXT } else { color },
                ));
                rows.push(row);
            }
        }
        let graph_height = rows.len();
        if ids {
            rows.extend(
                self.nodes
                    .iter()
                    .filter(|n| n.label != n.id)
                    .map(component_key),
            );
        }
        Drawing {
            graph_height,
            rows,
            centers: (0..count).map(|i| (center(i), 0)).collect(),
            preview: Default::default(),
        }
    }
}

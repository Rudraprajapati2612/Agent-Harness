use crate::{app::*, art, conversation::wrap, protocol::*, theme::*};
use ratatui::{prelude::*, widgets::Paragraph};
use std::time::Instant;
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

fn clip(t: &str, w: usize) -> String {
    let mut x = 0;
    t.graphemes(true)
        .take_while(|g| {
            x += g.width();
            x <= w
        })
        .collect()
}
fn num(n: Option<u64>) -> String {
    n.map_or("—".into(), |v| v.to_string())
}
pub fn short(n: Option<u64>) -> String {
    match n {
        Some(v) if v >= 1000 => format!("{:.1}k", v as f64 / 1000.),
        _ => num(n),
    }
}
fn cost(v: Option<f64>) -> String {
    v.map_or("N/A".into(), |v| format!("${v:.3}"))
}
fn pct(n: Option<u64>, d: Option<u64>) -> Option<u64> {
    Some((n? as f64 * 100. / d.filter(|v| *v > 0)? as f64).round() as u64)
}
fn status(a: &App, w: usize) -> Row {
    let u = &a.usage;
    let p = pct(u.used, u.capacity);
    let mut r = Row::default();
    if w >= 58 {
        r.push_span(s(
            if w >= 76 {
                format!("In {}  Out {}  Cost ", short(u.input), short(u.output))
            } else {
                format!("{}↓ {}↑ ", short(u.input), short(u.output))
            },
            MUTED,
        ))
    }
    r.push_span(s(cost(u.cost), AMBER));
    if let Some((size, allowance)) = u.rejected {
        r.push_span(s(format!("  rejected {size}/{allowance}"), FAIL));
    } else {
        r.push_span(s(
            if let Some(v) = p
                && w >= 90
            {
                let n = (v.min(100) as usize + 5) / 10;
                format!("  ctx {}{} {v}%", "█".repeat(n), "░".repeat(10 - n))
            } else {
                format!("  ctx {}%", num(p))
            },
            match p {
                Some(95..) => FAIL,
                Some(80..) => BRAND,
                Some(60..) => WARN,
                _ => CYAN,
            },
        ));
    }
    let mut l = Line::from(s(format!("◎ {}  ", a.mode.to_uppercase()), BRAND).bold());
    let free = w.saturating_sub(l.width() + r.width() + 1);
    let model = if w < 96 || !a.welcome() {
        a.model.strip_prefix("Claude ").unwrap_or(&a.model)
    } else {
        &a.model
    };
    l.push_span(s(clip(model, free), TEXT));
    l.push_span(s(
        clip(
            &format!("  {}", a.branch),
            w.saturating_sub(l.width() + r.width() + 1),
        ),
        MUTED,
    ));
    pair(l, r, w).bg(SURFACE)
}
fn sessions(a: &App, w: usize, n: usize) -> Vec<Row> {
    let mut rows = vec![pair(
        line("Recent sessions", SECOND).bold(),
        line("↑/↓ · Enter · Ctrl+R", MUTED),
        w,
    )];
    if a.sessions.is_empty() {
        rows.push(line("  No previous sessions", MUTED))
    }
    let start = (a.recent + 1).saturating_sub(n);
    for (i, m) in a.sessions.iter().enumerate().skip(start).take(n) {
        let on = i == a.recent;
        let title = clip(&clean(&m.title), w.saturating_sub(4 + m.age.width()));
        let l = Line::from(vec![
            s(if on { " ▸ " } else { "   " }, BRAND),
            s(title, if on { TEXT } else { SECOND }),
        ]);
        rows.push(
            pair(l, line(format!("{} ", clean(&m.age)), MUTED), w).bg(if on { SELECT } else { BG }),
        )
    }
    rows
}
fn welcome_rows(a: &App, w: usize, h: usize, t: f64) -> Vec<Row> {
    let mut rows = if h >= 13 && w >= 45 {
        art::logo(w < 94 || h < 19, t)
    } else {
        vec![line("◎ ORBIT v0.1.0", BRAND)]
    };
    rows.push(rule(w));
    let left = if w >= 94 { w * 43 / 100 } else { w };
    let right = sessions(a, w - left, 3);
    for (i, (name, value, color)) in [
        ("Workspace", &a.workspace, PATH),
        ("Branch", &a.branch, TEXT),
        ("Model", &a.model, SECOND),
        ("Mode", &a.mode, BRAND),
    ]
    .iter()
    .enumerate()
    {
        let mut row = Line::from(vec![
            s(format!("{name:<12}"), MUTED),
            s(clip(value, left.saturating_sub(14)), *color),
        ]);
        if i == 1 {
            if a.changes.0 > 0 {
                row.push_span(s(format!(" +{}", a.changes.0), OK))
            }
            if a.changes.1 > 0 {
                row.push_span(s(format!(" ~{}", a.changes.1), WARN))
            }
        }
        if w > left
            && row.width() <= left
            && let Some(other) = right.get(i)
        {
            row.push_span(" ".repeat(left - row.width()));
            let bg = other.style.bg.unwrap_or(BG);
            for part in other.spans.clone() {
                row.push_span(part.bg(bg))
            }
        }
        rows.push(row)
    }
    rows.push(rule(w));
    if w < 94 && h >= 17 {
        rows.extend(sessions(a, w, 2));
        rows.push(rule(w));
    }
    if h > 20 {
        rows.push(Row::default())
    }
    rows.push(if w >= 94 {
        Line::from(vec![
            s("/resume ", AMBER),
            s("Resume previous session   ", MUTED),
            s("/stats ", AMBER),
            s("View efficiency analytics   ", MUTED),
            s("/help ", AMBER),
            s("Keyboard shortcuts", MUTED),
        ])
    } else {
        line(
            "/resume Sessions   /stats Analytics   /help Shortcuts",
            AMBER,
        )
    });
    rows
}
fn stats(u: &Usage, w: usize) -> Vec<Row> {
    let p = pct(u.used, u.capacity);
    let mut rows = vec![pair(
        line("EFFICIENCY ANALYTICS", BRAND).bold(),
        line("Esc Return", MUTED),
        w,
    )];
    if w >= 92 {
        rows.push(rule(w))
    }
    let bar = p.map_or("—".into(), |v| {
        let n = v.min(100) as usize / 5;
        format!("{}{} {v}%", "█".repeat(n), "░".repeat(20 - n))
    });
    let mut groups = vec![
        vec![
            ("TOKEN USAGE", String::new()),
            ("Input tokens", num(u.input)),
            ("Output tokens", num(u.output)),
            ("Cache reads", num(u.cached)),
            ("Cache writes", num(u.cache_write)),
            (
                "Uncached input",
                num(u
                    .input
                    .zip(u.cached)
                    .zip(u.cache_write)
                    .map(|((input, read), write)| {
                        input.saturating_sub(read).saturating_sub(write)
                    })),
            ),
        ],
        vec![
            ("PERFORMANCE", String::new()),
            ("LLM requests", u.requests.to_string()),
            ("Tool executions", u.tools.to_string()),
            ("Total execution time", format!("{:.2}s", u.seconds)),
            (
                "First token",
                u.ttft.map_or("—".into(), |t| format!("{t:.2}s")),
            ),
        ],
        vec![
            ("CONTEXT", String::new()),
            ("Context budget", num(u.capacity)),
            ("Last context used", num(u.used)),
            ("Last utilization", bar),
            ("Peak context used", num(u.peak)),
            (
                "Peak utilization",
                pct(u.peak, u.capacity).map_or("—".into(), |v| format!("{v}%")),
            ),
            ("Context resets", num(u.resets)),
        ],
        vec![
            ("COST", String::new()),
            ("Estimated session cost", cost(u.cost)),
            (
                "Cache hit ratio",
                format!("{}%", num(pct(u.cached, u.input))),
            ),
            ("Budget", cost(u.budget)),
        ],
        vec![
            ("TESTS", String::new()),
            (
                "Passed / failed / skipped",
                format!("{} / {} / {}", num(u.passed), num(u.failed), num(u.skipped)),
            ),
        ],
    ];
    // Keep the session summary on one screen in an 80x24 terminal.
    if (60..92).contains(&w) {
        groups[0].splice(
            3..5,
            [(
                "Cache reads / writes",
                format!("{} / {}", num(u.cached), num(u.cache_write)),
            )],
        );
        groups[1].splice(
            1..3,
            [(
                "LLM requests / tool executions",
                format!("{} / {}", u.requests, u.tools),
            )],
        );
        groups[2].splice(
            4..6,
            [(
                "Peak context used",
                format!("{} ({}%)", num(u.peak), num(pct(u.peak, u.capacity))),
            )],
        );
        groups[2].splice(
            1..3,
            [(
                "Last context used / budget",
                format!("{} / {}", num(u.used), num(u.capacity)),
            )],
        );
    }
    if let Some(reset) = &u.last_reset {
        groups.push(vec![
            ("LAST RECOVERY", String::new()),
            ("Trigger", reset.reason.replace('_', " ")),
            ("Exchanges retained", reset.pairs.to_string()),
            ("History kept (est.)", reset.retained_tokens.to_string()),
            ("History removed (est.)", reset.removed_tokens.to_string()),
        ]);
    }
    if let Some((size, allowance)) = u.rejected {
        groups[2].push(("Rejected input", format!("{size} / {allowance}")));
    }
    let cols = if w >= 92 { 2 } else { 1 };
    for chunk in groups.chunks(cols) {
        for i in 0..chunk.iter().map(Vec::len).max().unwrap_or(0) {
            let mut l = Row::default();
            for g in chunk {
                if let Some((label, value)) = g.get(i) {
                    let col = pair(
                        line(*label, if i == 0 { TEXT } else { MUTED }),
                        line(value, CYAN),
                        w / cols - 2,
                    );
                    l.spans.extend(col.spans);
                    l.push_span("  ")
                } else {
                    l.push_span(" ".repeat(w / cols));
                }
            }
            rows.push(l)
        }
        if cols == 2 {
            rows.push(Row::default())
        }
    }

    rows
}
fn permission(p: &Permission, workspace: &str, w: usize) -> Vec<Row> {
    let mut rows = vec![
        line("Permission required", WARN).bold(),
        line("Orbit wants to execute:", SECOND),
    ];
    for (i, v) in wrap(&p.command, w - 6).into_iter().enumerate() {
        rows.push(
            Line::from(vec![
                s(if i == 0 { " $ " } else { "   " }, BRAND),
                s(v, TEXT),
            ])
            .bg(BG),
        )
    }
    rows.push(line("Working directory:", MUTED));
    rows.extend(wrap(workspace, w - 3).into_iter().map(|s| line(s, CYAN)));
    rows.push(line("Purpose:", MUTED));
    rows.extend(
        wrap(
            if p.explain {
                &p.explanation
            } else {
                &p.purpose
            },
            w - 3,
        )
        .into_iter()
        .map(|s| line(s, TEXT)),
    );
    rows.push(Row::default());
    for (i, label) in [
        "Allow once",
        "Allow this exact command for this session",
        "Deny",
        "Explain command",
    ]
    .iter()
    .enumerate()
    {
        let on = p.choice == i;
        rows.push(
            Line::from(vec![
                s(if on { " ▸ " } else { "   " }, BRAND),
                s(
                    format!("{}. {label}", i + 1),
                    if on { TEXT } else { SECOND },
                ),
            ])
            .bg(if on { SELECT } else { SURFACE }),
        )
    }
    rows.push(Row::default());
    rows.push(line("Up/Down Navigate · Enter Confirm · Esc Deny", MUTED));
    for l in &mut rows {
        let bg = l.style.bg.unwrap_or(SURFACE);
        l.spans.insert(0, s("│ ", WARN).bg(SURFACE));
        l.style = l.style.bg(bg)
    }
    rows
}
fn prompt(a: &App, w: usize, h: usize) -> (Vec<Row>, usize, usize) {
    let layout = a.edit.layout(w - 4);
    let count = layout.starts.len().min(6).min(h.saturating_sub(8).max(1));
    let start = layout
        .y
        .saturating_sub(count / 2)
        .min(layout.starts.len() - count);
    let mut rows = vec![line("─".repeat(w), if a.busy() { BORDER } else { PROMPT })];
    for i in start..start + count {
        let value = &a.edit.text[layout.starts[i]
            ..layout
                .starts
                .get(i + 1)
                .copied()
                .unwrap_or(a.edit.text.len())];
        let l = if a.edit.text.is_empty() {
            s(
                if a.busy() {
                    "Agent is executing tools… (queue next instruction or Esc to interrupt)"
                } else {
                    "What are we building today?"
                },
                SECOND,
            )
        } else {
            s(value.trim_end_matches('\n').replace('\t', "    "), TEXT)
        };
        rows.push(
            Line::from(vec![
                s(
                    if i == start { " ❯ " } else { "   " },
                    if a.busy() { MUTED } else { BRAND },
                ),
                l,
            ])
            .bg(SURFACE),
        )
    }
    rows.push(if layout.starts.len() > count {
        let label = format!(
            " {}–{} / {} ",
            start + 1,
            start + count,
            layout.starts.len()
        );
        pair(rule(w.saturating_sub(label.width())), line(label, MUTED), w)
    } else {
        rule(w)
    });
    rows.push(if let Some((msg, _)) = &a.flash {
        line(msg, if msg.starts_with("✓") { OK } else { WARN }).bold()
    } else if a.chat.selection.is_some() {
        line("Ctrl+C / Alt+Y Copy · Esc Clear selection", SECOND)
    } else if a.find.is_some() {
        line("Enter Next · Shift+Enter Previous · Esc Close", SECOND)
    } else if a.chat.focus.is_some() {
        line(
            "↑↓ Navigate · Space Toggle · Alt+Y Copy code · Esc Prompt",
            SECOND,
        )
    } else if !a.banner.is_empty() {
        line(&a.banner, WARN)
    } else if a.busy() {
        line(
            format!("Enter Queue ({}) · Esc Interrupt", a.queue.len()),
            MUTED,
        )
    } else if a.chat.mode == crate::conversation::Mode::Focus {
        line("Enter Submit · ? Help", MUTED)
    } else {
        line(
            "Enter Submit · Alt+Enter New line · @ Files · / Commands · ? Help",
            SECOND,
        )
    });
    (rows, layout.x + 3, layout.y - start + 1)
}

pub fn draw(f: &mut Frame, a: &mut App, time: f64) {
    let area = f.area();
    let (w, h) = (area.width.saturating_sub(4) as usize, area.height as usize);
    f.buffer_mut()
        .set_style(area, Style::default().bg(BG).fg(TEXT));
    if w < 32 || h < 10 {
        if let Some(p) = &mut a.permission {
            p.visible = None;
        }
        f.render_widget(Paragraph::new("Resize terminal · Ctrl+D exits"), area);
        return;
    }
    a.width = w - 4;
    let paint = |f: &mut Frame, y: usize, l: Row| {
        if y < h {
            let bg = l.style.bg.unwrap_or(BG);
            f.render_widget(
                Paragraph::new(l).bg(bg),
                Rect::new(2, y as u16, w as u16, 1),
            )
        }
    };
    f.buffer_mut().set_style(
        Rect::new(0, (h - 1) as u16, area.width, 1),
        Style::default().bg(SURFACE),
    );
    paint(f, h - 1, status(a, w));
    let main = a.view == View::Main || a.permission.is_some();
    let welcome = main && a.welcome() && a.permission.is_none();
    let y = if welcome {
        0
    } else {
        let path = clip(&a.workspace, w.saturating_sub(20 + a.branch.width()));
        paint(
            f,
            0,
            pair(
                Line::from(vec![s("◎ ORBIT ", BRAND).bold(), s("v0.1.0", MUTED)]),
                Line::from(vec![s(path, CYAN), s(format!("  {}", a.branch), MUTED)]),
                w,
            ),
        );
        paint(f, 1, rule(w));
        2
    };
    let mut end = h - 1;
    if main && a.permission.is_none() {
        let (rows, x, cy) = prompt(a, w, h);
        end -= rows.len();
        for (i, row) in rows.into_iter().enumerate() {
            paint(f, end + i, row)
        }
        if let Some(q) = &a.chat.query {
            let info = format!(
                " {}/{} ",
                if a.chat.hits.is_empty() {
                    0
                } else {
                    a.chat.active_hit + 1
                },
                a.chat.hits.len()
            );
            let label = clip(&format!("Find  {q}"), w.saturating_sub(info.width() + 1));
            f.set_cursor_position(((label.width() + 2) as u16, end as u16));
            paint(
                f,
                end,
                pair(line(label, TEXT), line(info, CYAN), w).bg(SELECT),
            );
        } else if a.chat.focus.is_none() && a.preview.is_none() {
            f.set_cursor_position(((x + 2) as u16, (cy + end) as u16));
        }
        let n = a.menu.len().min(7).min(end.saturating_sub(y));
        a.menu_height = n;
        let start = (a.selected + 1).saturating_sub(n);
        end -= n;
        for (i, (name, d)) in a.menu.iter().skip(start).take(n).enumerate() {
            let on = i + start == a.selected;
            paint(
                f,
                end + i,
                Line::from(vec![
                    s(if on { " ▸ " } else { "   " }, BRAND),
                    s(name, TEXT),
                    s(format!("   {d}"), MUTED),
                ])
                .bg(if on { SELECT } else { SURFACE }),
            )
        }
    }
    let room = end.saturating_sub(y);
    a.page = room.saturating_sub(2).max(1);
    let spinner = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"][(time * 11.) as usize % 10];
    let rows = if let Some(p) = &mut a.permission {
        let mut panel = permission(p, &a.workspace, w);
        if panel.len() > room {
            // Keep the four choices and shortcuts visible. Approval requires
            // reaching the end of the details, even after a resize.
            let footer = panel.split_off(panel.len() - 6);
            let height = room - footer.len();
            a.page = height.saturating_sub(2).max(1);
            a.permission_scroll.layout(panel.len(), height);
            let start = a.permission_scroll.offset;
            if start < a.permission_scroll.limit {
                p.visible = None;
            } else {
                p.visible.get_or_insert_with(Instant::now);
            }
            let mut rows: Vec<_> = panel.into_iter().skip(start).take(height).collect();
            rows.extend(footer);
            if p.visible.is_none() {
                rows[room - 1] = line("PgDn Review more · Esc Deny", WARN);
            }
            rows
        } else {
            a.permission_scroll = ViewScroll::default();
            p.visible.get_or_insert_with(Instant::now);
            let mut rows = a.chat.rows(
                w,
                room - panel.len() - usize::from(room > panel.len()),
                spinner,
            );
            if room > panel.len() {
                rows.push(Row::default())
            }
            rows.extend(panel);
            rows
        }
    } else {
        match a.view {
            View::Main if a.preview.is_some() => {
                let p = a.preview.as_ref().unwrap();
                let mut r = vec![line(
                    "References · Enter Preview · Alt+Y Copy path · Esc Return",
                    SECOND,
                )];
                if p.rows.is_empty() {
                    for (i, (path, n)) in p
                        .choices
                        .iter()
                        .enumerate()
                        .skip((p.index + 2).saturating_sub(room))
                        .take(room.saturating_sub(1))
                    {
                        let row = line(format!("  {path}:{n}"), CYAN);
                        r.push(if i == p.index { row.bg(SELECT) } else { row })
                    }
                } else {
                    r.push(line(&p.choices[p.index].0, CYAN));
                    r.extend(
                        p.rows
                            .iter()
                            .skip(p.top)
                            .take(room.saturating_sub(2))
                            .cloned(),
                    )
                }
                r
            }
            View::Main if welcome => welcome_rows(a, w, room, time),
            View::Main => {
                let height = room.saturating_sub(if a.busy() { 2 } else { 0 });
                a.page = height.saturating_sub(2).max(1);
                let mut r = a.chat.rows(w, height, spinner);
                let scroll = &a.chat.scroll;
                if scroll.offset < scroll.max_offset() && a.menu.is_empty() && a.find.is_none() {
                    // Use the existing prompt divider, never a conversation row.
                    let mut hint = line(
                        if scroll.unread {
                            "  ↓ New output"
                        } else {
                            "  ↓ More below"
                        },
                        CYAN,
                    );
                    hint.push_span(s(
                        format!(
                            " · {} lines below · {}% read · Ctrl+End Latest ",
                            scroll.max_offset() - scroll.offset,
                            (scroll.offset + height) * 100 / scroll.content
                        ),
                        MUTED,
                    ));
                    hint.push_span(s("─".repeat(w.saturating_sub(hint.width())), PROMPT));
                    paint(f, end, hint);
                }
                if !a.hide_scrollbar && height > 0 && scroll.max_offset() > 0 {
                    // The existing right margin keeps the text width constant.
                    let thumb = (height * height / scroll.content).max(1);
                    let travel = height - thumb;
                    let start = (travel as u128 * scroll.offset as u128
                        / scroll.max_offset() as u128) as usize;
                    for i in 0..height {
                        let on = (start..start + thumb).contains(&i);
                        f.buffer_mut()[(area.width - 1, (y + i) as u16)]
                            .set_symbol(if on { "┃" } else { "│" })
                            .set_fg(if on { CYAN } else { BORDER });
                    }
                }
                if a.busy() {
                    let tool = a.chat.active();
                    let label = if a.execution == Execution::Cancelling {
                        "Cancelling"
                    } else {
                        match tool.map(|t| t.op.as_str()) {
                            Some("Run") if tool.is_some_and(|t| t.target.contains("test")) => {
                                "Running tests"
                            }
                            Some("Run") => "Running command",
                            Some("Read" | "Read local") => "Reading files",
                            Some("Search web") => "Searching web",
                            Some("Fetch URL") => "Fetching URL",
                            Some("Read remote") => "Reading remote content",
                            Some("Search" | "Search code") => "Searching",
                            Some("Edit") => "Editing files",
                            Some("Create") => "Creating files",
                            Some(_) => "Exploring repository",
                            None => "Thinking",
                        }
                    };
                    let secs = tool
                        .map(|t| t.since)
                        .or(a.started)
                        .map_or(0., |t| t.elapsed().as_secs_f64());
                    r.push(Row::default());
                    r.push(
                        pair(
                            Line::from(vec![
                                s(format!("│ {spinner} "), ACTIVE),
                                s(format!("{label}... "), TEXT),
                                s(format!("{secs:.1}s"), MUTED),
                            ]),
                            line("Esc to interrupt ", MUTED),
                            w,
                        )
                        .bg(SURFACE),
                    )
                }
                r
            }
            View::Stats => stats(&a.usage, w),
            View::History => sessions(a, w, room - 1),
            View::Memory => {
                let mut r = vec![line("SESSION NOTES · Esc Return", BRAND)];
                if a.notes.is_empty() {
                    r.push(line("No session notes", MUTED))
                }
                for n in &a.notes {
                    r.extend(wrap(n, w).into_iter().map(|t| line(t, SECOND)))
                }
                r
            }
            View::Help => [
                "KEYBOARD SHORTCUTS",
                "Enter Submit or queue · Alt+Enter / Ctrl+J New line",
                "Ctrl+A/E Line start/end · Ctrl+W Delete word · Ctrl+U Clear to start",
                "↑/↓ Move or history · Tab Expand tools · PgUp/PgDn Scroll",
                "Ctrl+↑/↓ or F7/F8 One row · Ctrl+Home/End or F9/F10 First/latest",
                "F6 or /mouse Toggle wheel scrolling and native selection",
                "Ctrl+R Sessions · Ctrl+G Diff · @ Files · ! Shell · / Commands",
                "Esc Back or interrupt · Ctrl+D / Ctrl+C Exit",
                "Drag Select · Double click Word · Triple click Line · Esc Clear",
                "Ctrl+C Copy selection · Alt+Y Selection, focused code, patch or response",
                "Shift+Insert Paste · Ctrl+Shift+C/V Native terminal copy/paste",
                "Ctrl+F or /find Search · Enter Next · Shift+Enter Previous · Esc Return",
                "F2 Document · ↑↓ Sections/code · Space Toggle · Esc Prompt",
                "F4 Toggle code line numbers · Click a code header to fold",
                "←/→ Collapse/expand · Shift+←/→ All · Alt+→ Next heading",
                "Alt+↑/↓ Previous/next user prompt · Alt+Home Response start",
                "F3 Visible files · ↑↓ Choose · Enter Preview · Alt+Y Path · Esc Return",
                "/copy [markdown | code [N] | selection | all | command | error | diff]",
                "/view compact | normal | focus | verbose · /width auto | full | N",
                "Shift+Tab Mode · Ctrl+R Resume · ? Help · /mouse Native selection",
            ]
            .into_iter()
            .map(|s| line(s, SECOND))
            .collect(),
            View::Diff => a.diff.rows(w, room),
        }
    };
    if a.view == View::Diff
        && !main
        && let Some((text, _)) = &a.flash
    {
        paint(
            f,
            h - 1,
            line(text, if text.starts_with("✓") { OK } else { WARN }).bold(),
        );
    }
    let scroll = match a.view {
        View::Stats => Some(&mut a.stats_scroll),
        View::Help => Some(&mut a.help_scroll),
        View::Memory => Some(&mut a.notes_scroll),
        View::Diff if !main => {
            a.page = room.saturating_sub(4).max(1);
            None
        }
        _ => None,
    };
    let start = scroll.filter(|_| !main).map_or(0, |scroll| {
        scroll.layout(rows.len(), room);
        scroll.offset
    });
    for (i, row) in rows.into_iter().skip(start).take(room).enumerate() {
        paint(f, i + y, row)
    }
}

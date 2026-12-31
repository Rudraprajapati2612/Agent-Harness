use crate::clipboard::{Action, Copies};
use crate::{conversation::Conversation, diff::Diff, editor::Editor, protocol::*, theme::*};
use crate::{interaction::*, layout::Selection};
use crossterm::event::{KeyCode::*, KeyEvent, KeyModifiers as M, MouseEventKind};
use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

#[derive(Default, PartialEq, Debug)]
pub enum View {
    #[default]
    Main,
    Diff,
    Stats,
    Help,
    History,
    Memory,
}
#[derive(Default, PartialEq, Debug)]
pub enum Execution {
    #[default]
    Idle,
    Working,
    Cancelling,
    Offline,
}
pub struct Permission {
    pub token: String,
    pub command: String,
    pub purpose: String,
    pub explanation: String,
    pub choice: usize,
    pub explain: bool,
    pub visible: Option<Instant>,
    pub sent: bool,
}
pub const COMMANDS: [(&str, &str); 38] = [
    ("/editor", "Expand draft · F4"),
    ("/outline", "Response headings · F11"),
    ("/diagram", "Explore architecture"),
    ("/diagram copy", "Copy latest diagram"),
    ("/diagram source", "Latest diagram source"),
    ("/diagram export", "Export latest diagram"),
    (
        "/diagram export mermaid",
        "Convert latest JSON graph to Mermaid",
    ),
    ("/table", "Focus latest table"),
    ("/help", "Keyboard shortcuts"),
    ("/model", "Show selected model"),
    ("/mode", "Change execution mode"),
    ("/context", "Inspect context usage"),
    ("/compact", "Automatic only"),
    ("/cost", "Session expenditure"),
    ("/trace", "Inspect request telemetry"),
    ("/stats", "View efficiency analytics"),
    ("/memory", "Session notes"),
    ("/diff", "Review file changes"),
    ("/resume", "Resume previous session"),
    ("/clear", "Clear visible conversation"),
    ("/copy", "Latest response as plain text"),
    ("/continue", "Draft follow-up · sending uses tokens"),
    ("/copy markdown", "Original Markdown including tables"),
    ("/copy code", "Last complete code block"),
    ("/copy code 2", "Numbered block · change 2 to any index"),
    ("/copy error", "Last error"),
    ("/copy command", "Last executed shell command"),
    ("/copy diff", "Current unified patch"),
    ("/copy selection", "Selected text"),
    ("/copy all", "Visible transcript"),
    ("/find", "Search conversation · Ctrl+F"),
    ("/view compact", "Reduce spacing and tool detail"),
    ("/view normal", "Balanced reading width"),
    ("/view focus", "Narrow prose and minimal hints"),
    ("/view verbose", "Expand tool details"),
    ("/mouse", "Toggle mouse capture · F6"),
    ("/width auto", "Prose width · auto, full or columns"),
    ("/exit", "Exit Orbit"),
];

#[derive(Default)]
pub struct ViewScroll {
    pub offset: usize,
    pub limit: usize,
}
impl ViewScroll {
    pub fn layout(&mut self, len: usize, height: usize) {
        self.limit = len.saturating_sub(height);
        self.offset = self.offset.min(self.limit)
    }
    fn move_by(&mut self, delta: isize) {
        self.offset = self.offset.saturating_add_signed(delta).min(self.limit);
    }
}
pub struct Mouse {
    pub capture: bool,
    pub speed: isize,
}
impl Default for Mouse {
    fn default() -> Self {
        Self {
            capture: true,
            speed: 3,
        }
    }
}

#[derive(Default)]
pub struct App {
    pub outcome: String,
    pub coverage: Vec<(String, String)>,
    pub external: Option<std::path::PathBuf>,
    pub panel: Option<crate::panels::Panel>,
    pub flash: Option<(String, Instant)>,
    pub drag_edge: Option<(isize, usize)>,
    pub drag: Option<Selection>,
    pub click: Option<(Instant, Selection, u8)>,
    pub find: Option<Find>,
    pub preview: Option<Preview>,
    pub preferences: Option<std::path::PathBuf>,
    pub baseline: Usage,
    pub mouse: Mouse,
    pub hide_scrollbar: bool,
    pub analytics: crate::analytics::Analytics,
    pub stats_scroll: ViewScroll,
    pub help_scroll: ViewScroll,
    pub notes_scroll: ViewScroll,
    pub permission_scroll: ViewScroll,
    pub conversation_area: ratatui::layout::Rect,
    pub menu_height: usize,
    pub copies: Copies,
    pub clipboard: Option<Action>,
    pub view: View,
    pub execution: Execution,
    pub permission: Option<Permission>,
    pub chat: Conversation,
    pub diff: Diff,
    pub edit: Editor,
    pub usage: Usage,
    pub notes: Vec<String>,
    pub sessions: Vec<Session>,
    pub recent: usize,
    pub picking_recent: bool,
    pub workspace: String,
    pub branch: String,
    pub changes: (usize, usize),
    pub model: String,
    pub mode: String,
    pub session: String,
    pub files: Vec<String>,
    pub menu: Vec<(String, String)>,
    pub selected: usize,
    pub mention: Option<usize>,
    pub request: u64,
    pub queue: VecDeque<String>,
    pub outgoing: Vec<Command>,
    pub quit: bool,
    pub started: Option<Instant>,
    pub phase: Option<(String, Instant)>,
    pub banner: String,
    pub page: usize,
    pub width: usize,
    pub demo: bool,
}
impl App {
    pub fn busy(&self) -> bool {
        matches!(self.execution, Execution::Working | Execution::Cancelling)
    }
    pub fn welcome(&self) -> bool {
        self.request == 0 && self.started.is_none()
    }
    pub fn offline(&mut self, msg: &str) {
        self.execution = Execution::Offline;
        self.permission = None;
        self.queue.clear();
        self.chat.finish();
        self.copies.error = msg.into();
        self.banner = msg.into();
        self.view = View::Main;
    }
    fn submit(&mut self, text: String) {
        if self.execution == Execution::Offline {
            self.banner =
                "Harness offline. Restart Orbit after checking Bun and dependencies.".into();
            return;
        }
        if self.busy() {
            self.queue.push_back(text);
            return;
        }
        self.outcome.clear();
        self.coverage.clear();
        self.baseline = self.usage.clone();
        self.copies.start(&text);
        self.request += 1;
        self.started = Some(Instant::now());
        self.phase = None;
        self.execution = Execution::Working;
        self.chat.user(text.clone());
        self.outgoing.push(Command::Submit {
            id: self.request,
            text,
        })
    }
    pub fn event(&mut self, p: Packet) {
        if p.v != 1 {
            self.offline("Incompatible Orbit protocol. Update the harness.");
            return;
        }
        if let Some(id) = p.id
            && (id != self.request || !self.busy())
        {
            return;
        }
        match p.event {
            Event::Diagnostics { .. } => {}
            Event::Metric { metric } => {
                if metric.stop == "tool_use" {
                    self.chat.progress(&metric.message)
                }
                if metric.before.is_some() {
                    self.notify("✓ Context checkpoint prepared")
                } else if let Some(n @ 1..) = metric.compacted {
                    self.notify(&format!("✓ Compacted {n} exchanges"))
                }
                self.analytics.push(*metric)
            }
            Event::Outcome { status, coverage } => {
                self.outcome = status;
                self.coverage = coverage
            }
            Event::Phase { label } => {
                let label = clean(&label);
                let start = self
                    .phase
                    .as_ref()
                    .filter(|(old, _)| old.split(" · ").next() == label.split(" · ").next())
                    .map_or_else(Instant::now, |(_, t)| *t);
                self.phase = Some((label, start));
            }
            Event::Ready {
                model,
                mode,
                sessions,
                session,
            } => {
                self.model = clean(&model);
                self.mode = clean(&mode);
                self.sessions = sessions;
                self.session = session;
                self.recent = 0
            }
            Event::History { messages } => {
                self.analytics = Default::default();
                self.copies = Copies::default();
                self.chat.reset();
                self.panel = None;
                self.find = None;
                self.preview = None;
                self.drag = None;
                self.click = None;
                self.started = Some(Instant::now());
                for (i, m) in messages.into_iter().enumerate() {
                    if m.user {
                        self.chat.user(m.text)
                    } else {
                        self.copies.completed(&m.text);
                        self.chat.delta(i.to_string(), m.text);
                        if let Some(r) = m.reason {
                            self.chat.notice(
                                if r == "max_tokens" {
                                    "◐ Partial · Output limit reached"
                                } else {
                                    "◐ Partial · Context limit reached"
                                }
                                .into(),
                                WARN,
                            )
                        }
                    }
                }
                self.view = View::Main;
                self.diff = Diff::default();
            }
            Event::Usage { usage } => self.usage = usage,
            Event::Memory { notes } => self.notes = notes.into_iter().map(|v| clean(&v)).collect(),
            Event::Diff { files } => self.diff.load(files),
            Event::Delta { message, text } => {
                self.copies.delta(&message, &text);
                self.chat.append(message, text, self.copies.shell)
            }
            Event::Tool { call, op, target } => self.chat.tool(call, op, target),
            Event::Result { call, ok, detail } => {
                if !ok {
                    self.copies.error = plain(&detail)
                }
                if let Some(cmd) = self.chat.result(&call, ok, detail) {
                    self.copies.command = cmd
                }
            }
            Event::Permission {
                permission,
                command,
                purpose,
                explanation,
            } if self.execution == Execution::Working && p.id.is_some() => {
                if self.permission.is_some() || command != clean(&command) {
                    self.cancel();
                    return;
                }
                self.drag = None;
                self.drag_edge = None;
                self.permission_scroll = ViewScroll::default();
                self.permission = Some(Permission {
                    token: permission,
                    command: clean(&command),
                    purpose: clean(&purpose),
                    explanation: clean(&explanation),
                    choice: 0,
                    explain: false,
                    visible: None,
                    sent: false,
                })
            }
            Event::Permission { .. } => {}
            Event::Resolved { permission } => {
                if self
                    .permission
                    .as_ref()
                    .is_some_and(|a| a.token == permission)
                {
                    self.permission = None
                }
            }
            Event::Error { text } if p.id.is_none() => {
                self.copies.error = plain(&text);
                self.banner = clean(&text)
            }
            end => {
                self.chat.finish();
                self.permission = None;
                match end {
                    Event::Done { summary } => {
                        self.chat.group_activity();
                        self.copies.finish();
                        self.completion(&summary)
                    }
                    Event::Cancelled => {
                        self.analytics.terminal("Cancelled");
                        self.chat.notice("⊘ Cancelled".into(), WARN);
                        self.queue.clear()
                    }
                    Event::Error { text } => {
                        self.copies.error = plain(&text);
                        let state = if self.outcome == "max_tokens"
                            || text.starts_with("Agent stopped · max_tokens")
                        {
                            "◐ Partial · ! Output limit reached"
                        } else if self.outcome == "context_budget"
                            || text.starts_with("Agent stopped · context_budget")
                        {
                            "◐ Partial · ! Context limit reached"
                        } else if text.contains("AI Credits") {
                            "Provider error"
                        } else if text.contains("Agent stopped") {
                            "Incomplete response"
                        } else {
                            "✗ Failed"
                        };
                        self.analytics.terminal(state);
                        let partial = state.starts_with('◐');
                        let hint = if partial {
                            " · /continue drafts a paid follow-up"
                        } else {
                            ""
                        };
                        self.chat.notice(
                            format!("{state} · {text}{hint}"),
                            if partial { WARN } else { FAIL },
                        );
                        self.queue.clear()
                    }
                    _ => unreachable!(),
                }
                self.phase = None;
                self.execution = Execution::Idle;
                if let Some(text) = self.queue.pop_front() {
                    self.submit(text)
                }
            }
        }
    }
    fn cancel(&mut self) {
        if self.execution == Execution::Working {
            self.queue.clear();
            self.execution = Execution::Cancelling;
            self.outgoing.push(Command::Cancel { id: self.request })
        }
    }
    pub fn filter(&mut self) {
        self.menu.clear();
        self.selected = 0;
        self.mention = None;
        let prefix = &self.edit.text[..self.edit.pos];
        if !self.edit.expanded
            && prefix.starts_with('/')
            && !prefix.contains('\n')
            && self.edit.pos == self.edit.text.len()
        {
            self.menu = COMMANDS
                .iter()
                .filter(|(name, _)| name.starts_with(prefix))
                .map(|(n, d)| (n.to_string(), d.to_string()))
                .collect();
        } else if let Some(i) = prefix.rfind('@')
            && (i == 0 || prefix[..i].ends_with(char::is_whitespace))
            && !prefix[i..].contains(char::is_whitespace)
        {
            self.mention = Some(i);
            let q = prefix[i + 1..].to_lowercase();
            self.menu = self
                .files
                .iter()
                .filter(|f| {
                    let file = f.to_lowercase();
                    let mut chars = file.chars();
                    q.chars().all(|c| chars.any(|x| c == x))
                })
                .take(200)
                .map(|n| (n.clone(), String::new()))
                .collect()
        }
    }
    fn command(&mut self, name: &str) {
        self.menu.clear();
        match name {
            "/continue" => {
                self.edit.insert("Continue the preceding investigation from the last verified finding. Identify remaining gaps.");
                self.notify("Enter sends a new request and consumes tokens")
            }
            "/outline" => self.outline(),
            "/diagram"
            | "/diagram source"
            | "/diagram copy"
            | "/diagram export"
            | "/diagram export mermaid" => self.diagram(name, None),
            "/table" => self.table_view(None),
            "/editor" => self.edit.expanded = true,
            "/find" => self.begin_find(),
            "/view compact" | "/view normal" | "/view focus" | "/view verbose" => {
                use crate::conversation::Mode;
                let mode = match name {
                    "/view focus" => Mode::Focus,
                    "/view compact" => Mode::Compact,
                    "/view verbose" => Mode::Verbose,
                    _ => Mode::Normal,
                };
                self.chat.configure(mode, self.chat.prose);
                self.notify(&format!("View · {}", &name[6..]));
                self.save_preferences()
            }
            _ if name.starts_with("/width ") => {
                let width = match &name[7..] {
                    "auto" => 0,
                    "full" => usize::MAX,
                    v => match v.parse::<usize>() {
                        Ok(n @ 24..=1000) => n,
                        _ => {
                            self.notify("Use /width auto, full or 24–1000");
                            return;
                        }
                    },
                };
                self.chat.configure(self.chat.mode, width);
                self.save_preferences()
            }
            "/copy" | "/copy markdown" | "/copy error" | "/copy code" | "/copy command"
            | "/copy selection" | "/copy all" | "/copy diff" => {
                let text = match name {
                    "/copy markdown" => self.copies.markdown.clone(),
                    "/copy selection" => self
                        .chat
                        .selection
                        .map(|s| self.chat.collect(Some(s)))
                        .unwrap_or_default(),
                    "/copy all" => self.chat.collect(None),
                    "/copy command" => self.copies.command.clone(),
                    "/copy error" => self.copies.error.clone(),
                    "/copy code" => self.copies.code.clone(),
                    "/copy diff" => self.diff.current_patch(),
                    _ => self.copies.response.clone(),
                };
                self.copy_text(text)
            }
            _ if name.starts_with("/copy code ") => {
                let code = name[11..]
                    .trim()
                    .parse::<usize>()
                    .ok()
                    .and_then(|n| n.checked_sub(1))
                    .and_then(|i| self.copies.codes.get(i))
                    .cloned()
                    .unwrap_or_default();
                self.copy_text(code)
            }
            "/mouse" => self.toggle_mouse(),
            "/help" => self.view = View::Help,
            "/diff" => self.view = View::Diff,
            "/stats" | "/cost" | "/context" | "/trace" => {
                self.view = View::Stats;
                self.analytics.tab = match name {
                    "/trace" => 5,
                    "/context" => 2,
                    _ => 0,
                };
                self.analytics.index = 0;
                self.analytics.open = false;
                self.stats_scroll = ViewScroll::default()
            }
            "/memory" => self.view = View::Memory,
            "/resume" if !self.busy() => self.view = View::History,
            "/clear" if !self.busy() => {
                self.chat.reset();
                self.drag = None;
                self.click = None
            }
            "/clear" | "/resume" => self.banner = "Wait for the current request to finish.".into(),
            "/model" => self.banner = format!("{} · Model switching unavailable", self.model),
            "/mode" if self.busy() => {
                self.banner = "Wait for the current request to finish.".into()
            }
            "/mode" if self.demo => self.banner = "Demo uses Agent mode".into(),
            "/mode" => self.outgoing.push(Command::ChangeMode),
            "/compact" => {
                self.banner = "Context compacts automatically at the harness budget.".into()
            }
            "/exit" => self.quit = true,
            _ => self.banner = "Unknown command · /help".into(),
        }
    }
    pub fn paste(&mut self, text: &str) {
        if self.panel.is_none() && self.permission.is_none() && self.view == View::Main {
            if self.find.is_some() {
                let mut query = self.chat.query.clone().unwrap_or_default();
                query.push_str(plain(text).lines().next().unwrap_or(""));
                self.chat.search(query);
                return;
            }
            if self.preview.is_some() || self.chat.focus.is_some() {
                return;
            }
            self.edit.insert(text);
            self.filter()
        }
    }
    fn toggle_mouse(&mut self) {
        self.mouse.capture = !self.mouse.capture;
        self.drag = None;
        self.drag_edge = None;
        self.chat.selection = None;
        self.save_preferences();
        self.banner = if self.mouse.capture {
            "Mouse · application scrolling · F6 for native selection"
        } else {
            "Mouse · native selection · F6 for application scrolling"
        }
        .into()
    }
    pub fn wheel(&mut self, kind: MouseEventKind) {
        if !self.mouse.capture {
            return;
        }
        match kind {
            MouseEventKind::ScrollUp => self.navigate(-self.mouse.speed),
            MouseEventKind::ScrollDown => self.navigate(self.mouse.speed),
            _ => {}
        }
    }
    fn navigate(&mut self, delta: isize) {
        if self.permission.is_some() {
            self.permission_scroll.move_by(delta);
            return;
        }
        match self.view {
            View::Diff => self.diff.scroll(delta),
            View::Stats if self.analytics.selectable() => self.analytics.move_by(delta),
            View::Stats => self.stats_scroll.move_by(delta),
            View::Help => self.help_scroll.move_by(delta),
            View::Memory => self.notes_scroll.move_by(delta),
            View::Main if !self.menu.is_empty() => {
                self.selected = self
                    .selected
                    .saturating_add_signed(delta)
                    .min(self.menu.len() - 1);
            }
            View::Main if !self.welcome() || !self.edit.text.is_empty() => {
                self.chat.scroll.move_by(delta)
            }
            View::History | View::Main => {
                if !self.sessions.is_empty() {
                    self.picking_recent = true;
                    self.recent = self
                        .recent
                        .saturating_add_signed(delta)
                        .min(self.sessions.len() - 1);
                }
            }
        }
    }

    pub fn key(&mut self, k: KeyEvent) {
        let ctrl = k.modifiers.contains(M::CONTROL);
        if self.permission.is_none() && self.panel.is_some() && !(ctrl && k.code == Char('d')) {
            self.panel_key(k);
            return;
        }
        if self.permission.is_none()
            && self.view == View::Stats
            && self.analytics.key(k.code, &mut self.stats_scroll)
        {
            return;
        }
        if ctrl && k.modifiers.contains(M::SHIFT) {
            return;
        }
        if self.permission.is_none()
            && self.view == View::Main
            && self.preview.is_none()
            && self.find.is_none()
            && self.chat.focus.is_none()
        {
            if k.code == F(4) || self.edit.expanded && ctrl && k.code == Char('s') {
                self.menu.clear();
                self.edit.expanded = !self.edit.expanded;
                self.edit.follow();
                return;
            }
            if ctrl
                && matches!(k.code, Char('c' | 'x'))
                && let Some(r) = self.edit.selection()
            {
                self.copy_text(self.edit.text[r].into());
                if k.code == Char('x') {
                    self.edit.insert("");
                    self.filter()
                }
                return;
            }
            if self.edit.expanded {
                match k.code {
                    Char('s') if k.modifiers == M::ALT => {
                        if !self.edit.text.trim().is_empty()
                            && self.queue.len() < 16
                            && self.execution != Execution::Offline
                        {
                            self.menu.clear();
                            self.edit.expanded = false;
                            let value = self.edit.take(true);
                            self.chat.scroll.follow();
                            self.submit(value)
                        }
                        return;
                    }
                    PageUp | PageDown if self.menu.is_empty() => {
                        let d = self.edit.area.height as isize;
                        self.edit
                            .scroll(if k.code == PageUp { -d } else { d }, self.width);
                        return;
                    }
                    Home | End if ctrl => {
                        self.edit.anchor = None;
                        self.edit.pos = if k.code == Home {
                            0
                        } else {
                            self.edit.text.len()
                        };
                        self.edit.follow();
                        return;
                    }
                    Up | Down if ctrl => {
                        self.edit
                            .scroll(if k.code == Up { -1 } else { 1 }, self.width);
                        return;
                    }
                    Esc | Enter | Up | Down | Tab | Insert => {}
                    Char('d' | 'c') if ctrl => {}
                    _ => {
                        self.edit.key(k, self.width.max(1));
                        self.filter();
                        return;
                    }
                }
            }
        }
        if self.permission.is_none() && !self.edit.expanded && self.local_key(k) {
            return;
        }
        if k.modifiers == M::CONTROL && matches!(k.code, Char('c' | 'd')) {
            self.quit = true;
            return;
        }
        if k.code == F(6) && k.modifiers.is_empty() {
            self.toggle_mouse();
            return;
        }
        let page = if self.view == View::Main && self.permission.is_none() && !self.menu.is_empty()
        {
            self.menu_height.max(1)
        } else {
            self.page.max(1)
        } as isize;
        let delta = match k.code {
            PageUp => -page,
            PageDown => page,
            F(7) => -1,
            F(8) => 1,
            F(9) => isize::MIN,
            F(10) => isize::MAX,
            Home if ctrl => isize::MIN,
            End if ctrl => isize::MAX,
            Up if ctrl
                || (self.permission.is_none()
                    && matches!(self.view, View::Stats | View::Help | View::Memory)) =>
            {
                -1
            }
            Down if ctrl
                || (self.permission.is_none()
                    && matches!(self.view, View::Stats | View::Help | View::Memory)) =>
            {
                1
            }
            _ => 0,
        };
        if delta != 0 {
            self.navigate(delta);
            return;
        }
        if let Some(p) = &mut self.permission {
            if k.code == Esc && !p.sent {
                p.sent = true;
                self.outgoing.push(Command::Decide {
                    id: self.request,
                    permission: p.token.clone(),
                    decision: Decision::Deny,
                });
                return;
            }
            if p.sent
                || p.visible
                    .is_none_or(|t| t.elapsed() < Duration::from_millis(200))
                || k.kind != crossterm::event::KeyEventKind::Press
            {
                return;
            }
            match k.code {
                Up => p.choice = (p.choice + 3) % 4,
                Down => p.choice = (p.choice + 1) % 4,
                Char(c @ '1'..='4') => p.choice = (c as u8 - b'1') as usize,
                Enter | Esc => {
                    let decision = match p.choice {
                        0 => Decision::Once,
                        1 => Decision::Session,
                        2 => Decision::Deny,
                        _ => Decision::Explain,
                    };
                    p.explain = decision == Decision::Explain;
                    if p.explain {
                        self.permission_scroll = ViewScroll::default();
                    }
                    p.sent = !p.explain;
                    self.outgoing.push(Command::Decide {
                        id: self.request,
                        permission: p.token.clone(),
                        decision,
                    })
                }
                _ => {}
            }
            return;
        }
        if self.view != View::Main && k.code == Esc {
            self.view = View::Main;
            return;
        }
        if self.view == View::Diff {
            self.diff.key(k.code);
            return;
        }
        let recent = !self.edit.expanded
            && (self.view == View::History
                || (self.view == View::Main && self.welcome() && self.edit.text.is_empty()));
        if recent && !self.sessions.is_empty() {
            let len = self.sessions.len();
            if matches!(k.code, Up | Down) {
                self.picking_recent = true
            }
            match k.code {
                Down => {
                    self.recent = (self.recent + 1) % len;
                    return;
                }
                Up => {
                    self.recent = (self.recent + len - 1) % len;
                    return;
                }
                Enter if self.view == View::History || self.picking_recent => {
                    self.outgoing.push(Command::Resume {
                        session: self.sessions[self.recent].session.clone(),
                    });
                    return;
                }
                _ => {}
            }
        }
        if self.view != View::Main {
            return;
        }
        if self.execution != Execution::Offline {
            self.banner.clear()
        }
        if !self.menu.is_empty() {
            let n = self.menu.len();
            match k.code {
                Up => {
                    self.selected = (self.selected + n - 1) % n;
                    return;
                }
                Down => {
                    self.selected = (self.selected + 1) % n;
                    return;
                }
                Esc => {
                    self.menu.clear();
                    return;
                }
                Tab | Enter if k.modifiers.is_empty() => {
                    let name = self.menu[self.selected].0.clone();
                    self.menu.clear();
                    if let Some(i) = self.mention.take() {
                        self.edit.anchor = Some(i);
                        self.edit.insert(&format!("@{name} "));
                    } else {
                        self.edit.take(false);
                        if k.code == Tab {
                            self.edit.insert(&name)
                        } else {
                            self.command(&name)
                        }
                    }
                    return;
                }
                _ => {}
            }
        }
        match k.code {
            Esc if self.edit.expanded => self.edit.expanded = false,
            Enter if self.edit.expanded => self.edit.insert("\n"),
            Tab if self.edit.expanded => self.edit.insert("\t"),
            Insert if k.modifiers == M::SHIFT => self.clipboard = Some(Action::Paste),
            Char('?') if self.edit.text.is_empty() => self.command("/help"),
            Char('r') if ctrl => self.command("/resume"),
            Char('g') if ctrl => self.command("/diff"),
            BackTab => self.command("/mode"),
            Tab => self.chat.toggle(),
            Home | End
                if self.edit.text.is_empty()
                    && self.chat.scroll.mode == crate::conversation::ScrollMode::ReadingHistory =>
            {
                self.navigate(if k.code == Home {
                    isize::MIN
                } else {
                    isize::MAX
                })
            }
            Esc if self.busy() => self.cancel(),
            Esc => {
                self.edit.take(false);
                self.picking_recent = false;
            }
            Enter if k.modifiers.is_empty() => {
                if self.execution == Execution::Offline && !self.edit.text.starts_with('/') {
                    return;
                }
                if self.edit.text.is_empty() && self.demo {
                    self.edit.insert(crate::demo::PROMPT)
                }
                if self.edit.text.starts_with('/') && !self.edit.text.contains('\n') {
                    let name = self.edit.take(false);
                    self.command(&name)
                } else if !self.edit.text.trim().is_empty() {
                    if self.queue.len() >= 16 {
                        self.banner = "Queue full".into();
                        return;
                    }
                    let value = self.edit.take(true);
                    self.chat.scroll.follow();
                    self.submit(value)
                }
            }
            _ => {
                self.edit.key(k, self.width.max(1));
                self.filter()
            }
        }
    }
}

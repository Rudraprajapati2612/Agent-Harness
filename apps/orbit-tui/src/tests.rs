use super::{app::*, art, demo, protocol::*, theme::*, ui};
use crossterm::event::{
    KeyCode::{self, *},
    KeyEvent, KeyModifiers as M,
};
use ratatui::{Terminal, backend::TestBackend, buffer::Buffer};
use std::time::{Duration, Instant};
use unicode_width::UnicodeWidthStr;
fn app() -> App {
    App {
        model: "Claude Sonnet".into(),
        mode: "Agent".into(),
        branch: "main".into(),
        workspace: "~/projects/hydra-market".into(),
        sessions: demo::sessions(),
        demo: true,
        ..Default::default()
    }
}
fn render(a: &mut App, w: u16, h: u16) -> (Buffer, String) {
    let mut t = Terminal::new(TestBackend::new(w, h)).unwrap();
    t.draw(|f| ui::draw(f, a, 0.)).unwrap();
    let b = t.backend().buffer().clone();
    let text = b
        .content
        .chunks(w as usize)
        .map(|r| r.iter().map(|c| c.symbol()).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n");
    (b, text)
}
fn key(a: &mut App, k: KeyCode) {
    a.key(KeyEvent::new(k, M::NONE))
}
fn event(a: &mut App, event: Event) {
    a.event(Packet {
        v: 1,
        id: Some(a.request),
        event,
    })
}
fn ask(a: &mut App) {
    event(
        a,
        Event::Permission {
            permission: "unique".into(),
            command: "bun test".into(),
            purpose: "Run tests".into(),
            explanation: "Simulated test".into(),
        },
    );
}
#[test]
fn reference_buffers() {
    for (w, h) in [
        (80, 24),
        (100, 30),
        (120, 40),
        (160, 50),
        (158, 47),
        (142, 47),
    ] {
        let mut a = app();
        let (b, t) = render(&mut a, w, h);
        assert!(t.contains("Orbit v0.1.0 │ Intelligence. Without waste."));
        assert!(t.contains("What are we building today?"));
        assert!(t.lines().last().unwrap().contains("◎ AGENT"));
        assert_eq!(b[(2, h - 5)].fg, PROMPT);
        assert_eq!(b[(w - 4, h - 4)].bg, SURFACE);
        if w >= 100 {
            assert_eq!(b[(30, 1)].fg, AMBER);
            assert!(t.contains("Implement Rust matching engine"));
            assert!(t.contains("▄██████▄"))
        }
        a.paste("/");
        key(&mut a, Up);
        assert!(render(&mut a, w, h).1.contains("▸ /exit"));
        key(&mut a, Esc);
        key(&mut a, Esc);
        key(&mut a, Enter);
        event(
            &mut a,
            Event::Delta {
                message: "1".into(),
                text: "Inspecting the repository.".into(),
            },
        );
        event(
            &mut a,
            Event::Tool {
                call: "test".into(),
                op: "Run".into(),
                target: "bun test".into(),
            },
        );
        let (_, t) = render(&mut a, w, h);
        assert!(t.starts_with("  ◎ ORBIT v0.1.0"));
        for label in [
            "│ USER",
            "Inspecting the repository.",
            "Running tests",
            "Esc to interrupt",
            "Enter Queue",
        ] {
            assert!(t.contains(label), "{label} in {t}")
        }
        a.view = View::Stats;
        assert!(render(&mut a, w, h).1.contains("Passed / failed / skipped"));
        ask(&mut a);
        let (b, t) = render(&mut a, w, h);
        let row = t
            .lines()
            .position(|l| l.contains("▸ 1. Allow once"))
            .unwrap() as u16;
        assert_eq!(b[(2, row)].fg, WARN);
        assert_eq!(b[(10, row)].bg, SELECT);
        assert!(t.contains("Esc Deny"));
        assert!(!t.contains("Enter Queue"));
        event(
            &mut a,
            Event::Resolved {
                permission: "unique".into(),
            },
        );
        event(
            &mut a,
            Event::Diff {
                files: serde_json::from_str(include_str!("demo.json")).unwrap(),
            },
        );
        a.view = View::Diff;
        let (b, t) = render(&mut a, w, h);
        assert!(t.contains("▸ src/middleware/rate-limit.ts"));
        assert_eq!(b[(3, 4)].fg, CYAN);
        assert_eq!(b[(w - 4, 5)].bg, ADD_BG);
        assert!(!t.contains("Enter Queue"));
        key(&mut a, Tab);
        let (b, t) = render(&mut a, w, h);
        let row = t
            .lines()
            .position(|l| l.contains("-   .use(authPlugin)"))
            .unwrap() as u16;
        assert_eq!(b[(14, row)].bg, DEL_BG);
        key(&mut a, Char(' '));
        assert!(render(&mut a, w, h).1.contains("collapsed"));
        key(&mut a, Esc);
        assert_eq!(a.view, View::Main);
        event(
            &mut a,
            Event::Error {
                text: "Model failed".into(),
            },
        );
        assert!(render(&mut a, w, h).1.contains("Model failed"));
    }
}
#[test]
fn unicode_input_history_and_paste() {
    let mut a = app();
    render(&mut a, 80, 24);
    a.paste("界e\u{301}👩‍💻");
    assert_eq!(a.edit.layout(70).x, 5);
    key(&mut a, Backspace);
    key(&mut a, Backspace);
    assert_eq!(a.edit.text, "界");
    a.key(KeyEvent::new(Char('j'), M::CONTROL));
    a.paste("line 2\nline 3\x1b]52;danger\x07");
    assert!(!a.edit.text.contains('\x1b'));
    assert!(a.outgoing.is_empty());
    assert!(a.edit.text.starts_with("界\nline"));
    key(&mut a, Enter);
    assert_eq!(a.outgoing.len(), 1);
    key(&mut a, Up);
    assert!(a.edit.text.contains("line 3"));
    a.key(KeyEvent::new(Char('g'), M::CONTROL));
    key(&mut a, Esc);
    assert!(a.edit.text.contains("line 3"));
}
#[test]
fn input_focus_and_correlation() {
    let mut a = app();
    key(&mut a, Enter);
    ask(&mut a);
    key(&mut a, Enter);
    assert_eq!(a.outgoing.len(), 1);
    a.permission.as_mut().unwrap().visible = Some(Instant::now() - Duration::from_secs(1));
    key(&mut a, Char('4'));
    key(&mut a, Enter);
    assert!(a.permission.as_ref().unwrap().explain);
    a.paste("no");
    assert!(a.edit.text.is_empty());
    event(
        &mut a,
        Event::Resolved {
            permission: "stale".into(),
        },
    );
    assert!(a.permission.is_some());
    key(&mut a, Esc);
    assert!(matches!(
        a.outgoing.last(),
        Some(Command::Decide {
            decision: Decision::Deny,
            ..
        })
    ));
    event(
        &mut a,
        Event::Resolved {
            permission: "unique".into(),
        },
    );
    ask(&mut a);
    a.permission.as_mut().unwrap().visible = Some(Instant::now() - Duration::from_secs(1));
    key(&mut a, Enter);
    assert!(matches!(
        a.outgoing.last(),
        Some(Command::Decide {
            decision: Decision::Once,
            ..
        })
    ));
}
#[test]
fn scroll_queue_and_cancel() {
    let mut a = app();
    key(&mut a, Enter);
    event(
        &mut a,
        Event::Delta {
            message: "1".into(),
            text: "one\n".repeat(90),
        },
    );
    render(&mut a, 80, 24);
    key(&mut a, PageUp);
    let top = a.chat.scroll.offset;
    event(
        &mut a,
        Event::Delta {
            message: "1".into(),
            text: "two\n".repeat(80),
        },
    );
    assert!(render(&mut a, 80, 24).1.contains("New output"));
    assert_eq!(a.chat.scroll.offset, top);
    a.paste("queued");
    key(&mut a, Enter);
    assert_eq!(a.queue.len(), 1);
    key(&mut a, Esc);
    assert_eq!(a.execution, Execution::Cancelling);
    assert!(a.queue.is_empty());
    event(&mut a, Event::Cancelled);
    assert_eq!(a.execution, Execution::Idle);
    key(&mut a, End);
    assert!(render(&mut a, 100, 30).1.contains("Cancelled"));
}
#[test]
fn menus_and_resize() {
    let mut a = app();
    a.sessions.clear();
    assert!(render(&mut a, 120, 40).1.contains("No previous sessions"));
    a.paste("/st");
    assert_eq!(a.menu.len(), 1);
    key(&mut a, Tab);
    assert_eq!(a.edit.text, "/stats");
    key(&mut a, Enter);
    key(&mut a, Esc);
    a.sessions = demo::sessions();
    a.paste("/resume");
    key(&mut a, Enter);
    key(&mut a, Down);
    key(&mut a, Enter);
    assert!(
        matches!(a.outgoing.last(),Some(Command::Resume{session}) if session=="Optimize Redis caching")
    );
    key(&mut a, Esc);
    a.files = vec!["src/文件.ts".into()];
    a.paste("@文");
    key(&mut a, Tab);
    assert_eq!(a.edit.text, "@src/文件.ts ");
    for (w, h) in [(1, 1), (38, 10), (80, 24), (160, 50)] {
        render(&mut a, w, h);
    }
}
#[test]
fn animation_and_protocol() {
    for small in [true, false] {
        let base = art::logo(small, 0.);
        for frame in 0..96 {
            let rows = art::logo(small, frame as f64 / 12.);
            assert_eq!(base.len(), rows.len());
            for (a, b) in base.iter().zip(rows) {
                assert_eq!(a.to_string().width(), b.width())
            }
        }
    }
    assert!(serde_json::from_str::<Packet>(r#"{"v":1,"type":"delta"}"#).is_err());
    let mut a = app();
    key(&mut a, Enter);
    for call in ["a", "b"] {
        event(
            &mut a,
            Event::Tool {
                call: call.into(),
                op: "Read".into(),
                target: call.into(),
            },
        )
    }
    a.event(
        serde_json::from_str(
            r#"{"v":1,"id":1,"type":"result","call":"b","ok":true,"detail":"0.1s"}"#,
        )
        .unwrap(),
    );
    assert_eq!(a.chat.active().unwrap().id, "a");
    a.offline("Disconnected");
    assert!(!a.busy());
    assert!(a.chat.active().is_none())
}

#[test]
fn untrusted_terminal_controls_and_stale_events() {
    assert_eq!(
        clean("safe\x1b]52;c;payload\x07\x1b[31m text\x1b[0m"),
        "safe text"
    );
    let mut a = app();
    key(&mut a, Enter);
    a.event(Packet {
        v: 1,
        id: Some(77),
        event: Event::Done {
            summary: "late".into(),
        },
    });
    assert!(a.busy());
    a.event(Packet {
        v: 2,
        id: Some(1),
        event: Event::Cancelled,
    });
    assert_eq!(a.execution, Execution::Offline);
}
#[test]
fn large_diff_and_special_files() {
    let mut a = app();
    a.view = View::Diff;
    let files = [
        ("removed", "@@ -1 +0,0 @@\n-gone"),
        ("a → b", "rename from a · rename to b"),
        ("blank", ""),
        ("image", "Binary files differ"),
    ]
    .into_iter()
    .map(|(path, patch)| Patch {
        path: path.into(),
        patch: patch.into(),
        added: 0,
        removed: 0,
    })
    .collect();
    a.diff.load(files);
    for text in ["- gone", "rename from", "Empty file", "Binary files differ"] {
        assert!(render(&mut a, 80, 24).1.contains(text));
        key(&mut a, Tab)
    }
    a.diff.load(vec![Patch {
        path: "large".into(),
        patch: format!("@@ -0 +1,20000 @@\n{}", "+abc界\n".repeat(20000)),
        added: 20000,
        removed: 0,
    }]);
    for _ in 0..100 {
        key(&mut a, PageDown)
    }
    assert!(render(&mut a, 80, 24).1.contains("1700 + abc界"));
}

#[test]
fn pasted_code_is_literal_and_permission_safe() {
    let mut a = app();
    let code = "\tfn 界() {\r\n    println!(\"👋\");\r}\r".repeat(4096);
    a.paste(&code);
    assert_eq!(a.edit.text, code.replace("\r\n", "\n").replace('\r', "\n"));
    assert_eq!(a.edit.pos, a.edit.text.len());
    assert!(a.outgoing.is_empty());
    render(&mut a, 80, 24);
    a.key(KeyEvent::new(Char('c'), M::CONTROL | M::SHIFT));
    assert!(!a.quit);
    key(&mut a, Esc);
    a.paste("/exit\n1\n");
    assert!(!a.quit && a.outgoing.is_empty());
    key(&mut a, Esc);
    key(&mut a, Enter);
    ask(&mut a);
    a.permission.as_mut().unwrap().visible = Some(Instant::now() - Duration::from_secs(1));
    a.paste("1\r\n");
    a.key(KeyEvent::new(Insert, M::SHIFT));
    assert!(a.clipboard.is_none());
    assert!(a.edit.text.is_empty());
    assert_eq!(a.outgoing.len(), 1);
}

#[test]
fn copy_uses_final_response_and_raw_patch() {
    use crate::clipboard::Action;
    fn copied(a: &mut App, name: &str) -> String {
        a.paste(name);
        key(a, Enter);
        let Some(Action::Copy(s)) = a.clipboard.take() else {
            panic!("missing copy action")
        };
        s
    }
    let mut a = app();
    key(&mut a, Enter);
    for (message, text) in [
        ("a", "preliminary"),
        ("b", "Answer\n```rust\n"),
        ("b", "\tlet x = 42;\n```"),
    ] {
        event(
            &mut a,
            Event::Delta {
                message: message.into(),
                text: text.into(),
            },
        )
    }
    event(
        &mut a,
        Event::Diff {
            files: serde_json::from_str(include_str!("demo.json")).unwrap(),
        },
    );
    event(
        &mut a,
        Event::Done {
            summary: "summary".into(),
        },
    );
    key(&mut a, Enter);
    event(
        &mut a,
        Event::Delta {
            message: "c".into(),
            text: "partial".into(),
        },
    );
    event(
        &mut a,
        Event::Error {
            text: "failed".into(),
        },
    );
    assert_eq!(
        copied(&mut a, "/copy markdown"),
        "Answer\n```rust\n\tlet x = 42;\n```"
    );
    assert_eq!(copied(&mut a, "/copy code"), "\tlet x = 42;\n");
    assert_eq!(copied(&mut a, "/copy error"), "failed");
    assert!(copied(&mut a, "/copy diff").contains("+++ b/src/middleware/rate-limit.ts"));
}

use crate::conversation::{Conversation, ScrollMode};
use crossterm::event::MouseEventKind::{ScrollDown, ScrollUp};

fn transcript(n: usize) -> App {
    let mut a = app();
    a.request = 1;
    a.chat.delta(
        "a".into(),
        (0..n)
            .map(|i| format!("row {i}"))
            .collect::<Vec<_>>()
            .join("\n"),
    );
    a
}

#[test]
fn scroll_fits_and_boundaries() {
    for n in [15, 16, 17] {
        let mut a = transcript(n);
        let (b, _) = render(&mut a, 80, 24);
        assert_eq!(a.chat.scroll.height, 17);
        assert_eq!(a.chat.scroll.content, n + 1);
        assert_eq!(a.chat.scroll.offset, (n + 1).saturating_sub(17));
        assert_eq!(b[(79, 2)].symbol() != " ", n == 17);
        a.wheel(ScrollUp);
        assert_eq!(a.chat.scroll.offset, 0);
        assert_eq!(a.chat.scroll.mode == ScrollMode::ReadingHistory, n == 17);
        a.wheel(ScrollDown);
        assert_eq!(a.chat.scroll.mode, ScrollMode::FollowingLatest);
    }
}

#[test]
fn focused_prompt_wheel_pages_and_fixed_regions() {
    for (w, h) in [(80, 24), (100, 30), (120, 40), (160, 50), (200, 55)] {
        let mut a = transcript(300);
        a.paste("draft");
        let (_, before) = render(&mut a, w, h);
        let end = a.chat.scroll.offset;
        let page = h as usize - 9;
        a.wheel(ScrollUp);
        assert_eq!(a.chat.scroll.offset, end - 3);
        a.wheel(ScrollDown);
        key(&mut a, PageUp);
        assert_eq!(a.chat.scroll.offset, end - page);
        key(&mut a, PageDown);
        assert_eq!(a.chat.scroll.mode, ScrollMode::FollowingLatest);
        a.key(KeyEvent::new(Home, M::CONTROL));
        let (buf, after) = render(&mut a, w, h);
        assert_eq!(a.chat.scroll.offset, 0);
        assert_eq!(buf[(w - 1, 2)].fg, CYAN);
        assert!(after.contains("row 0 ") && after.contains(&format!("row {} ", page)));
        for i in [0, 1, h - 4, h - 3, h - 2, h - 1] {
            assert_eq!(
                before.lines().nth(i as usize),
                after.lines().nth(i as usize)
            );
        }
        key(&mut a, F(8));
        assert_eq!(a.chat.scroll.offset, 1);
        a.key(KeyEvent::new(Up, M::CONTROL));
        assert_eq!(a.chat.scroll.offset, 0);
        a.key(KeyEvent::new(End, M::CONTROL));
        assert_eq!(a.chat.scroll.offset, end);
        assert_eq!(a.edit.text, "draft");
        a.hide_scrollbar = true;
        assert_eq!(render(&mut a, w, h).0[(w - 1, 2)].symbol(), " ");
        assert_eq!(a.chat.scroll.offset, end);
    }
}

#[test]
fn streaming_follow_and_reading_with_prompt_relayout() {
    let mut a = transcript(100);
    a.execution = Execution::Working;
    render(&mut a, 80, 24);
    let end = a.chat.scroll.offset;
    a.chat.delta("a".into(), "\nlatest".into());
    assert!(render(&mut a, 80, 24).1.contains("latest"));
    assert_eq!(a.chat.scroll.offset, end + 1);
    key(&mut a, PageUp);
    let top = a.chat.scroll.offset;
    let before = render(&mut a, 80, 24).1;
    assert!(before.contains("More below"));
    a.paste("draft\nnext line");
    a.chat.delta("b".into(), "new turn".into());
    a.chat.tool("run".into(), "Run".into(), "tests".into());
    a.chat.result("run", true, "passed".into());
    let after = render(&mut a, 80, 24).1;
    assert!(after.contains("New output"));
    assert_eq!(a.chat.scroll.height, 14);
    assert_eq!(before.lines().nth(2), after.lines().nth(2));
    assert_eq!(a.chat.scroll.offset, top);
    key(&mut a, F(10));
    assert!(!render(&mut a, 120, 40).1.contains("New output"));
    assert_eq!(a.chat.scroll.offset, a.chat.scroll.max_offset());
    key(&mut a, F(9));
    key(&mut a, Enter);
    assert_eq!(a.chat.scroll.mode, ScrollMode::FollowingLatest);
}

#[test]
fn unicode_markdown_resize_anchor() {
    let mut a = app();
    a.request = 1;
    let words = (0..2000)
        .map(|i| format!("文件{i:03} "))
        .collect::<String>();
    a.chat.delta("a".into(), format!("**{words}**"));
    render(&mut a, 80, 24);
    key(&mut a, F(9));
    key(&mut a, PageDown);
    let narrow = render(&mut a, 80, 24).1;
    let marker = narrow
        .lines()
        .nth(2)
        .unwrap()
        .split_whitespace()
        .next()
        .unwrap();
    let old = a.chat.scroll.content;
    let wide = render(&mut a, 160, 50).1;
    assert!(wide.lines().nth(2).unwrap().contains(marker));
    assert!(a.chat.scroll.content < old);
    assert_eq!(a.chat.scroll.mode, ScrollMode::ReadingHistory);
    let rows = a.chat.rows(76, 24, "");
    assert!(rows.iter().all(|l| {
        l.width() <= 76
            && l.spans[1]
                .style
                .add_modifier
                .contains(ratatui::style::Modifier::BOLD)
    }));
}

#[test]
fn tools_menus_and_auxiliary_views_are_independent() {
    let mut a = app();
    demo::initialize(&mut a, false);
    demo::long_conversation(&mut a);
    render(&mut a, 100, 30);
    key(&mut a, PageUp);
    let first = render(&mut a, 100, 30).1;
    let old = a.chat.scroll.content;
    key(&mut a, Tab);
    let expanded = render(&mut a, 100, 30).1;
    assert!(a.chat.scroll.content > old);
    assert_eq!(first.lines().nth(2), expanded.lines().nth(2));
    key(&mut a, Tab);
    render(&mut a, 100, 30);
    let start = a.chat.scroll.offset;
    for menu in ["/", "@"] {
        a.paste(menu);
        render(&mut a, 100, 30);
        a.wheel(ScrollDown);
        assert_eq!(a.selected, 3);
        key(&mut a, Esc);
        a.edit.take(false);
        assert_eq!(a.chat.scroll.offset, start);
    }
    a.key(KeyEvent::new(Char('g'), M::CONTROL));
    let before = render(&mut a, 100, 24).1;
    a.wheel(ScrollDown);
    assert_ne!(render(&mut a, 100, 24).1, before);
    key(&mut a, Esc);
    assert!(
        render(&mut a, 100, 30)
            .1
            .lines()
            .take(23)
            .eq(first.lines().take(23))
    );
    a.view = View::History;
    a.wheel(ScrollDown);
    assert_eq!(a.recent, 2);
    a.view = View::Stats;
    render(&mut a, 80, 10);
    a.wheel(ScrollDown);
    assert!(a.stats_scroll.offset > 0);
    a.view = View::Help;
    render(&mut a, 80, 10);
    key(&mut a, PageDown);
    assert!(a.help_scroll.offset > 0);
    assert_eq!(a.chat.scroll.offset, start);
}

#[test]
fn oversized_permissions_scroll_before_confirmation() {
    let mut a = transcript(100);
    a.execution = Execution::Working;
    render(&mut a, 80, 24);
    key(&mut a, PageUp);
    let top = a.chat.scroll.offset;
    ask(&mut a);
    a.permission.as_mut().unwrap().command = "echo test\n".repeat(50);
    assert!(render(&mut a, 80, 24).1.contains("Review more"));
    key(&mut a, Enter);
    assert!(a.outgoing.is_empty());
    a.wheel(ScrollDown);
    assert_eq!(a.permission_scroll.offset, 3);
    key(&mut a, F(10));
    assert!(render(&mut a, 80, 24).1.contains("Enter Confirm"));
    assert_eq!(a.chat.scroll.offset, top);
}

#[test]
fn six_digit_offsets_and_cached_scrolling() {
    let mut chat = Conversation::default();
    chat.delta("large".into(), format!("{}tail", "x\n".repeat(100_000)));
    assert_eq!(chat.rows(76, 17, "").last().unwrap().to_string(), "  tail");
    assert_eq!(chat.scroll.offset, 99_985);
    for _ in 0..100 {
        chat.scroll.move_by(-3);
        assert_eq!(chat.rows(76, 17, "").len(), 17);
    }
    assert_eq!(chat.scroll.offset, 99_685);
    chat.scroll.move_by(isize::MIN);
    assert_eq!(chat.rows(76, 17, "")[0].to_string(), "  ORBIT");
}

#[test]
fn native_selection_keeps_paste_and_keyboard() {
    let mut a = transcript(100);
    render(&mut a, 80, 24);
    let end = a.chat.scroll.offset;
    key(&mut a, F(6));
    a.wheel(ScrollUp);
    assert_eq!(a.chat.scroll.offset, end);
    key(&mut a, PageUp);
    assert!(a.chat.scroll.offset < end);
    a.paste("/mouse");
    key(&mut a, Enter);
    assert!(a.mouse.capture);
    assert!(a.banner.contains("application"));
    a.mouse.speed = 5;
    let old = a.chat.scroll.offset;
    a.wheel(ScrollUp);
    assert_eq!(old - a.chat.scroll.offset, 5);
    a.paste("one\ntwo");
    assert_eq!(a.edit.text, "one\ntwo");
}

#[test]
fn many_turns_and_expanded_multiline_tool_output() {
    let mut a = app();
    a.request = 1;
    for i in 0..1_000 {
        a.chat.user(format!("review {i}"));
        a.chat.delta(
            i.to_string(),
            format!("**Check {i}**\n```rust\n{}\n```", "let a = 42;\n".repeat(6)),
        );
    }
    a.chat
        .tool("read".into(), "Read".into(), "src/long-path/".repeat(18));
    a.chat.result(
        "read",
        true,
        format!("{}last detail", "output line\n".repeat(250)),
    );
    let (_, collapsed) = render(&mut a, 80, 24);
    assert!(collapsed.contains("Explored") && !collapsed.contains("last detail"));
    let n = a.chat.scroll.content;
    assert!(n > 10_000);
    key(&mut a, Tab);
    assert!(render(&mut a, 80, 24).1.contains("last detail"));
    assert!(a.chat.scroll.content > n + 250);
    key(&mut a, PageUp);
    assert!(render(&mut a, 80, 24).1.contains("output line"));
    key(&mut a, F(9));
    assert!(render(&mut a, 80, 24).1.contains("review 0 "));
    a.chat.user("next queued turn".into());
    assert!(render(&mut a, 80, 24).1.contains("review 0 "));
    assert_eq!(a.chat.scroll.offset, 0);
}

#[test]
fn web_events_remain_visible_and_distinct_from_local_exploration() {
    let mut a = app();
    key(&mut a, Enter);
    for (op, target, detail, ok) in [
        ("Search code", "AGENT_WEB", "0.01s", true),
        ("Read local", "README.md", "0.01s", true),
        (
            "Search web",
            "agent evaluations",
            "2 results · 320 B · 0.51s",
            true,
        ),
        (
            "Fetch URL",
            "github.com/example",
            "GitHub profile · 450 B · 0.23s",
            true,
        ),
        (
            "Read remote",
            "github.com/example/project",
            "GitHub API rate limit reached.",
            false,
        ),
    ] {
        event(
            &mut a,
            Event::Tool {
                call: op.into(),
                op: op.into(),
                target: target.into(),
            },
        );
        if op == "Search web" {
            assert!(render(&mut a, 120, 40).1.contains("Searching web"));
        }
        event(
            &mut a,
            Event::Result {
                call: op.into(),
                ok,
                detail: detail.into(),
            },
        );
    }
    key(&mut a, Tab);
    let (_, text) = render(&mut a, 120, 40);
    for label in [
        "Search code AGENT_WEB",
        "Read local README.md",
        "✓ Search web",
        "2 results · 320 B",
        "Fetch URL",
        "GitHub profile",
        "✗ Read remote",
        "rate limit reached",
    ] {
        assert!(text.contains(label), "{label}");
    }
}

#[test]
fn rejected_request_shows_input_allowance_separately_from_last_usage() {
    let mut a = app();
    a.usage =
        serde_json::from_str(r#"{"capacity":32000,"used":8960,"rejected":[30582,26880]}"#).unwrap();
    let screen = render(&mut a, 80, 24).1;
    assert!(screen.contains("rejected 30582/26880"));
    assert!(!screen.contains("ctx 28%"));
    a.view = View::Stats;
    let stats = render(&mut a, 120, 40).1;
    assert!(stats.contains("30582 / 26880"));
    assert!(stats.contains("8960"));
}

#[test]
fn stats_separate_reads_writes_and_peak_from_last_context() {
    let mut a = app();
    a.usage = serde_json::from_str(r#"{
        "input":10000, "cached":4200, "cacheWrite":1200,
        "used":16384, "peak":49152, "capacity":65536, "resets":1,
        "lastReset":{"pairs":3,"retainedTokens":3123,"removedTokens":23789,"reason":"repeated_reads"}
    }"#).unwrap();
    a.view = View::Stats;
    for width in [80, 120] {
        let text = render(&mut a, width, 55).1;
        for expected in [
            "4200",
            "1200",
            "4600",
            "25%",
            "75%",
            "Context resets",
            "repeated reads",
            "3123",
            "23789",
        ] {
            assert!(
                text.contains(expected),
                "missing {expected} at width {width}"
            );
        }
    }
}

fn pointer(a: &mut App, x: u16, y: u16, action: u8) {
    use crossterm::event::{MouseButton::Left as Button, MouseEvent, MouseEventKind as Kind};
    a.pointer(MouseEvent {
        column: x,
        row: y,
        kind: match action {
            0 => Kind::Down(Button),
            1 => Kind::Drag(Button),
            _ => Kind::Up(Button),
        },
        modifiers: M::NONE,
    })
}
fn clipboard_text(a: &mut App) -> String {
    let Some(crate::clipboard::Action::Copy(s)) = a.clipboard.take() else {
        panic!("missing copy")
    };
    s
}
fn local(a: &mut App, command: &str) {
    a.paste(command);
    key(a, Enter);
}
#[test]
fn unicode_reverse_selection_survives_stream_and_resize() {
    let mut a = app();
    a.request = 1;
    let t = format!("界e\u{301}👩‍💻 {}tail", "test ".repeat(20));
    a.chat.delta("a".into(), t.clone());
    render(&mut a, 80, 24);
    pointer(&mut a, 74, 4, 0);
    pointer(&mut a, 5, 3, 1);
    pointer(&mut a, 5, 3, 2);
    assert_eq!(render(&mut a, 80, 24).0[(4, 3)].bg, SELECT);
    a.chat.delta("a".into(), " more".into());
    render(&mut a, 160, 50);
    a.key(KeyEvent::new(Char('c'), M::CONTROL));
    assert_eq!(clipboard_text(&mut a), t);
    assert!(!a.quit);
    key(&mut a, Esc);
    assert!(a.chat.selection.is_none());
    pointer(&mut a, 6, 3, 0);
    pointer(&mut a, 8, 3, 2);
    a.key(KeyEvent::new(Char('y'), M::ALT));
    assert_eq!(clipboard_text(&mut a), "e\u{301}👩‍💻");
    pointer(&mut a, 20, 20, 0);
    assert!(a.chat.selection.is_none());
}
#[test]
fn drag_past_viewport_across_code_tools_and_messages() {
    let mut a = app();
    a.request = 1;
    a.chat.user("start".into());
    a.chat
        .delta("a".into(), "```rs\n\tlet x = 1;\n\n    x + 2\n```".into());
    a.chat.tool("id".into(), "Run".into(), "cat log".into());
    a.chat.result("id", false, "error detail".into());
    a.chat.delta("b".into(), "more\n".repeat(60));
    render(&mut a, 80, 24);
    key(&mut a, F(9));
    render(&mut a, 80, 24);
    pointer(&mut a, 4, 3, 0);
    pointer(&mut a, 20, 22, 1);
    for _ in 0..10 {
        a.auto_scroll()
    }
    pointer(&mut a, 20, 22, 2);
    assert_eq!(a.chat.scroll.offset, 10);
    local(&mut a, "/copy selection");
    let s = clipboard_text(&mut a);
    assert!(s.starts_with("start\n\n\tlet x = 1;\n\n    x + 2"), "{s:?}");
    assert!(s.contains("Run cat log\nerror detail") && s.matches("more").count() > 12);
    assert!(!s.contains("USER") && !s.contains("Copy") && !s.contains("ORBIT"));
}
#[test]
fn streamed_demo_matches_final_and_table_widths() {
    use crate::document::{Document, Kind};
    let text = include_str!("markdown.md");
    let mut d = Document::default();
    let mut body = String::new();
    for chunk in text.split_inclusive(' ') {
        body.push_str(chunk);
        d.update(&body);
    }
    let final_doc = Document::markdown(text);
    assert_eq!(d.text(), final_doc.text());
    assert_eq!(d.codes(), final_doc.codes());
    assert_eq!(d.codes().len(), 5);
    assert!(d.text().contains("  • [x] Match"));
    assert!(!d.text().contains("**") && !d.text().contains("```"));
    assert!(
        d.lines
            .iter()
            .any(|l| matches!(l.kind, Kind::Code) && l.spans.spans.len() > 3)
    );
    assert!(
        Document::markdown("```rust\nfn main() {")
            .codes()
            .is_empty()
    );
    let mut a = app();
    a.request = 1;
    a.chat.delta("a".into(), text.into());
    for (w, h) in [
        (80, 24),
        (100, 30),
        (120, 40),
        (160, 50),
        (200, 55),
        (40, 12),
    ] {
        render(&mut a, w, h);
        a.chat.scroll.move_by(isize::MIN);
        let all = a.chat.rows(w as usize - 4, 500, "");
        assert!(all.iter().all(|l| l.width() <= w as usize - 4));
        assert!(all.iter().any(|l| l.to_string().contains("Once")));
        assert!(!all.iter().any(|l| l.to_string().contains("|---")));
        assert!(all.iter().any(|l| l.to_string().contains("Decision")));
    }
}
#[test]
fn search_reveals_nested_matches_and_restores_draft() {
    let mut a = app();
    a.request = 1;
    a.chat.delta(
        "x".into(),
        format!(
            "# First\n## Child\nGate.ask\n{}\n```ts\ngate.ASK()\n```\n# Last",
            "line\n".repeat(70)
        ),
    );
    a.paste("draft");
    render(&mut a, 80, 24);
    key(&mut a, F(9));
    key(&mut a, F(2));
    key(&mut a, Left);
    assert!(!render(&mut a, 80, 24).1.contains("Gate.ask"));
    key(&mut a, Esc);
    a.key(KeyEvent::new(Char('f'), M::CONTROL));
    for c in "gate.ask".chars() {
        key(&mut a, Char(c))
    }
    let (b, text) = render(&mut a, 80, 24);
    assert!(text.contains("1/2") && b.content.iter().any(|c| c.bg == BRAND));
    key(&mut a, Enter);
    assert!(render(&mut a, 80, 24).1.contains("gate.ASK()"));
    a.key(KeyEvent::new(Enter, M::SHIFT));
    assert!(render(&mut a, 80, 24).1.contains("Gate.ask"));
    key(&mut a, Esc);
    assert!(!render(&mut a, 80, 24).1.contains("Gate.ask"));
    assert_eq!(a.edit.text, "draft");
    assert!(a.outgoing.is_empty());
}
#[test]
fn clipboard_formats_command_and_code_controls() {
    let mut a = app();
    key(&mut a, Enter);
    event(
        &mut a,
        Event::Tool {
            call: "ok".into(),
            op: "Run".into(),
            target: "printf 'a && b'".into(),
        },
    );
    event(
        &mut a,
        Event::Result {
            call: "ok".into(),
            ok: true,
            detail: "exit 0".into(),
        },
    );
    let text = "# Title\n\n**answer**\n\n```ts\n    a();\n```\n\n~~~rs\n\tb();\n~~~";
    event(
        &mut a,
        Event::Delta {
            message: "x".into(),
            text: text.into(),
        },
    );
    event(
        &mut a,
        Event::Done {
            summary: "1.00s · 1234↓ 56↑".into(),
        },
    );
    render(&mut a, 120, 40);
    for (cmd, expected) in [
        ("/copy markdown", text),
        ("/copy code 1", "    a();\n"),
        ("/copy code 2", "\tb();\n"),
        ("/copy command", "printf 'a && b'"),
    ] {
        local(&mut a, cmd);
        assert_eq!(clipboard_text(&mut a), expected)
    }
    local(&mut a, "/copy");
    let plain = clipboard_text(&mut a);
    assert!(plain.contains("answer") && !plain.contains("**"));
    local(&mut a, "/copy all");
    assert!(clipboard_text(&mut a).contains("Completed in 1.00s"));
    let n = a.chat.cache.iter().position(|v| v.copy.is_some()).unwrap();
    pointer(&mut a, 110, n as u16 + 2, 0);
    assert_eq!(clipboard_text(&mut a), "    a();\n");
    key(&mut a, F(2));
    key(&mut a, Down);
    a.key(KeyEvent::new(Char('y'), M::ALT));
    assert_eq!(clipboard_text(&mut a), "    a();\n");
}
#[test]
fn references_and_modes_do_not_submit() {
    let mut a = app();
    a.request = 1;
    a.files = vec!["a/main.ts".into(), "b/main.ts".into()];
    a.chat.delta("a".into(), "See main.ts:3".into());
    render(&mut a, 100, 30);
    let offset = a.chat.scroll.offset;
    key(&mut a, F(3));
    assert_eq!(a.preview.as_ref().unwrap().choices.len(), 2);
    key(&mut a, Down);
    key(&mut a, Enter);
    assert!(render(&mut a, 100, 30).1.contains("function finish"));
    a.key(KeyEvent::new(Char('y'), M::ALT));
    assert_eq!(clipboard_text(&mut a), "b/main.ts");
    key(&mut a, Esc);
    assert_eq!(a.chat.scroll.offset, offset);
    for mode in ["compact", "focus", "verbose", "normal"] {
        local(&mut a, &format!("/view {mode}"));
        assert_eq!(format!("{:?}", a.chat.mode).to_lowercase(), mode);
        assert!(render(&mut a, 100, 30).1.contains("See main.ts:3"))
    }
    assert!(a.outgoing.is_empty());
}
#[test]
#[ignore = "manual release performance measurement"]
fn viewport_measurement() {
    for n in [100, 1000] {
        let mut c = Conversation::default();
        for i in 0..n {
            c.delta(
                i.to_string(),
                "Read `src/index.ts` and **compare** visible results.\n".repeat(100),
            )
        }
        let start = Instant::now();
        c.rows(116, 33, "");
        let layout = start.elapsed();
        let start = Instant::now();
        for _ in 0..1000 {
            c.scroll.move_by(-3);
            std::hint::black_box(c.rows(116, 33, ""));
        }
        eprintln!(
            "{n} messages / {} rows, cold {:?}, 1000 cached viewport renders {:?}",
            c.scroll.content,
            layout,
            start.elapsed()
        );
    }
}

#[test]
fn cached_stream_equals_fresh_layout_at_each_line() {
    let mut streamed = Conversation::default();
    let mut raw = String::new();
    for chunk in include_str!("markdown.md").split_inclusive('\n') {
        raw.push_str(chunk);
        streamed.delta("x".into(), chunk.into());
        let mut fresh = Conversation::default();
        fresh.delta("x".into(), raw.clone());
        assert_eq!(
            streamed.rows(76, 500, ""),
            fresh.rows(76, 500, ""),
            "after {chunk:?}"
        );
    }
}
#[test]
fn selection_follows_completed_markup_and_click_count() {
    let mut a = app();
    a.request = 1;
    a.chat.delta("x".into(), "**alpha".into());
    render(&mut a, 80, 24);
    for _ in 0..2 {
        pointer(&mut a, 7, 3, 0);
        pointer(&mut a, 7, 3, 2)
    }
    a.chat.delta("x".into(), "** beta".into());
    render(&mut a, 80, 24);
    assert_eq!(a.chat.collect(a.chat.selection), "alpha");
    pointer(&mut a, 12, 3, 0);
    pointer(&mut a, 12, 3, 2);
    for _ in 0..2 {
        pointer(&mut a, 12, 3, 0);
        pointer(&mut a, 12, 3, 2)
    }
    assert_eq!(a.chat.collect(a.chat.selection), "alpha beta");
}
#[test]
fn markdown_styles_and_lexer_preserve_literals() {
    use crate::document::Document;
    use ratatui::style::Modifier;
    let d = Document::markdown(
        "# Title\n\n**bold** *italic* ~~gone~~ [link](https://example.org) `x && y` \\*text\\*",
    );
    assert_eq!(d.text(), "Title\n\nbold italic gone link x && y *text*");
    assert_eq!(d.lines[0].spans.spans[0].style.fg, Some(BRAND));
    for modifier in [
        Modifier::BOLD,
        Modifier::ITALIC,
        Modifier::CROSSED_OUT,
        Modifier::UNDERLINED,
    ] {
        assert!(
            d.lines[1]
                .spans
                .spans
                .iter()
                .any(|s| s.style.add_modifier.contains(modifier))
        );
    }
    for lang in [
        "rust",
        "typescript",
        "javascript",
        "python",
        "bash",
        "json",
        "yaml",
        "toml",
        "sql",
        "html",
        "css",
        "solidity",
        "diff",
        "unknown",
    ] {
        let source = "  + let name = \"宇宙\" && (x != 32);";
        let row = crate::syntax::highlight(source, lang);
        assert_eq!(row.to_string(), source);
        if !matches!(lang, "diff" | "unknown") {
            assert!(row.spans.len() > 3)
        }
    }
}

#[test]
fn preferences_line_numbers_and_search_paste() {
    let mut a = app();
    a.request = 1;
    a.chat
        .delta("1".into(), "```rust\n    hello();\n```".into());
    key(&mut a, F(5));
    assert!(render(&mut a, 80, 24).1.contains("1      hello();"));
    local(&mut a, "/copy all");
    assert_eq!(clipboard_text(&mut a), "    hello();");
    a.paste("draft");
    a.key(KeyEvent::new(Char('f'), M::CONTROL));
    a.paste("hello\n/exit");
    assert_eq!(a.chat.hits.len(), 1);
    assert!(!a.quit);
    assert_eq!(a.edit.text, "draft");
    key(&mut a, Esc);
    a.edit.take(false);
    let path = std::env::temp_dir().join(format!("orbit-test-{}-ui.json", std::process::id()));
    a.preferences = Some(path.clone());
    a.demo = false;
    local(&mut a, "/view focus");
    local(&mut a, "/width full");
    key(&mut a, F(6));
    let value: serde_json::Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    std::fs::remove_file(path).unwrap();
    assert_eq!(value["mouse"], false);
    assert_eq!(value["view"], "focus");
    assert_eq!(value["width"], usize::MAX);
}

#[test]
fn continuation_phase_estimate_and_cancellation() {
    let mut a = app();
    a.paste("continue");
    key(&mut a, Enter);
    event(
        &mut a,
        Event::Phase {
            label: "Continuing response 1 · waiting for provider".into(),
        },
    );
    event(
        &mut a,
        Event::Usage {
            usage: Usage {
                upcoming: Some(12000),
                reserved: Some(4096),
                capacity: Some(32000),
                ..Default::default()
            },
        },
    );
    let text = render(&mut a, 120, 36).1;
    assert!(text.contains("Continuing response 1"));
    assert!(text.contains("ctx ~12.0k"));
    key(&mut a, Esc);
    assert_eq!(a.execution, Execution::Cancelling);
    event(&mut a, Event::Cancelled);
    assert!(!a.busy());
    assert!(a.phase.is_none());
}

#[test]
fn independent_editor() {
    use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
    for (n, w, h, cap) in [
        (100, 80, 24, 6),
        (1000, 100, 30, 8),
        (100, 120, 40, 10),
        (100, 160, 50, 12),
        (100, 200, 55, 14),
        (100, 200, 60, 15),
    ] {
        let mut a = transcript(300);
        let text = "界👩‍💻\tline\n".repeat(n);
        a.paste(&text);
        render(&mut a, w, h);
        let old = a.chat.scroll.offset;
        assert_eq!(a.edit.area.height, cap);
        let m = MouseEvent {
            column: 7,
            row: a.edit.area.y,
            kind: MouseEventKind::ScrollUp,
            modifiers: M::NONE,
        };
        for _ in 0..400 {
            a.pointer(m)
        }
        render(&mut a, w, h);
        assert_eq!(a.edit.top, 0);
        assert_eq!(a.chat.scroll.offset, old);
        a.pointer(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            ..m
        });
        assert_eq!(a.edit.pos, 3);
        a.key(KeyEvent::new(Down, M::SHIFT));
        let selection = a.edit.selection().unwrap();
        key(&mut a, F(4));
        render(&mut a, 80, 24);
        assert_eq!(a.edit.selection(), Some(selection));
        key(&mut a, Enter);
        assert!(a.outgoing.is_empty());
        a.key(KeyEvent::new(Char('z'), M::CONTROL));
        assert_eq!(a.edit.text, text);
        a.key(KeyEvent::new(Char('y'), M::CONTROL));
        assert_ne!(a.edit.text, text);
        a.key(KeyEvent::new(Char('z'), M::CONTROL));
        key(&mut a, Esc);
        key(&mut a, Enter);
        assert!(matches!(a.outgoing.last(),Some(Command::Submit{text:v,..}) if v==&text));
        let view = render(&mut a, w, h).1;
        assert!(view.contains("Show full prompt"));
    }
}

#[test]
fn diagram_contract() {
    use crate::diagram::Graph;
    for dir in ["TD", "TB", "LR"] {
        let src = format!(
            "flowchart {dir}\nA[\"界\"] -->|fetch| B[(Redis)]\nB -.-> C{{Ready}}\nC --> A\nB --> B\nD[[External]]\nD --> B"
        );
        let g = Graph::parse("mermaid", &src).unwrap();
        assert_eq!((g.nodes.len(), g.edges.len()), (4, 5));
        let d = g.layout(None, false);
        assert_eq!(d.rows, g.layout(None, false).rows);
        let output = d
            .rows
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("\n");
        assert!(output.contains("fetch") && output.contains(if dir == "LR" { "▶" } else { "▼" }));
        assert_eq!(
            d.rows
                .iter()
                .flat_map(|r| &r.spans)
                .filter(|s| s.style.bg == Some(CODE) && s.content.starts_with('┌'))
                .count(),
            4
        );
        assert_eq!(g.relations(None).len(), 5);
    }
    for src in [
        "A -->",
        "click A url",
        "A[X]\nA[Y]",
        "A --> B:::style",
        "A[<script>]",
        "A -->|bad",
    ] {
        assert!(Graph::parse("mermaid", &format!("flowchart TD\n{src}")).is_none())
    }
    assert!(
        Graph::parse(
            "mermaid",
            &format!("flowchart TD\n{}", "A --> B\n".repeat(97))
        )
        .is_none()
    );
    let json = r#"{"version":1,"direction":"TD","nodes":[{"id":"A","label":"test"}],"edges":[{"from":"A","to":"A"}]}"#;
    assert!(Graph::parse("orbit-diagram", json).is_some());
    assert!(
        Graph::parse(
            "orbit-diagram",
            &json.replace("\"to\":\"A\"", "\"to\":\"B\"")
        )
        .is_none()
    )
}
#[test]
fn panels_restore_and_copy() {
    let mut a = app();
    a.request = 1;
    a.chat.delta("1".into(),"# Review\n\n## Data\n\nSee src/index.ts:1-2\n\n|Key|Status|\n|---|---|\n|redis|live|\n\n```mermaid\nflowchart TD\nA --> B\n```".into());
    a.files = vec!["src/index.ts".into()];
    let text = render(&mut a, 120, 40).1;
    assert!(text.contains("Architecture · 2 components"));
    local(&mut a, "/diagram");
    key(&mut a, Tab);
    key(&mut a, Char(' '));
    assert!(render(&mut a, 80, 24).1.contains("status unknown"));
    key(&mut a, Char('y'));
    assert_eq!(clipboard_text(&mut a), "flowchart TD\nA --> B\n");
    key(&mut a, Esc);
    local(&mut a, "/table");
    key(&mut a, Char('m'));
    assert!(clipboard_text(&mut a).contains("|---|---|"));
    key(&mut a, Char('t'));
    assert_eq!(clipboard_text(&mut a), "Key\tStatus\nredis\tlive");
    key(&mut a, Esc);
    a.paste("unfinished draft");
    key(&mut a, F(11));
    assert!(render(&mut a, 160, 50).1.contains("Outline"));
    key(&mut a, Down);
    key(&mut a, Char(' '));
    key(&mut a, Enter);
    assert!(a.chat.destination.is_some());
    render(&mut a, 100, 30);
    key(&mut a, F(3));
    key(&mut a, Enter);
    key(&mut a, Char('y'));
    assert_eq!(clipboard_text(&mut a).split('\n').count(), 2);
    key(&mut a, Esc);
    assert_eq!(a.edit.text, "unfinished draft");
    assert!(a.outgoing.is_empty())
}

#[test]
fn routine_activity_and_limits() {
    let mut a = app();
    key(&mut a, Enter);
    a.chat
        .delta("plan".into(), "I'll inspect the repository.".into());
    a.chat.progress("plan");
    a.chat.tool("1".into(), "Read".into(), "test.rs".into());
    a.chat.result("1", true, "ok".into());
    a.chat.delta(
        "answer".into(),
        "The review contains the word partial.".into(),
    );
    event(
        &mut a,
        Event::Done {
            summary: "2s · 10↓ 2↑".into(),
        },
    );
    let t = render(&mut a, 100, 30).1;
    assert!(
        t.contains("Activity · 2")
            && t.contains("Completed in 2s · execution")
            && t.contains("word partial")
            && !t.contains("I'll inspect")
    );
    key(&mut a, Tab);
    assert!(render(&mut a, 100, 30).1.contains("I'll inspect"));
}

#[test]
fn scenario_buffers() {
    for (w, h) in [(80, 24), (100, 30), (120, 40), (160, 50), (200, 55)] {
        let snapshot = |a: &mut App, name: &str, expected: &str| {
            let text = render(a, w, h).1;
            assert!(text.contains(expected), "{name} {w} {text}");
            if let Some(dir) = std::env::var_os("ORBIT_SNAPSHOTS") {
                let path = std::path::PathBuf::from(dir).join(format!("{name}-{w}x{h}.txt"));
                std::fs::write(
                    path,
                    text.lines()
                        .map(str::trim_end)
                        .collect::<Vec<_>>()
                        .join("\n"),
                )
                .unwrap();
            }
        };
        let mut a = app();
        demo::fixture(&mut a, "long-prompt");
        snapshot(&mut a, "prompt", "100 lines");
        key(&mut a, F(4));
        snapshot(&mut a, "expanded", "Newline");
        assert!(a.outgoing.is_empty());
        let mut a = app();
        demo::initialize(&mut a, false);
        demo::fixture(&mut a, "architecture");
        snapshot(&mut a, "conversation", "Show full prompt");
        assert!(render(&mut a, w, h).1.contains("Activity"));
        pointer(&mut a, 5, 8, 0);
        snapshot(&mut a, "expanded-user", "10. Check");
        a.chat.prompt_toggle(0);
        render(&mut a, w, h);
        key(&mut a, F(11));
        snapshot(&mut a, "outline", "Architecture");
        key(&mut a, Esc);
        render(&mut a, w, h);
        key(&mut a, F(3));
        key(&mut a, Enter);
        snapshot(&mut a, "source", "function finish");
        key(&mut a, Esc);
        local(&mut a, "/diagram");
        snapshot(&mut a, "diagram", "10 components");
        key(&mut a, Right);
        key(&mut a, Down);
        key(&mut a, Tab);
        key(&mut a, Char(' '));
        snapshot(&mut a, "component", "RPC provider");
        key(&mut a, Esc);
        local(&mut a, "/table");
        snapshot(&mut a, "table", "Gateway");
        key(&mut a, Esc);
        let mut a = app();
        demo::fixture(&mut a, "diagrams");
        snapshot(&mut a, "inline", "Architecture");
        local(&mut a, "/diagram");
        snapshot(&mut a, "picker", "Choose");
        key(&mut a, Up);
        key(&mut a, Enter);
        snapshot(&mut a, "fallback", "classDiagram");
        let mut a = app();
        demo::fixture(&mut a, "analytics");
        snapshot(&mut a, "overview", "Input tokens");
        for (name, expected) in [
            ("tokens", "Combined"),
            ("context", "Context growth"),
            ("tools", "duplicates"),
            ("timeline", "tool_use"),
        ] {
            key(&mut a, Tab);
            snapshot(&mut a, name, expected)
        }
        key(&mut a, Esc);
        local(&mut a, "/trace");
        snapshot(&mut a, "trace", "Execution trace");
        key(&mut a, Down);
        key(&mut a, Enter);
        snapshot(&mut a, "request", "First text");
        a.execution = Execution::Working;
        ask(&mut a);
        snapshot(&mut a, "priority", "Esc Deny");
        assert!(a.outgoing.is_empty())
    }
}

#[test]
fn editor_wrapping_draft_and_cut() {
    let mut a = app();
    render(&mut a, 80, 24);
    a.paste("prior\nquestion");
    key(&mut a, Enter);
    a.paste(&format!("{}\nx\n{}", "界".repeat(39), "b".repeat(40)));
    let draft = a.edit.text.clone();
    key(&mut a, Up);
    assert_eq!(a.edit.layout(a.width).x, 1);
    key(&mut a, Up);
    assert_eq!(a.edit.layout(a.width).y, 1);
    key(&mut a, Up);
    assert_eq!(a.edit.layout(a.width).x, 40);
    key(&mut a, Up);
    assert_eq!(a.edit.text, draft);
    a.key(KeyEvent::new(Char('p'), M::ALT));
    assert_eq!(a.edit.text, "prior\nquestion");
    a.key(KeyEvent::new(Char('n'), M::ALT));
    assert_eq!(a.edit.text, draft);
    a.key(KeyEvent::new(Up, M::SHIFT));
    a.key(KeyEvent::new(Char('x'), M::CONTROL));
    assert!(clipboard_text(&mut a).contains('\n'));
    a.key(KeyEvent::new(Char('z'), M::CONTROL));
    assert_eq!(a.edit.text, draft);
    key(&mut a, F(4));
    a.key(KeyEvent::new(Char('s'), M::CONTROL));
    assert!(!a.edit.expanded);
    assert_eq!(a.outgoing.len(), 1);
}

#[test]
fn prompt_actions_and_recovery() {
    let mut a = app();
    a.request = 1;
    let original = "Review the full source\n".repeat(20);
    a.chat.user(original.clone());
    a.paste("pending");
    render(&mut a, 100, 30);
    pointer(&mut a, 81, 2, 0);
    assert_eq!(clipboard_text(&mut a), original);
    pointer(&mut a, 89, 2, 0);
    assert_eq!(a.edit.text, original);
    a.key(KeyEvent::new(Char('z'), M::CONTROL));
    assert_eq!(a.edit.text, "pending");
    pointer(&mut a, 96, 2, 0);
    assert!(a.edit.expanded);
    assert_eq!(a.edit.text, original);
    key(&mut a, Esc);
    key(&mut a, Esc);
    local(&mut a, "/continue");
    assert!(a.outgoing.is_empty());
    assert!(a.edit.text.starts_with("Continue"));
}

#[test]
fn graph_round_trip_and_stable_panning() {
    let json = r#"{"version":1,"direction":"LR","nodes":[{"id":"a","label":"Watch","sources":[{"path":"src/main.rs","start":1,"end":4}]},{"id":"b","type":"database","label":"Store"}],"edges":[{"from":"a","to":"b","label":"commit","status":"unverified"}]}"#;
    let g = crate::diagram::Graph::parse("orbit-diagram", json).unwrap();
    let exported = g.mermaid().unwrap();
    let round = crate::diagram::Graph::parse("mermaid", &exported).unwrap();
    assert_eq!(round.edges[0].status, "unverified");
    assert_eq!(round.edges[0].label, "commit");
    let mut a = app();
    a.request = 1;
    a.chat
        .delta("graph".into(), format!("```orbit-diagram\n{json}\n```"));
    render(&mut a, 100, 30);
    local(&mut a, "/diagram");
    key(&mut a, Tab);
    key(&mut a, Char(' '));
    assert!(render(&mut a, 80, 24).1.contains("src/main.rs:1-4"));
    key(&mut a, Esc);
    a.chat.delta(
        "2".into(),
        "```mermaid\nflowchart LR\nA --> B --> C --> D --> E --> F --> G --> H --> I\n```".into(),
    );
    render(&mut a, 80, 24);
    local(&mut a, "/diagram");
    key(&mut a, Enter);
    let start = render(&mut a, 80, 24).1;
    key(&mut a, Right);
    assert_ne!(start, render(&mut a, 80, 24).1);
    key(&mut a, Left);
    assert_eq!(start, render(&mut a, 80, 24).1);
    assert!(render(&mut a, 160, 50).1.contains("  I  "));
}

#[test]
fn structured_outcome_only() {
    let mut a = app();
    key(&mut a, Enter);
    event(
        &mut a,
        Event::Outcome {
            status: "partial".into(),
            coverage: vec![
                ("Redis".into(), "verified".into()),
                ("Storage".into(), "skipped".into()),
            ],
        },
    );
    event(
        &mut a,
        Event::Done {
            summary: "3s · 2↓ 4↑".into(),
        },
    );
    let view = render(&mut a, 120, 40).1;
    assert!(
        view.contains("◐ Partial")
            && view.contains("Review coverage")
            && !view.contains("○ Storage")
    );
    key(&mut a, Tab);
    assert!(render(&mut a, 120, 40).1.contains("○ Storage"));
    key(&mut a, Enter);
    event(
        &mut a,
        Event::Outcome {
            status: "context_budget".into(),
            coverage: vec![],
        },
    );
    event(
        &mut a,
        Event::Error {
            text: "halted".into(),
        },
    );
    assert!(render(&mut a, 120, 40).1.contains("Context limit reached"));
    assert_eq!(a.outgoing.len(), 2)
}

#[test]
fn quoted_shape_delimiters_and_edge_labels() {
    let source = r#"flowchart TD
    A["Reader [batch]"]
    B[("Store (schema.rs:20-45)")]
    C[("Queue (producer UNVERIFIED)")]
    A -->|"insert (writes.rs:7)"| B
    C -.->|"topic | retry"| A
    B --> C"#;
    let graph = crate::diagram::Graph::parse("mermaid", source).unwrap();
    assert_eq!(graph.nodes[1].kind, "database");
    assert_eq!(graph.nodes[1].label, "Store (schema.rs:20-45)");
    assert_eq!(graph.edges[0].label, "insert (writes.rs:7)");
    assert_eq!(graph.edges[1].label, "topic | retry");
    assert_eq!(graph.edges[1].status, "unverified");
    for bad in [
        r#"A[("oops]"#,
        r#"A[("oops"]"#,
        r#"A -->|"oops| B"#,
        r#"A[("ok")] click B"#,
    ] {
        assert!(crate::diagram::Graph::parse("mermaid", &format!("flowchart TD\n{bad}")).is_none());
    }
}

#[test]
fn tall_saved_diagram_uses_inline_layout() {
    let edges = (0..14)
        .map(|n| format!("T{n} --> T{}", n + 1))
        .collect::<Vec<_>>()
        .join("\n");
    let source = format!(
        "flowchart TD\nT0[(\"Events (source.rs:10)\")]\n{edges}\nT14 -.->|\"{}\"| T0\n",
        "long edge label ".repeat(8)
    );
    let mut a = app();
    a.event(Packet {
        v: 1,
        id: None,
        event: Event::History {
            messages: vec![Message {
                user: false,
                reason: None,
                text: format!("```mermaid\n{source}```"),
            }],
        },
    });
    render(&mut a, 100, 30);
    key(&mut a, F(9));
    let view = render(&mut a, 100, 30).1;
    assert!(
        view.contains("15 components · 15 connections")
            && view.contains("┌")
            && !view.contains("Preview ·"),
        "{view}"
    );
    assert_eq!(
        a.chat
            .cache
            .iter()
            .flat_map(|r| &r.prefix.spans)
            .filter(|s| s.style.bg == Some(CODE) && s.content.starts_with('┌'))
            .count(),
        15
    );
    local(&mut a, "/diagram copy");
    assert_eq!(clipboard_text(&mut a), source);
}

#[test]
fn streamed_architecture_with_groups_breaks_and_narrow_layout() {
    let source = r#"flowchart LR
  FE["Frontend / web<br/>(not read)"] -->|HTTP + Bearer JWT| GW
  subgraph Gateway ["apps/api-gateway (Bun + Elysia)"]
    GW["index.ts :3000<br/>routes/*.ts"]
    AUTH["plugins/auth.ts<br />JWT verify + user lookup"]
  end
  GW --> AUTH
  AUTH -->|"prisma.user.findUnique"| PG[(Postgres)]
  GW -->|"gRPC insecure<br/>default localhost:50051"| US
  subgraph UserSvc ["apps/user-services"]
    US["gRPC UserService :50051<br>Register, Login, ValidateToken, GetUser"]
  end
  US -->|Prisma| PG
  OS["OrderService.ts"] --> ME
  subgraph ME ["apps/matching-engine (Rust)"]
    MEG["gRPC MatchingEngine"] --> OB["in-memory DashMap"]
  end
"#;
    let mut a = app();
    a.request = 1;
    let raw = format!("## Architecture\n\n```Mermaid\n{source}");
    for chunk in raw.split_inclusive('\n') {
        a.chat.delta("graph".into(), chunk.into());
    }
    render(&mut a, 80, 30);
    assert!(
        a.chat
            .docs
            .last()
            .unwrap()
            .lines
            .iter()
            .all(|l| l.graph.is_none())
    );
    a.chat.delta("graph".into(), "```\n\n**Data flow**".into());
    a.chat.finish();
    render(&mut a, 80, 30);
    let (g, _) = a
        .chat
        .docs
        .last()
        .unwrap()
        .lines
        .iter()
        .find_map(|l| l.graph.as_ref())
        .unwrap();
    assert_eq!(g.nodes.len(), 9);
    assert_eq!(g.edges.len(), 7);
    assert_eq!(g.nodes[1].label, "index.ts :3000\nroutes/*.ts");
    assert_eq!(g.edges[3].label, "gRPC insecure default localhost:50051");
    assert_eq!(g.edges[5].to, "ME");
    for width in [80, 200, 100] {
        render(&mut a, width, 30);
        let rows = a
            .chat
            .cache
            .iter()
            .map(|r| r.prefix.to_string())
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            rows.contains("┌")
                && rows.contains("apps/api-gateway")
                && rows.contains("apps/matching-engine"),
            "{rows}"
        );
        assert!(
            !rows.contains("Unsupported") && !rows.contains("<br") && !rows.contains("Preview ·")
        );
    }
    local(&mut a, "/diagram copy");
    assert_eq!(clipboard_text(&mut a), source);
}

#[test]
fn mermaid_group_validation_and_literal_markdown_breaks() {
    use crate::{diagram::Graph, document::Document};
    let src = "%% overview\ngraph TB;\nsubgraph Services\ndirection LR\nsubgraph Workers\napi-gw(Start)-->Q([Queue])\nend\nend";
    assert_eq!(
        Graph::parse("mermaid", src).unwrap().edges[0].from,
        "api-gw"
    );
    let g = Graph::parse(
        "mermaid",
        "flowchart TD\nA -- writes --> B -. retry .-> C ==> D",
    )
    .unwrap();
    assert_eq!(g.edges[0].label, "writes");
    assert_eq!(g.edges[1].status, "unverified");
    for invalid in [
        "end\nA",
        "subgraph X\nA",
        "A[<br/>]",
        "A[x<br onclick=bad>y]",
        "%%{init: {}}%%\nA",
        "subgraph X[<script>]\nA\nend",
    ] {
        assert!(
            Graph::parse("mermaid", &format!("flowchart TD\n{invalid}")).is_none(),
            "{invalid}"
        );
    }
    let d = Document::markdown(
        "> alpha<BR />beta\n\n|Example|Value|\n|---|---|\n|`<br/>`|x<br>y|\n\n~~~text\na<br/>b\n~~~",
    );
    assert!(d.text().contains("│ alpha\n│ beta"), "{}", d.text());
    assert!(d.text().contains("<br/>\tx\ny"), "{}", d.text());
    assert_eq!(d.codes(), ["a<br/>b\n"]);
}

#[test]
fn sequence_after_architecture_in_same_chat() {
    let source = "sequenceDiagram
    actor C as Client
    participant GW as API gateway
    participant DB as Database
    autonumber
    C->>GW: POST /orders
    GW->>+DB: read key:order
    DB-->>-GW: found
    GW->>GW: validate
    alt success
      GW-->>C: accepted
    else failed
      Note over GW,C: retry
      GW-->>C: rejected
    end
";
    let mut a = app();
    a.request = 1;
    a.chat.delta(
        "first".into(),
        "```mermaid\nflowchart TD\nC --> GW\n```".into(),
    );
    a.chat.finish();
    render(&mut a, 100, 30);
    a.chat.user("Explain with a sequence diagram".into());
    for chunk in format!("```mermaid\n{source}```").split_inclusive('\n') {
        a.chat.delta("second".into(), chunk.into());
        render(&mut a, 100, 30);
    }
    a.chat.finish();
    for width in [80, 100, 200] {
        render(&mut a, width, 30);
        let output = a
            .chat
            .cache
            .iter()
            .map(|v| v.prefix.to_string())
            .collect::<Vec<_>>()
            .join("\n");
        for expected in [
            "Architecture · 2 components",
            "Sequence · 3 participants · 6 messages",
            "POST /orders",
            "read key:order",
            "┄",
            "◀",
            "▶",
            "┘",
            "retry",
            "rejected",
        ] {
            assert!(output.contains(expected), "{expected} missing in {output}");
        }
        assert!(output.find("accepted") < output.find("rejected"));
        assert!(!output.contains("unverified"));
    }
    local(&mut a, "/diagram copy");
    assert_eq!(clipboard_text(&mut a), source);
    local(&mut a, "/diagram");
    let picker = render(&mut a, 100, 30).1;
    assert!(
        picker.contains("Architecture") && picker.contains("Sequence"),
        "{picker}"
    );
    key(&mut a, Enter);
    assert!(render(&mut a, 100, 30).1.contains("Sequence  2/2"));
    key(&mut a, Char('s'));
    assert!(render(&mut a, 100, 30).1.contains("sequenceDiagram"));
    key(&mut a, Esc);
    local(&mut a, "/diagram");
    key(&mut a, Up);
    key(&mut a, Enter);
    assert!(render(&mut a, 100, 30).1.contains("Architecture  1/2"));
}

#[test]
fn sequence_boundaries_and_narrow_terminal() {
    use crate::diagram::Graph;
    for invalid in [
        "A->>B",
        "A->>B: <script>",
        "A->>B: call\nend",
        "loop retry\nA->>B: call",
        "participant A as x\nparticipant A as y\nA->>B: call",
        &"A->>B: call\n".repeat(97),
    ] {
        assert!(Graph::parse("mermaid", &format!("sequenceDiagram\n{invalid}")).is_none());
    }
    let graph = Graph::parse(
        "mermaid",
        &format!(
            "sequenceDiagram\n{}B-->>A: done",
            "A->>B: data<br>行\n".repeat(17)
        ),
    )
    .unwrap();
    for w in [32, 40, 80] {
        let d = graph.sequence_layout(w, None, false);
        assert!(d.rows.iter().all(|r| r.width() <= w));
        assert!(d.rows.last().unwrap().to_string().contains("done"));
    }
}

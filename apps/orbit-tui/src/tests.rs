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
        copied(&mut a, "/copy"),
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
    assert_eq!(a.help_scroll.offset, 1);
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

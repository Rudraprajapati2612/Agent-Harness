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
    let top = a.chat.top.unwrap();
    event(
        &mut a,
        Event::Delta {
            message: "1".into(),
            text: "two\n".repeat(80),
        },
    );
    assert!(render(&mut a, 80, 24).1.contains("More below"));
    assert_eq!(a.chat.top, Some(top));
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

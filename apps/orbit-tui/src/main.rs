mod agent;
mod analytics;
mod app;
mod art;
mod auth;
mod clipboard;
mod conversation;
mod demo;
mod diagram;
mod diff;
mod document;
mod editor;
mod interaction;
mod layout;
mod panels;
mod protocol;
mod syntax;
mod theme;
mod ui;
use app::*;
use crossterm::{cursor::Show, event::*, execute, terminal::*};
use futures_util::StreamExt;
use protocol::{Command, clean};
use ratatui::prelude::*;
use std::{
    env,
    io::{self, stdout},
    task::Poll::Ready,
    time::{Duration, Instant},
};
use tokio::sync::mpsc;

fn enable_mouse() -> io::Result<()> {
    // Request button, drag and wheel reports and SGR coordinates. Crossterm's
    // full capture also requests every pointer movement, including hover.
    #[cfg(unix)]
    {
        execute!(
            stdout(),
            crossterm::style::Print("\x1b[?1000h\x1b[?1002h\x1b[?1006h")
        )
    }
    #[cfg(not(unix))]
    {
        execute!(stdout(), EnableMouseCapture)
    }
}

struct Guard;
impl Drop for Guard {
    fn drop(&mut self) {
        let _ = execute!(
            stdout(),
            Show,
            DisableBracketedPaste,
            DisableMouseCapture,
            LeaveAlternateScreen
        );
        let _ = disable_raw_mode();
    }
}
async fn terminate() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        let mut term = signal(SignalKind::terminate()).unwrap();
        let mut hup = signal(SignalKind::hangup()).unwrap();
        tokio::select! {_=term.recv()=>{},_=hup.recv()=>{},_=tokio::signal::ctrl_c()=>{}}
    }
    #[cfg(not(unix))]
    let _ = tokio::signal::ctrl_c().await;
}
#[tokio::main]
async fn main() -> io::Result<()> {
    let mut a = App::default();
    a.load_preferences();
    let mut animate = true;
    let mut empty = false;
    let args: Vec<_> = env::args().skip(1).collect();
    match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["auth", "login"] => return auth::update(true),
        ["auth", "logout"] => return auth::update(false),
        ["auth", "status"] => return agent::diagnose(false).await,
        ["doctor"] => return agent::diagnose(true).await,
        _ => {}
    }
    let mut long = false;
    let mut markdown = false;
    let mut fixture = None;
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--mouse" => a.mouse.capture = true,
            "--no-mouse" => a.mouse.capture = false,
            "--no-scrollbar" => a.hide_scrollbar = true,
            "--scroll-rows" => {
                a.mouse.speed = args
                    .next()
                    .and_then(|v| v.parse::<isize>().ok())
                    .filter(|n| *n > 0)
                    .ok_or_else(|| {
                        io::Error::new(
                            io::ErrorKind::InvalidInput,
                            "--scroll-rows requires a positive integer",
                        )
                    })?;
            }
            "--scenario" => {
                a.demo = true;
                match args.next().as_deref() {
                    Some("markdown") => markdown = true,
                    Some("long-conversation") => long = true,
                    Some(name @ ("long-prompt" | "diagrams" | "architecture" | "analytics")) => {
                        fixture = Some(name.to_string())
                    }
                    _ => return Err(io::Error::other("Unknown scenario · see orbit --help")),
                }
            }
            "--demo" => a.demo = true,
            "--no-animations" => animate = false,
            "--demo-empty" => {
                empty = true;
                a.demo = true
            }
            "--version" => {
                println!("Orbit v0.1.0");
                return Ok(());
            }
            _ => {
                println!(
                    "orbit [--demo | --demo-empty] [--no-animations] [--mouse | --no-mouse] [--scroll-rows N] [--no-scrollbar] [--version]\norbit --demo --scenario markdown|long-conversation|long-prompt|architecture|diagrams|analytics\norbit auth login|status|logout\norbit doctor"
                );
                return Ok(());
            }
        }
    }
    let mono = env::var_os("NO_COLOR").is_some_and(|s| !s.is_empty());
    let limited = env::var("TERM").is_ok_and(|s| matches!(s.as_str(), "linux" | "vt100" | "dumb"));
    let (tx, rx) = mpsc::channel(32);
    let (events, mut incoming) = mpsc::channel(256);
    let demo = a.demo;
    let worker = if demo {
        demo::initialize(&mut a, empty);
        if let Some(name) = fixture {
            demo::fixture(&mut a, &name)
        } else if markdown {
            a.paste(demo::MARKDOWN);
            a.key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        } else if long {
            demo::long_conversation(&mut a);
        }
        tokio::spawn(async move {
            demo::run(rx, events).await;
            Ok(())
        })
    } else {
        let root = env::current_dir()?;
        a.workspace = clean(
            &env::var_os("HOME")
                .and_then(|home| root.strip_prefix(home).ok())
                .map_or_else(
                    || root.display().to_string(),
                    |p| format!("~/{}", p.display()),
                ),
        );
        a.model = "…".into();
        a.mode = "Agent".into();
        tx.send(Command::Initialize).await.unwrap();
        tokio::spawn(agent::run(rx, events))
    };
    let mut metadata = tokio::spawn(async move {
        if demo {
            None
        } else {
            Some(agent::metadata().await)
        }
    });
    let mut files = tokio::spawn(async move {
        if demo {
            None
        } else {
            Some(agent::files().await)
        }
    });
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        drop(Guard);
        hook(info)
    }));
    enable_raw_mode()?;
    let guard = Guard;
    execute!(stdout(), EnterAlternateScreen, EnableBracketedPaste)?;
    let mut mouse = a.mouse.capture;
    if mouse {
        enable_mouse()?;
    }
    let links = env::var("ORBIT_OSC8").as_deref() == Ok("1");
    let mut terminal = Terminal::new(CrosstermBackend::new(stdout()))?;
    // Crossterm 0.28 keeps the first pending poll's waker until input arrives.
    // Use poll! for both buffered reads below. now_or_never registers a no-op
    // waker and can leave an idle UI asleep on the next key or wheel event.
    let mut keys = EventStream::new().peekable();
    let start = Instant::now();
    let mut indexed = false;
    let mut git = false;
    let signal = terminate();
    tokio::pin!(signal);
    let mut worker = worker;
    let mut disconnected = false;
    let mut clipboard = tokio::task::JoinSet::new();
    while !a.quit {
        // Drain already buffered input before exposing a fresh decision.
        if a.permission.as_ref().is_some_and(|p| p.visible.is_none()) {
            while let Ready(Some(Ok(event))) = futures_util::poll!(keys.next()) {
                match event {
                    Event::Key(k) if k.kind != KeyEventKind::Release => a.key(k),
                    Event::Mouse(m) => a.pointer(m),
                    _ => {}
                }
            }
        }
        if let Some(path) = a.external.take()
            && a.permission.is_none()
            && !a.busy()
            && !demo
        {
            if let Some(editor) = env::var_os("VISUAL").or_else(|| env::var_os("EDITOR")) {
                drop(Guard);
                let result = std::process::Command::new(editor).arg(path).status();
                enable_raw_mode()?;
                execute!(stdout(), EnterAlternateScreen, EnableBracketedPaste)?;
                if mouse {
                    enable_mouse()?
                }
                terminal.clear()?;
                if !result.is_ok_and(|v| v.success()) {
                    a.notify("Editor failed · set VISUAL to an executable path")
                }
            } else {
                a.notify("Set VISUAL or EDITOR first")
            }
        }
        if mouse != a.mouse.capture {
            mouse = a.mouse.capture;
            if mouse {
                enable_mouse()?;
            } else {
                execute!(stdout(), DisableMouseCapture)?;
            }
        }
        for cmd in a.outgoing.drain(..) {
            let _ = tx.send(cmd).await;
        }
        if a.quit {
            break;
        }
        if let Some(action) = a.clipboard.take() {
            if clipboard.is_empty() {
                clipboard.spawn(clipboard::run(action));
            } else {
                a.banner = "Clipboard busy".into()
            }
        }
        if a.flash
            .as_ref()
            .is_some_and(|(_, until)| Instant::now() >= *until)
        {
            a.flash = None
        }
        let deadline = a.flash.as_ref().map(|(_, t)| *t);
        let frame = terminal.draw(|f| {
            ui::draw(
                f,
                &mut a,
                if animate {
                    start.elapsed().as_secs_f64()
                } else {
                    0.
                },
            );
            if mono || limited {
                theme::fallback(f.buffer_mut(), mono)
            }
        })?;
        // Keep OSC sequences out of Ratatui's cell width calculations.
        // Repaint only the verified preview title, with an explicit end.
        if links
            && a.permission.is_none()
            && let Some(p) = &a.preview
            && let Some(uri) = &p.link
            && frame.area.height >= 12
            && frame.area.width >= 36
        {
            use crossterm::{
                cursor::{RestorePosition, SavePosition},
                style::Print,
            };
            use unicode_width::UnicodeWidthStr;
            let end =
                (frame.area.width - 2).min(2 + p.choices[p.index].0.width().min(65530) as u16);
            let mut col = 2;
            let cells = (2..end).filter_map(|x| {
                let cell = &frame.buffer[(x, 3)];
                if x < col {
                    return None;
                }
                col = x + cell.symbol().width() as u16;
                Some((x, 3, cell))
            });
            let mut backend = CrosstermBackend::new(stdout());
            execute!(
                stdout(),
                SavePosition,
                Print(format!("\x1b]8;;{uri}\x1b\\"))
            )?;
            let result = backend.draw(cells);
            execute!(stdout(), Print("\x1b]8;;\x1b\\"), RestorePosition)?;
            result?;
        }
        let active =
            a.view == View::Main && a.permission.is_none() && (a.busy() || animate && a.welcome());
        tokio::select! {
            _ = &mut signal => break,
            _=tokio::time::sleep_until(deadline.unwrap_or_else(Instant::now).into()),if deadline.is_some()=>a.flash=None,
            _=tokio::time::sleep(Duration::from_millis(55)),if a.drag_edge.is_some()=>a.auto_scroll(),
            Some(result)=clipboard.join_next(),if !clipboard.is_empty()=>match result{
                Ok(clipboard::Outcome::Text(text))=>a.paste(&text),
                Ok(clipboard::Outcome::Banner(msg))=>a.notify(msg),
                Err(_)=>a.banner="Clipboard unavailable".into(),
            },
            _ = tokio::time::sleep(Duration::from_millis(if animate {90} else {1000})), if active => {},
            result = &mut metadata, if !git => {
                git = true;
                if let Ok(Some((branch, changes))) = result {
                    a.branch = branch;
                    a.changes = changes;
                }
            },
            result = &mut files, if !indexed => {
                indexed = true;
                if let Ok(Some(paths)) = result {
                    a.files = paths;
                    if a.mention.is_some() { a.filter(); }
                }
            },
            packet = incoming.recv(), if !disconnected => {
                if let Some(p) = packet {
                    a.event(p);
                    for _ in 0..127 {
                        let Ok(p) = incoming.try_recv() else {break};
                        a.event(p);
                    }
                } else {
                    disconnected = true;
                    let msg = match (&mut worker).await {
                        Ok(Err(s)) => s,
                        _ => "Orbit harness stopped. Restart Orbit."
                    };
                    a.offline(msg);
                }
            },
            key = keys.next() => match key {
                Some(Ok(Event::Key(k))) if k.kind != KeyEventKind::Release => a.key(k),
                Some(Ok(Event::Paste(t))) => a.paste(&t),
                Some(Ok(Event::Mouse(m))) => {
                    a.pointer(m);
                    // Combine only consecutive wheel reports, yielding to the
                    // worker after a bounded burst without consuming other input.
                    for _ in 1..32 {
                        let next = futures_util::poll!(std::pin::Pin::new(&mut keys).peek());
                        if !matches!(next, Ready(Some(Ok(Event::Mouse(MouseEvent{kind:MouseEventKind::ScrollUp|MouseEventKind::ScrollDown,..}))))) {
                            break;
                        }
                        if let Some(Ok(Event::Mouse(m))) = keys.next().await { a.pointer(m); }
                    }
                }
                None | Some(Err(_)) => break,
                _ => {}
            }
        }
    }
    drop(guard);
    if !disconnected {
        let _ = tx.try_send(Command::Shutdown);
        drop(tx);
        drop(incoming);
        if tokio::time::timeout(Duration::from_secs(2), &mut worker)
            .await
            .is_err()
        {
            worker.abort()
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;

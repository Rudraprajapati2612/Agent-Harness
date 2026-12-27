mod agent;
mod app;
mod art;
mod auth;
mod clipboard;
mod conversation;
mod demo;
mod diff;
mod editor;
mod protocol;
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

fn enable_wheel() -> io::Result<()> {
    // Only request button/wheel reports and SGR coordinates. Crossterm's
    // full capture also requests every pointer movement, including hover.
    #[cfg(unix)]
    {
        execute!(stdout(), crossterm::style::Print("\x1b[?1000h\x1b[?1006h"))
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
            "--scenario" if args.next().as_deref() == Some("long-conversation") => {
                a.demo = true;
                long = true;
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
                    "orbit [--demo | --demo-empty] [--no-animations] [--mouse | --no-mouse] [--scroll-rows N] [--no-scrollbar] [--version]\norbit --demo --scenario long-conversation\norbit auth login|status|logout\norbit doctor"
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
        if long {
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
        enable_wheel()?;
    }
    let mut terminal = Terminal::new(CrosstermBackend::new(stdout()))?;
    // Crossterm 0.28 keeps the first pending poll's waker until input arrives.
    // Use poll! for both buffered reads below. now_or_never registers a no-op
    // waker and can leave an idle UI asleep on the next key or wheel event.
    let mut keys = EventStream::new()
        .filter(|event| {
            let ignore = matches!(event,Ok(Event::Mouse(mouse))
            if !matches!(mouse.kind,MouseEventKind::ScrollUp|MouseEventKind::ScrollDown));
            std::future::ready(!ignore)
        })
        .peekable();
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
                    Event::Mouse(m) => a.wheel(m.kind),
                    _ => {}
                }
            }
        }
        if mouse != a.mouse.capture {
            mouse = a.mouse.capture;
            if mouse {
                enable_wheel()?;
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
        terminal.draw(|f| {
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
        let active =
            a.view == View::Main && a.permission.is_none() && (a.busy() || animate && a.welcome());
        tokio::select! {
            _ = &mut signal => break,
            Some(result)=clipboard.join_next(),if !clipboard.is_empty()=>match result{
                Ok(clipboard::Outcome::Text(text))=>a.paste(&text),
                Ok(clipboard::Outcome::Banner(msg))=>a.banner=msg.into(),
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
                    a.wheel(m.kind);
                    // Combine only consecutive wheel reports, yielding to the
                    // worker after a bounded burst without consuming other input.
                    for _ in 1..32 {
                        let next = futures_util::poll!(std::pin::Pin::new(&mut keys).peek());
                        if !matches!(next, Ready(Some(Ok(Event::Mouse(_))))) {
                            break;
                        }
                        if let Some(Ok(Event::Mouse(m))) = keys.next().await { a.wheel(m.kind); }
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

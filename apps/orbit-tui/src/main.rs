mod agent;
mod app;
mod art;
mod conversation;
mod demo;
mod diff;
mod editor;
mod protocol;
mod theme;
mod ui;
use app::*;
use crossterm::{cursor::Show, event::*, execute, terminal::*};
use futures_util::{FutureExt, StreamExt};
use protocol::{Command, clean};
use ratatui::prelude::*;
use std::{
    env,
    io::{self, stdout},
    time::{Duration, Instant},
};
use tokio::sync::mpsc;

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
    for arg in env::args().skip(1) {
        match arg.as_str() {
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
                println!("orbit [--demo | --demo-empty] [--no-animations] [--version]");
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
    execute!(
        stdout(),
        EnterAlternateScreen,
        EnableBracketedPaste,
        EnableMouseCapture
    )?;
    let mut terminal = Terminal::new(CrosstermBackend::new(stdout()))?;
    let mut keys = EventStream::new().filter(|event|std::future::ready(!matches!(event,Ok(Event::Mouse(mouse)) if !matches!(mouse.kind,MouseEventKind::ScrollUp|MouseEventKind::ScrollDown))));
    let start = Instant::now();
    let mut indexed = false;
    let mut git = false;
    let signal = terminate();
    tokio::pin!(signal);
    let mut worker = worker;
    let mut disconnected = false;
    while !a.quit {
        // Drain already buffered input before exposing a fresh decision.
        if a.permission.as_ref().is_some_and(|p| p.visible.is_none()) {
            while let Some(Some(Ok(event))) = keys.next().now_or_never() {
                if let Event::Key(k) = event {
                    a.key(k)
                }
            }
        }
        for cmd in a.outgoing.drain(..) {
            let _ = tx.send(cmd).await;
        }
        if a.quit {
            break;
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
                Some(Ok(Event::Mouse(m))) if a.permission.is_none() && a.view == View::Main => match m.kind {
                    MouseEventKind::ScrollUp => a.chat.scroll(-3),
                    MouseEventKind::ScrollDown => a.chat.scroll(3),
                    _ => {}
                },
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

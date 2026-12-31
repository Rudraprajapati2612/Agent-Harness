use crate::protocol::*;
use std::{env, path::PathBuf, process::Stdio};
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    process::Command as Process,
    sync::mpsc::{Receiver, Sender},
    time::{Duration, timeout},
};

fn harness() -> Option<PathBuf> {
    if let Some(path) = env::var_os("ORBIT_HARNESS") {
        return std::fs::canonicalize(path).ok();
    }
    let exe = env::current_exe().ok()?;
    exe.ancestors()
        .filter(|p| p.ends_with("apps/orbit-tui"))
        .map(|p| p.join("../anthropic/src/orbit.ts"))
        .chain(crate::auth::directory().ok().map(|p| p.join("harness.ts")))
        .find_map(|p| p.canonicalize().ok())
}
pub async fn run(mut rx: Receiver<Command>, tx: Sender<Packet>) -> Result<(), &'static str> {
    let entry = harness().ok_or("Set ORBIT_HARNESS to apps/anthropic/src/orbit.ts")?;
    let config = crate::auth::directory().map_err(|_| "Set HOME or XDG_CONFIG_HOME")?;
    let mut child = Process::new("bun")
        .args(["--no-env-file", "--no-install", "--config=/dev/null"])
        .env("ORBIT_CONFIG_DIR", config)
        .env("ORBIT_UI_EVENTS", "1")
        .env(
            "ORBIT_DEVELOPMENT",
            if cfg!(debug_assertions) { "1" } else { "0" },
        )
        .arg(&entry)
        .env(
            "ORBIT_ROOT",
            env::current_dir().map_err(|_| "Workspace inaccessible")?,
        )
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|_| "Cannot launch Bun. Install bun and run bun install.")?;
    // Never forward untrusted stderr bytes, even across chunk boundaries.
    // Drain concurrently so a full pipe cannot block stdout or cancellation.
    let mut errors = child.stderr.take().unwrap();
    let mut drain = tokio::spawn(async move {
        let mut buf = [0u8; 4096];
        let mut last = None;
        while let Ok(n) = errors.read(&mut buf).await {
            if n == 0 {
                break;
            }
            if let Some(category) = diagnostic(&buf[..n]) {
                last = Some(category);
            }
        }
        last
    });
    let mut input = child.stdin.take().unwrap();
    let mut output = BufReader::new(child.stdout.take().unwrap()).lines();
    let result = loop {
        tokio::select! {
            line=output.next_line()=>match line{
                Ok(Some(raw))=>{
                    let Ok(p)=serde_json::from_str::<Packet>(&raw)else{break Err("Invalid harness message. Check protocol version.")};
                    if p.v!=1{break Err("Unsupported Orbit protocol version")}
                    if tx.send(p).await.is_err(){break Ok(())}
                },
                _=>break Err("Harness disconnected. Check Bun, bun install and ripgrep, then restart.")
            },
            cmd=rx.recv()=>{
                let cmd=cmd.unwrap_or(Command::Shutdown);
                let mut v=serde_json::to_value(&cmd).unwrap();v["v"]=1.into();
                if input.write_all(format!("{v}\n").as_bytes()).await.is_err(){break Err("Harness input closed. Restart Orbit.")}
                if cmd==Command::Shutdown{break Ok(())}
            }
        }
    };
    drop(input);
    if timeout(Duration::from_secs(1), child.wait()).await.is_err() {
        let _ = child.kill().await;
    }
    let detail = timeout(Duration::from_millis(250), &mut drain).await;
    drain.abort();
    if matches!(result,Err(msg) if msg.starts_with("Harness disconnected"))
        && let Ok(Ok(Some(msg))) = detail
    {
        return Err(msg);
    }
    result
}
fn diagnostic(bytes: &[u8]) -> Option<&'static str> {
    let text = String::from_utf8_lossy(bytes).to_ascii_lowercase();
    if text.contains("context_budget") {
        Some("Harness context exhausted. Check the context budget and diagnostics.")
    } else if text.contains("401") || text.contains("403") {
        Some("Provider rejected access. Check orbit auth status.")
    } else if text.contains("timeout") || text.contains("econn") {
        Some("Harness network failure. Check connectivity and retry.")
    } else if text.contains("cannot find") || text.contains("module not found") {
        Some("Harness module missing. Run bun install and restart.")
    } else if text.contains("error") || text.contains("panic") {
        Some("Harness runtime error. Check Bun and the harness installation.")
    } else {
        None
    }
}
pub async fn metadata() -> (String, (usize, usize)) {
    let git = |args: &'static [&'static str]| async move {
        Process::new("git")
            .args(args)
            .env("GIT_OPTIONAL_LOCKS", "0")
            .kill_on_drop(true)
            .output()
            .await
            .ok()
            .filter(|o| o.status.success())
            .map(|o| {
                clean(&String::from_utf8_lossy(&o.stdout))
                    .trim()
                    .to_string()
            })
    };
    let branch = match git(&["symbolic-ref", "--quiet", "--short", "HEAD"]).await {
        Some(b) => b,
        None => git(&["rev-parse", "--short", "HEAD"])
            .await
            .map_or("—".into(), |b| format!("detached {b}")),
    };
    let mut n = (0, 0);
    if let Some(out) = git(&["-c", "core.fsmonitor=false", "status", "--porcelain"]).await {
        for l in out.lines() {
            if l.starts_with("??") || l.starts_with("A") {
                n.0 += 1
            } else {
                n.1 += 1
            }
        }
    }
    (branch, n)
}
pub async fn files() -> Vec<String> {
    let Ok(mut child) = Process::new("rg")
        .args([
            "--files",
            "--no-config",
            "--no-require-git",
            "-g",
            "!*.pem",
            "-g",
            "!*.key",
            "-g",
            "!target",
            "-g",
            "!node_modules",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
    else {
        return vec![];
    };
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
    let mut files = vec![];
    while let Ok(Some(path)) = lines.next_line().await {
        files.push(clean(&path));
        if files.len() == 50000 {
            break;
        }
    }
    files
}

pub async fn diagnose(full: bool) -> std::io::Result<()> {
    let config = crate::auth::directory()?.join(".env");
    if full {
        println!(
            "Orbit v{} · Rust client available",
            env!("CARGO_PKG_VERSION")
        );
        let bun = Process::new("bun")
            .args(["--no-env-file", "--config=/dev/null", "--version"])
            .output()
            .await;
        println!(
            "Bun  {}",
            if bun.is_ok_and(|r| r.status.success()) {
                "available"
            } else {
                "missing"
            }
        );
        println!(
            "Harness  {}",
            harness().map_or("missing".into(), |p| clean(&p.display().to_string()))
        );
        println!(
            "Workspace  {}",
            clean(&env::current_dir()?.display().to_string())
        );
    }
    println!("Configuration  {}", clean(&config.display().to_string()));
    let (commands, rx) = tokio::sync::mpsc::channel(2);
    let (tx, mut reply) = tokio::sync::mpsc::channel(4);
    let mut task = tokio::spawn(run(rx, tx));
    let _ = commands.send(Command::Diagnose { probe: full }).await;
    let packet = timeout(Duration::from_secs(5), reply.recv()).await;
    let _ = commands.try_send(Command::Shutdown);
    drop(reply);
    let reason = timeout(Duration::from_secs(2), &mut task).await;
    if let Ok(Some(Packet {
        event:
            Event::Diagnostics {
                provider,
                model,
                credential,
                workspace,
                permissions,
                web,
            },
        ..
    })) = packet
    {
        if full {
            if std::path::Path::new(&workspace) != env::current_dir()?.canonicalize()? {
                return Err(std::io::Error::other("Harness workspace mismatch"));
            }
            println!(
                "Harness connectivity  connected · JSONL v1\nModel  {}\nPermissions  {}",
                clean(&model),
                clean(&permissions)
            );
            if let Some(w) = web {
                println!(
                    "Web search  {} (configuration)\nWeb fetch  {} (configuration)\nFirecrawl  {} (authentication unverified)\nGitHub API  {} (live rate probe)\nRegistered web tools  {}",
                    clean(&w.search),
                    clean(&w.fetch),
                    clean(&w.firecrawl),
                    clean(&w.github),
                    clean(&w.tools)
                );
            }
        }
        println!(
            "Provider  {}\nAICREDITS_API_KEY  {}\nAuthentication  unverified (no provider request)",
            clean(&provider),
            clean(&credential)
        );
        Ok(())
    } else {
        task.abort();
        let msg = match reason {
            Ok(Ok(Err(s))) => s,
            _ => "No compatible response. Check Bun and ORBIT_HARNESS.",
        };
        Err(std::io::Error::other(format!(
            "Harness disconnected. {msg}"
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stderr_never_echoes_credentials() {
        for line in [
            "Error: API_KEY=private",
            "401 Authorization: Bearer private",
            "ECONNRESET private",
            "context_budget private",
        ] {
            assert!(!diagnostic(line.as_bytes()).unwrap().contains("private"));
        }
        assert!(diagnostic(b"private").is_none());
    }
}

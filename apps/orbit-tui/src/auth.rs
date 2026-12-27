use crossterm::{
    event::{
        self, DisableBracketedPaste, EnableBracketedPaste, Event, KeyCode, KeyEventKind,
        KeyModifiers,
    },
    execute, terminal,
};
use std::{
    env, fs,
    io::{self, IsTerminal, Write},
    path::{Path, PathBuf},
};

pub fn directory() -> io::Result<PathBuf> {
    let base = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| {
            env::home_dir()
                .filter(|p| p.is_absolute())
                .map(|p| p.join(".config"))
        })
        .ok_or_else(|| io::Error::other("Set HOME or an absolute XDG_CONFIG_HOME"))?;
    Ok(base.join("orbit"))
}

struct Hidden;
impl Drop for Hidden {
    fn drop(&mut self) {
        let _ = execute!(io::stderr(), DisableBracketedPaste);
        let _ = terminal::disable_raw_mode();
        eprintln!();
    }
}
fn prompt() -> io::Result<String> {
    if !io::stdin().is_terminal() {
        return Err(io::Error::other("Login requires an interactive terminal"));
    }
    terminal::enable_raw_mode()?;
    let _guard = Hidden;
    execute!(io::stderr(), EnableBracketedPaste)?;
    eprint!("AI Credits API key (hidden): ");
    io::stderr().flush()?;
    let mut value = String::new();
    loop {
        match event::read()? {
            Event::Paste(text) => value.push_str(text.trim()),
            Event::Key(k) if k.kind != KeyEventKind::Release => match k.code {
                KeyCode::Enter => break,
                KeyCode::Esc => return Err(io::Error::other("Login cancelled")),
                KeyCode::Char('c' | 'd') if k.modifiers.contains(KeyModifiers::CONTROL) => {
                    return Err(io::Error::other("Login cancelled"));
                }
                KeyCode::Backspace => {
                    value.pop();
                }
                KeyCode::Char(c) if !k.modifiers.contains(KeyModifiers::CONTROL) => value.push(c),
                _ => {}
            },
            _ => {}
        }
    }
    if value.is_empty()
        || value.len() > 4096
        || !value
            .bytes()
            .all(|c| c.is_ascii_graphic() && !matches!(c, b'\'' | b'"' | b'\\' | b'#' | b'`'))
    {
        return Err(io::Error::other(
            "Expected a single API key without quotes or whitespace",
        ));
    }
    Ok(value)
}

fn rewrite(path: &Path, key: Option<&str>) -> io::Result<()> {
    if path.is_symlink() {
        return Err(io::Error::other("Refusing credential file symlink"));
    }
    let old = match fs::read_to_string(path) {
        Ok(s) => s,
        Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e),
    };
    let mut body = String::new();
    for line in old.lines() {
        let l = line.trim_start();
        let l = l
            .strip_prefix("export")
            .filter(|s| s.starts_with(char::is_whitespace))
            .unwrap_or(l)
            .trim_start();
        if l.split_once(['=', ':'])
            .is_some_and(|(name, _)| name.trim() == "AICREDITS_API_KEY")
        {
            continue;
        }
        body.push_str(line);
        body.push('\n');
    }
    if let Some(key) = key {
        body.push_str("AICREDITS_API_KEY=");
        body.push_str(key);
        body.push('\n')
    }
    if key.is_none() && old == body {
        return Ok(());
    }
    let parent = path.parent().unwrap();
    let mut dir = fs::DirBuilder::new();
    let mut options = fs::OpenOptions::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
        dir.mode(0o700);
        options.mode(0o600);
    }
    dir.recursive(true).create(parent)?;
    let tmp = parent.join(format!(".credentials-{}", std::process::id()));
    let mut f = options.write(true).create_new(true).open(&tmp)?;
    let result = f
        .write_all(body.as_bytes())
        .and_then(|_| f.sync_all())
        .and_then(|_| fs::rename(&tmp, path));
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}
pub fn update(login: bool) -> io::Result<()> {
    let file = directory()?.join(".env");
    let key = login.then(prompt).transpose()?;
    rewrite(&file, key.as_deref())?;
    if login {
        println!(
            "Saved AI Credits key to {}. Authentication unverified.",
            file.display()
        )
    } else {
        println!(
            "Removed saved AI Credits key. Exported and development credentials are unchanged."
        )
    }
    if env::var("AICREDITS_API_KEY").is_ok_and(|v| !v.trim().is_empty()) {
        println!("An exported AICREDITS_API_KEY takes priority.")
    }
    Ok(())
}

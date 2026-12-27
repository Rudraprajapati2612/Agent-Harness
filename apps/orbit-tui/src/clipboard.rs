use crate::protocol::plain;
use std::{env, process::Stdio, time::Duration};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    process::Command,
    time::timeout,
};

#[derive(Default)]
pub struct Copies {
    pub response: String,
    pub code: String,
    pub error: String,
    shell: bool,
    partial: Option<(String, String)>,
}
impl Copies {
    pub fn start(&mut self, prompt: &str) {
        self.shell = prompt.starts_with('!');
        self.partial = None
    }
    pub fn delta(&mut self, id: &str, text: &str) {
        if self.shell {
            return;
        }
        if self.partial.as_ref().is_none_or(|(last, _)| last != id) {
            self.partial = Some((id.into(), String::new()))
        }
        if let Some((_, body)) = &mut self.partial {
            body.push_str(text)
        }
    }
    pub fn finish(&mut self) {
        if let Some((_, body)) = self.partial.take() {
            self.completed(&body)
        }
    }
    pub fn completed(&mut self, body: &str) {
        self.response = plain(body);
        let mut open = None;
        let mut code = String::new();
        for line in self.response.split_inclusive('\n') {
            let l = line.trim_start();
            if let Some(fence) = open {
                if l.trim_end() == fence {
                    self.code = std::mem::take(&mut code);
                    open = None
                } else {
                    code.push_str(line)
                }
            } else if l.starts_with("```") || l.starts_with("~~~") {
                open = Some(&l[..3]);
            }
        }
    }
}

pub enum Action {
    Copy(String),
    Paste,
}
pub enum Outcome {
    Banner(&'static str),
    Text(String),
}

async fn invoke(tool: &str, args: &[&str], action: &Action) -> std::io::Result<Outcome> {
    let copy = matches!(action, Action::Copy(_));
    let mut child = Command::new(tool)
        .args(args)
        .stdin(if copy { Stdio::piped() } else { Stdio::null() })
        .stdout(if copy { Stdio::null() } else { Stdio::piped() })
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()?;
    let outcome = match action {
        Action::Copy(text) => {
            child
                .stdin
                .take()
                .unwrap()
                .write_all(text.as_bytes())
                .await?;
            Outcome::Banner("Copied to clipboard")
        }
        Action::Paste => {
            let mut data = String::new();
            child
                .stdout
                .take()
                .unwrap()
                .take(4_194_305)
                .read_to_string(&mut data)
                .await?;
            if data.len() > 4_194_304 {
                return Ok(Outcome::Banner(
                    "Clipboard exceeds 4 MiB. Use native terminal paste.",
                ));
            }
            Outcome::Text(data)
        }
    };
    if !child.wait().await?.success() {
        return Err(std::io::Error::other("Clipboard unavailable"));
    }
    Ok(outcome)
}
pub async fn run(action: Action) -> Outcome {
    let mut tools: Vec<(&str, &[&str])> = vec![];
    let copy = matches!(action, Action::Copy(_));
    if env::var_os("WAYLAND_DISPLAY").is_some() {
        tools.push(if copy {
            ("wl-copy", &[])
        } else {
            ("wl-paste", &["--no-newline"])
        });
    }
    if env::var_os("DISPLAY").is_some() {
        tools.push((
            "xclip",
            if copy {
                &["-selection", "clipboard", "-in"]
            } else {
                &["-selection", "clipboard", "-out"]
            },
        ));
        tools.push((
            "xsel",
            if copy {
                &["--clipboard", "--input"]
            } else {
                &["--clipboard", "--output"]
            },
        ));
    }
    if cfg!(target_os = "macos") {
        tools.push((if copy { "pbcopy" } else { "pbpaste" }, &[]))
    }
    for (tool, args) in tools {
        if let Ok(Ok(outcome)) = timeout(Duration::from_secs(2), invoke(tool, args, &action)).await
        {
            return outcome;
        }
    }
    Outcome::Banner("Clipboard unavailable · Use terminal selection and native copy/paste")
}

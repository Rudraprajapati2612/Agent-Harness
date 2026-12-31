use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Command {
    Initialize,
    Diagnose {
        probe: bool,
    },
    ChangeMode,
    Submit {
        id: u64,
        text: String,
    },
    Cancel {
        id: u64,
    },
    Decide {
        id: u64,
        permission: String,
        decision: Decision,
    },
    Resume {
        session: String,
    },
    Shutdown,
}
#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Decision {
    Once,
    Session,
    Deny,
    Explain,
}

#[derive(Debug, Default, Deserialize, Clone)]
#[serde(default)]
#[serde(rename_all = "camelCase")]
pub struct Recovery {
    pub pairs: u64,
    pub retained_tokens: u64,
    pub removed_tokens: u64,
    pub reason: String,
}

#[derive(Debug, Default, Deserialize, Clone)]
#[serde(default)]
pub struct Usage {
    pub upcoming: Option<u64>,
    pub reserved: Option<u64>,
    pub previous: Option<u64>,
    pub input: Option<u64>,
    pub output: Option<u64>,
    pub cached: Option<u64>,
    #[serde(rename = "cacheWrite")]
    pub cache_write: Option<u64>,
    pub peak: Option<u64>,
    pub resets: Option<u64>,
    #[serde(rename = "lastReset")]
    pub last_reset: Option<Recovery>,
    pub used: Option<u64>,
    pub rejected: Option<(u64, u64)>,
    pub capacity: Option<u64>,
    pub cost: Option<f64>,
    pub budget: Option<f64>,
    pub requests: u64,
    pub tools: u64,
    pub seconds: f64,
    pub ttft: Option<f64>,
    pub passed: Option<u64>,
    pub failed: Option<u64>,
    pub skipped: Option<u64>,
}
#[derive(Debug, Deserialize, Clone)]
pub struct Session {
    pub session: String,
    pub title: String,
    pub age: String,
}
#[derive(Debug, Deserialize)]
pub struct Message {
    pub reason: Option<String>,
    pub user: bool,
    pub text: String,
}
#[derive(Debug, Deserialize)]
pub struct Patch {
    pub path: String,
    pub patch: String,
    pub added: usize,
    pub removed: usize,
}
#[derive(Debug, Deserialize)]
pub struct WebDiagnostics {
    pub search: String,
    pub fetch: String,
    pub github: String,
    pub firecrawl: String,
    pub tools: String,
}
#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Event {
    Metric {
        metric: Box<crate::analytics::Metric>,
    },
    Outcome {
        status: String,
        #[serde(default)]
        coverage: Vec<(String, String)>,
    },
    Phase {
        label: String,
    },
    Diagnostics {
        provider: String,
        model: String,
        credential: String,
        workspace: String,
        permissions: String,
        web: Option<WebDiagnostics>,
    },
    Ready {
        model: String,
        mode: String,
        sessions: Vec<Session>,
        session: String,
    },
    History {
        messages: Vec<Message>,
    },
    Delta {
        message: String,
        text: String,
    },
    Tool {
        call: String,
        op: String,
        target: String,
    },
    Result {
        call: String,
        ok: bool,
        detail: String,
    },
    Permission {
        permission: String,
        command: String,
        purpose: String,
        explanation: String,
    },
    Resolved {
        permission: String,
    },
    Usage {
        usage: Usage,
    },
    Memory {
        notes: Vec<String>,
    },
    Diff {
        files: Vec<Patch>,
    },
    Done {
        summary: String,
    },
    Cancelled,
    Error {
        text: String,
    },
}
#[derive(Debug, Deserialize)]
pub struct Packet {
    pub v: u8,
    pub id: Option<u64>,
    #[serde(flatten)]
    pub event: Event,
}

/// Strip control strings before measuring display columns. No raw input bytes
/// ever go to the terminal backend, including incomplete escape sequences.
pub fn clean(s: &str) -> String {
    plain(s).replace('\t', "    ")
}
pub fn plain(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\x1b' => match chars.next() {
                Some('[') => {
                    for c in chars.by_ref() {
                        if ('@'..='~').contains(&c) {
                            break;
                        }
                    }
                }
                Some(']' | 'P' | 'X' | '^' | '_') => {
                    while let Some(c) = chars.next() {
                        if c == '\x07'
                            || c == '\u{9c}'
                            || c == '\x1b' && chars.next_if_eq(&'\\').is_some()
                        {
                            break;
                        }
                    }
                }
                _ => {}
            },
            '\t' => out.push(c),
            '\n' => out.push(c),
            '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' => {}
            _ if !c.is_control() => out.push(c),
            _ => {}
        }
    }
    out
}

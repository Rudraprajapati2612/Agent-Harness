use crate::protocol::*;
use Event::*;
use tokio::{
    sync::mpsc::{Receiver, Sender},
    time::{Duration, sleep},
};
pub const PROMPT: &str = "Implement a Redis-based sliding window rate limiter in my API gateway. Reuse the existing Redis connection and add appropriate tests.";
pub const FILES: [&str; 5] = [
    "src/middleware/rate-limit.ts",
    "src/index.ts",
    "tests/rate-limit.test.ts",
    "src/middleware/auth.ts",
    "src/config/redis.ts",
];
pub fn initialize(a: &mut crate::app::App, empty: bool) {
    a.workspace = "~/projects/hydra-market".into();
    a.branch = "main".into();
    a.changes = (3, 2);
    a.model = "Claude Sonnet".into();
    a.mode = "Agent".into();
    a.files = FILES.map(String::from).into();
    if !empty {
        a.sessions = sessions()
    }
    a.usage = crate::protocol::Usage {
        input: Some(0),
        output: Some(0),
        cost: Some(0.),
        used: Some(0),
        capacity: Some(200000),
        ..Default::default()
    };
}
pub fn sessions() -> Vec<Session> {
    [
        ("Implement Rust matching engine", "2h ago"),
        ("Optimize Redis caching", "Yesterday"),
        ("Fix gRPC authentication middleware", "2d ago"),
    ]
    .into_iter()
    .map(|(t, a)| Session {
        session: t.into(),
        title: t.into(),
        age: a.into(),
    })
    .collect()
}
const REVIEW: &str = "Check the remaining rate limiter fixtures and report each result.";
pub fn long_conversation(a: &mut crate::app::App) {
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
    a.chat.user(PROMPT.into());
    for i in 1..=40 {
        let target = format!("tests/fixtures/gateway-{i:02}.ts");
        a.chat.tool(target.clone(), "Read".into(), target.clone());
        a.chat.result(&target, true, "0.01s".into());
        a.chat.delta(i.to_string(),format!("**Fixture {i:02}** · `{target}`\n- Verify the shared Redis counter expires after the sliding window.\n```ts\nconst key = 'gateway:{i:02}';\nexpect(await redis.ttl(key)).toBeGreaterThan(0);\n```"));
    }
    a.diff
        .load(serde_json::from_str(include_str!("demo.json")).unwrap());
    a.paste(REVIEW);
    a.key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
}

pub const MARKDOWN: &str = "Explain permission handling and show decision examples.";
fn scenario(text: &str) -> Vec<(u64, Event)> {
    let mut steps = Vec::new();
    let stream = |id: &str, text: &str| {
        text.split_inclusive(' ')
            .map(|s| {
                (
                    35,
                    Delta {
                        message: id.into(),
                        text: s.into(),
                    },
                )
            })
            .collect::<Vec<_>>()
    };
    if text == MARKDOWN {
        steps.push((
            1,
            Tool {
                call: "fixture".into(),
                op: "Run".into(),
                target: "cargo test --offline".into(),
            },
        ));
        steps.push((
            10,
            Result {
                call: "fixture".into(),
                ok: true,
                detail: (1..=65)
                    .map(|n| format!("fixture {n:02}  permission round trip ... ok"))
                    .collect::<Vec<_>>()
                    .join("\n"),
            },
        ));
        steps.push((
            1,
            Tool {
                call: "missing".into(),
                op: "Read".into(),
                target: "archived.log".into(),
            },
        ));
        steps.push((
            10,
            Result {
                call: "missing".into(),
                ok: false,
                detail: "Fixture error · archived.log was not found".into(),
            },
        ));
        steps.push((
            1,
            Diff {
                files: serde_json::from_str(include_str!("demo.json")).unwrap(),
            },
        ));
        for t in include_str!("markdown.md").split_inclusive('\n') {
            steps.push((
                45,
                Delta {
                    message: "architecture".into(),
                    text: t.into(),
                },
            ))
        }
        steps.push((
            1,
            Event::Usage {
                usage: crate::protocol::Usage {
                    requests: 3,
                    tools: 2,
                    input: Some(14820),
                    output: Some(2940),
                    used: Some(38000),
                    capacity: Some(100000),
                    seconds: 3.42,
                    ..Default::default()
                },
            },
        ));
        steps.push((
            1,
            Done {
                summary: "3.42s · 14820↓ 2940↑".into(),
            },
        ));
        return steps;
    }
    steps.extend(stream("intro","I'll inspect the existing middleware, route registration and Redis configuration before making changes."));
    if text == "long" || text == REVIEW {
        for i in 0..500 {
            steps.push((
                if text == REVIEW { 65 } else { 12 },
                Delta {
                    message: "long".into(),
                    text: format!("Line {i} · Checking repository files and test coverage.\n"),
                },
            ))
        }
        return steps;
    }
    let tool = |name: &str, target: &str| Tool {
        call: target.into(),
        op: name.into(),
        target: target.into(),
    };
    let result = |target: &str, detail: &str, ok| Result {
        call: target.into(),
        ok,
        detail: detail.into(),
    };
    let reads = [FILES[3], FILES[4], "rateLimit", FILES[1]];
    for target in reads {
        steps.push((
            100,
            tool(
                if target == "rateLimit" {
                    "Search"
                } else {
                    "Read"
                },
                target,
            ),
        ))
    }
    for target in reads.into_iter().rev() {
        steps.push((70, result(target, "0.01s", true)))
    }
    steps.extend(stream("plan","The gateway already has a shared Redis connection. I'll add a sliding-window limiter using an atomic Redis script and integrate it with the existing middleware."));
    for (i, d) in ["+58 -0 · 0.14s", "+11 -8 · 0.06s", "+55 -0 · 0.11s"]
        .iter()
        .enumerate()
    {
        steps.push((120, tool(if i == 1 { "Edit" } else { "Create" }, FILES[i])));
        if text == "tool-failure" {
            steps.push((200, result(FILES[i], "Write failed", false)));
            steps.push((
                1,
                Error {
                    text: "Unable to write file".into(),
                },
            ));
            return steps;
        }
        steps.push((180, result(FILES[i], d, true)))
    }
    let mut files: Vec<Patch> = serde_json::from_str(include_str!("demo.json")).unwrap();
    if text == "large-diff" {
        files[0].patch.push_str(&"\n+// More lines".repeat(20000));
        files[0].added += 20000
    }
    steps.push((1, Diff { files }));
    let mut u = crate::protocol::Usage {
        input: Some(8400),
        output: Some(1100),
        capacity: Some(200000),
        used: Some(44000),
        cost: Some(0.016),
        tools: 7,
        requests: 4,
        ..Default::default()
    };
    steps.push((1, Event::Usage { usage: u.clone() }));
    steps.push((150, Permission {
        permission:"tests".into(),
        command:"bun test --filter rate-limit".into(),
        purpose:"Run the rate limiter tests to verify the changes.".into(),
        explanation:"Simulated Bun test run filtered to rate-limit. No commands execute in demo.".into()
    }));
    steps.push((5, tool("Run", "bun test")));
    let ok = text != "failed-tests";
    steps.push((
        4000,
        result(
            "bun test",
            if ok {
                "14 passed · 0.31s"
            } else {
                "1 failed · exit 1"
            },
            ok,
        ),
    ));
    u.input = Some(14820);
    u.output = Some(2940);
    u.cached = Some(11115);
    u.cost = Some(0.0312);
    u.used = Some(76000);
    u.seconds = 18.42;
    u.requests = 6;
    u.tools = 8;
    u.passed = Some(if ok { 14 } else { 13 });
    u.failed = Some(if ok { 0 } else { 1 });
    steps.push((1, Event::Usage { usage: u }));
    if ok {
        steps.extend(stream("final","**Implemented the Redis sliding-window rate limiter.**\n- Reused the existing Redis connection.\n- Added configurable request limits.\n- Added HTTP 429 responses.\n- Added automated tests."));
        steps.push((
            1,
            Done {
                summary:
                    "3 files changed +124 -8   14 tests passed   18.42s · 14.8k↓ 2.9k↑ · $0.031"
                        .into(),
            },
        ))
    } else {
        steps.push((
            1,
            Error {
                text: "FAIL tests/rate-limit.test.ts:42 · Expected status 429, received 200".into(),
            },
        ))
    }
    steps
}
pub async fn run(mut rx: Receiver<Command>, tx: Sender<Packet>) {
    let mut allowed = false;
    'outer: while let Some(c) = rx.recv().await {
        let (id, text) = match c {
            Command::Submit { id, text } => (id, text),
            Command::Resume { session } => {
                allowed = false;
                let _ = tx
                    .send(Packet {
                        v: 1,
                        id: None,
                        event: History {
                            messages: vec![Message {
                                reason: None,
                                user: true,
                                text: session,
                            }],
                        },
                    })
                    .await;
                continue;
            }
            Command::Shutdown => return,
            _ => continue,
        };
        let emit = |event| {
            tx.send(Packet {
                v: 1,
                id: Some(id),
                event,
            })
        };
        for (ms, event) in scenario(&text) {
            let wait = matches!(event, Permission { .. });
            if wait && allowed {
                continue;
            }
            tokio::select! {
                _=sleep(Duration::from_millis(ms))=>{},
                cmd=rx.recv()=>match cmd{
                    Some(Command::Cancel{..})=>{let _=emit(Cancelled).await;continue 'outer},
                    _=>return
                }
            }
            let terminal = matches!(event, Done { .. } | Error { .. });
            if emit(event).await.is_err() {
                return;
            }
            if terminal {
                continue 'outer;
            }
            if wait {
                loop {
                    match rx.recv().await {
                        Some(Command::Decide {
                            id: req,
                            permission,
                            decision,
                        }) if req == id && permission == "tests" => {
                            if decision == Decision::Explain {
                                continue;
                            }
                            let _ = emit(Resolved { permission }).await;
                            if decision == Decision::Deny {
                                let _ = emit(Error {
                                    text: "Permission denied".into(),
                                })
                                .await;
                                continue 'outer;
                            }
                            allowed = decision == Decision::Session;
                            break;
                        }
                        Some(Command::Cancel { .. }) => {
                            let _ = emit(Cancelled).await;
                            continue 'outer;
                        }
                        Some(Command::Shutdown) | None => return,
                        _ => {}
                    }
                }
            }
        }
        let _ = emit(Done {
            summary: "Demo completed".into(),
        })
        .await;
    }
}
pub const SOURCE: &str = "type Decision = 'once' | 'session' | 'deny';\n\nexport function finish(allowed: boolean, remember: boolean) {\n    return { allowed, remember };\n}";

pub const FLOW: &str = r#"```mermaid
flowchart TD
A[[RPC provider]] -->|WebSocket| B[Watcher]
B --> C[Parser]
C --> D[Event queue]
C --> E[(Redis)]
D --> F[Alert service]
F --> G[(PostgreSQL)]
F -.-> H[Dispatcher]
H --> I[[Discord]]
H --> J[[Telegram]]
```"#;

pub fn fixture(a: &mut crate::app::App, name: &str) {
    if name == "long-prompt" {
        let draft = (1..=100)
            .map(|i| match i {
                12 => "\tconst classify = (id: string): string => `event: ${id}`;".into(),
                13 => "\tif (event) await queue.publish(classify(event.id));".into(),
                50 => "  50. Compare backpressure and retry semantics. ".repeat(5),
                51 => "      a. Distinguish a lost acknowledgement from a rejected request.".into(),
                _ => format!(
                    "{i:03}  Trace event → queue → consumer · 東京 👩‍💻 · preserve e\u{301} and tabs."
                ),
            })
            .collect::<Vec<_>>()
            .join("\n");
        a.paste(&draft);
        return;
    }
    a.request = 1;
    if name == "analytics" {
        use crate::analytics::Metric;
        let mut record = |value| {
            a.analytics
                .push(serde_json::from_value::<Metric>(value).unwrap())
        };
        let mut input = 0;
        let mut output = 0;
        let mut reads = 0;
        let mut writes = 0;
        for (i, n) in [4100, 12400, 21800, 35200, 57400, 13200]
            .into_iter()
            .enumerate()
        {
            let id = i + 1;
            let reset = id == 6;
            let read = if id == 1 || reset { 0 } else { n / 2 };
            let write = if reset { 1600 } else { 400 };
            input += n;
            output += 800;
            reads += read;
            writes += write;
            record(
                serde_json::json!({"kind":"context","name":if reset{"synthesis"}else{"investigation"},"request":id,"estimated":n+120,"margin":2048,"reserved":4096,"parts":{"system":900,"result":n-2000,"dialogue":1100},"pruned":if id==4{2}else{0},"compacted":if id==5{3}else{0},"before":reset.then_some(58200),"after":reset.then_some(13320)}),
            );
            record(
                serde_json::json!({"kind":"model","name":"Offline demo","request":id,"ms":3100,"ttft":420,"input":n,"output":800,"read":read,"write":write,"stop":if reset{"end_turn"}else{"tool_use"}}),
            );
            if !reset {
                record(
                    serde_json::json!({"kind":"tool","name":"Read local","request":id,"path":FILES[i%3],"ok":id!=3,"duplicate":id==4,"ms":80,"bytes":id*3400}),
                )
            }
        }
        a.usage = crate::protocol::Usage {
            input: Some(input),
            output: Some(output),
            cached: Some(reads),
            cache_write: Some(writes),
            peak: Some(58200),
            used: Some(14000),
            resets: Some(1),
            capacity: Some(65536),
            tools: 5,
            requests: 6,
            ttft: Some(0.42),
            seconds: 19.,
            ..Default::default()
        };
        a.view = crate::app::View::Stats;
        return;
    }
    if name == "diagrams" {
        let large = (0..32)
            .map(|i| format!("N{i} --> N{}", i + 1))
            .collect::<Vec<_>>()
            .join("\n");
        let mut raw = String::new();
        for s in [
            "flowchart TD\nA --> B",
            "flowchart LR\nClient --> API --> Store[(Database)]",
            "flowchart TB\nA --> C\nB --> C\nC --> D\nC --> E",
            "flowchart TD\nA --> B --> C --> A\nC --> C",
            "flowchart LR\nX --> Y\nZ",
            &format!("flowchart TD\n{large}"),
            "flowchart TD\nA -->",
            "sequenceDiagram\nA->>B: Hello",
            "classDiagram\nOrder --> User",
            "flowchart TD\nA[An intentionally long label for reviewing message delivery and backpressure] --> B",
        ] {
            raw.push_str(&format!("\n\n```mermaid\n{s}\n```"))
        }
        a.chat.delta("graphs".into(), raw);
        a.chat.scroll.mode = crate::conversation::ScrollMode::ReadingHistory;
        return;
    }
    let prompt = (1..=24)
        .map(|i| format!("{i}. Check the event pipeline and cite the evidence."))
        .collect::<Vec<_>>()
        .join("\n");
    a.chat.user(prompt);
    a.chat
        .delta("plan".into(), "I'll inspect the repository.".into());
    a.chat.progress("plan");
    for path in FILES {
        a.chat.tool(path.into(), "Read local".into(), path.into());
        a.chat.result(path, true, "0.01s".into());
    }
    a.chat.group_activity();
    let mut raw = String::new();
    for (i,(heading,body)) in [
 ("Ingestion","The watcher subscribes to slot updates and forwards each signature with its observed slot. Check the approval boundary in src/index.ts:3-5."),
 ("Transport","The client reconnects after a dropped stream. A reconnect alone cannot prove every update was delivered."),
 ("Parsing","The parser extracts the signature before enqueueing work. Identical signatures can arrive on separate connections."),
 ("Event queue","Partitioning by account keeps related updates ordered within one consumer group."),
 ("Redis","The deduplication key expires after the retry window. A delayed replay can outlive that key."),
 ("Storage","PostgreSQL owns the durable notification record. Inspect the insert and acknowledgement sequence together."),
 ("Retries","Retry only after classifying a transport failure. Track attempts by destination."),
 ("Duplicates","A process can exit after delivery but before acknowledgement. A unique delivery key bounds duplicate writes."),
 ("Notifications","Discord and Telegram have separate delivery budgets. A slow destination should leave the other runnable."),
 ("Permissions","The fixture returns an explicit decision in src/index.ts:3-5. Check that denial propagates to the caller."),
 ("Evidence","| Component | Boundary | Evidence |\n|---|---|---|\n| Gateway | `authorize()` | src/index.ts:3-5 |\n| Worker | Queue acknowledgements and retry order | Needs runtime trace |\n| Database | Durable event identifier | Schema review pending |"),
 ("Observability","Measure queue age separately from provider latency. Compare the oldest pending item to the retry deadline."),
 ("Recovery","Resume from the last committed offset and check for overlap with the live subscription."),
 ("Architecture",FLOW),
 ("Remaining work","The dashed dispatcher link still needs verification. Trace a failed delivery before relying on the retry policy.")
 ].iter().enumerate(){raw.push_str(&format!("## {:02}  {heading}\n\n{body}\n\n",i+1))}
    a.copies.completed(&raw);
    a.chat.delta("review".into(), raw);
    a.chat.scroll.mode = crate::conversation::ScrollMode::ReadingHistory;
}

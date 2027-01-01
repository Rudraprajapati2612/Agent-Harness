# Orbit terminal upgrade

## What changed

Orbit still uses the Rust event loop, Ratatui, Crossterm and the existing Bun JSONL adapter. The welcome animation, shell approval gate, model provider, session store, context selection, checkpoints and cache policy are unchanged. The release client uses the launch directory as its workspace.

### Composition and scrolling

Previously, the prompt computed its first visible row from the cursor on every draw, centered it, and showed at most six rows. The wheel handler discarded pointer coordinates before picking a scroll destination. There was no persistent input offset to change. Conversation scrolling worked because it already had a separate scroll object.

The editor now retains its own offset, manual scrolling flag and rendered rectangle. Its width-keyed wrap cache records grapheme boundaries at visual row starts, logical line and column, and character count. The cursor remains a UTF-8 boundary for slicing. Movement follows extended graphemes, Unicode display widths and four-cell tabs. Clicking maps a visible cell through the offset to the original position. Manual wheel scrolling may hide the caret. Movement and edits resume following it. Changing the height of the prompt changes the available conversation height. A reader's anchor is retained while a following conversation stays at the bottom.

| Terminal height | Maximum normal input rows |
|---|---|
| 10–24 | Up to 6, leaving at least 8 rows |
| 25–30 | 8 |
| 31–40 | 10 |
| 41–50 | 12 |
| 51–59 | 14 |
| 60 and above | 15 |

The previous minimum screen guard remains at 36 columns by 10 rows. Expanded mode reuses the same text, selection and undo stack. Its local estimate is UTF-8 bytes divided by four, rounded up. It is a rough size indicator, especially for code and multilingual text. Ctrl+S returns to composition. It does not write drafts to disk. Paste normalizes line endings and strips terminal controls as before. Undo uses bounded snapshots with up to 128 steps and an approximately 8 MB history target plus the newest step.

Submitted prompts over eight visual rows show five rows and an exact remaining-row count. This affects only display. The original goes to the harness, copy and reuse. Undo restores a displaced draft before submitting the reused text. Search temporarily reveals hidden content.

### Diagram contract

For matching diagram, flowchart, system-design and component-relationship requests, the Bun adapter adds a short instruction to the existing system content during measurement and transmission. It requests a compact, top-down Mermaid flowchart with details in prose. The adapter records `mermaid-v2` in request usage and trace metadata. Set `ORBIT_DIAGRAMS=0` to disable the hint and retain prior formatting. Ordinary requests have no extra instruction. The standalone benchmark runner is unchanged. No extra model call, diagram repair call, remote renderer or tool permission is involved.

```mermaid
flowchart TD
    A[[Client]] -->|request| B["Gateway"]
    B --> C{Ready}
    C --> D[("Store")]
    C -.-> E[Worker]
```

The restricted parser accepts `flowchart` or `graph` with `TD`, `TB` or `LR`. It skips whole-line `%%` comments. Use one statement per line, optional trailing semicolon, ASCII identifiers starting with a letter or underscore, and optional double-quoted node and edge labels that can contain shape delimiters. Supported declarations are bare identifiers, rectangles, rounded rectangles, stadiums, database cylinders, decisions in braces, double brackets and double parentheses. Orbit displays the last two as external systems. Edges can chain, use `-->`, `==>` or `-.->`, and carry a pipe-delimited label after the arrow or text between the arrow halves. Thick arrows render as solid arrows. A bare ID can be defined later. Conflicting explicit definitions fall back to source. Dashed edges denote uncertain relationships. Solid edges show what the input asserts and carry no independent verification guarantee.

Mermaid labels accept `<br>`, `<br/>` and `<br />` for line breaks. Node boxes honor these breaks and relationship keys use spaces. Subgraphs appear as a group key below the drawing. Nested groups show their parent, and the outer direction controls layout. An arrow to a subgraph ID gets a separate group endpoint. Copy and export preserve the original Mermaid source.

A request for a sequence diagram selects `sequence-v1` guidance for that turn. Use a Mermaid block like this one.

```mermaid
sequenceDiagram
    actor C as Client
    participant G as Gateway
    participant D as Database
    C->>G: Submit request
    G->>D: Look up record
    D-->>G: Result
    G-->>C: Response
```

Sequence diagrams show participants in declaration or first-use order, with numbered messages, self-calls and dashed replies. A dashed sequence arrow preserves the source line style and carries no verification status. Notes and control blocks appear as annotations. Activation markers do not draw activation bars. Narrow terminals use participant IDs with a key, then an ordered message list if the lifelines cannot fit. Open `/diagram` to select a diagram from any turn and pan across the full sequence.

Alternatively use one fenced `orbit-diagram` block.

```orbit-diagram
{"version":1,"direction":"LR","nodes":[{"id":"api","label":"Gateway","type":"service","technology":"Rust","sources":[{"path":"src/main.rs","start":3,"end":8}]},{"id":"db","label":"Store","type":"database"}],"edges":[{"from":"api","to":"db","label":"read","status":"unverified"}]}
```

JSON requires version 1, direction, nodes with unique IDs and labels, and edges with declared endpoints. Node type, technology, status and source ranges are optional. Edge labels and statuses are optional. Source metadata is descriptive and never triggers file access. Use service, database, cache, queue, external or frontend for semantic colors. Failed and warning statuses override normal node colors. Exporting original JSON retains metadata. Converted Mermaid omits metadata and only supports representable labels.

Both formats use the same graph. Parsing is limited to 32 KiB, 64 nodes, 96 edges and 256 bytes per validated field. The parser uses the existing regex and Serde dependencies. A general graph library would still require terminal-specific routing. No new runtime or build dependency was added. Unsupported syntax, directives, unbalanced groups, missing endpoints and malformed graphs show a warning and the original sanitized source. Orbit never evaluates diagram text, links, HTML or scripts.

Nodes are assigned deterministic ranks using remaining incoming edges with declaration order as a tie-break. Cycles are broken for rank assignment only. Widths use display cells. Labels wrap at 22 cells. Each rank has separate slots for nodes and outgoing tracks. Branches share a trunk, incoming edges meet at the destination port, and self, backward and skipping links use exterior lanes. LR swaps the flow and cross axes. A direction mask chooses each junction glyph. Short isolated vertical labels sit beside the edge. Other labels appear in the relationship key. Dense paths may share tracks or cross. Use L for exact adjacency.

The layout falls back to a node and edge list above 120,000 cells, 2,000 columns or 1,600 rows. If the drawing exceeds the terminal width or 160 graph rows, Orbit tries compact boxes with an ID key in both orientations. If neither fits, the inline preview lists up to twelve relationships. Long relationship keys wrap separately from graph rows. Open the viewer for the whole graph. Completed document blocks cache the graph and drawing across scrolling and width changes. Focus and detail changes can rebuild the bounded drawing. Export uses exclusive file creation in the launch directory and refuses existing names. Export and external editing are disabled in demos.

### Reading, activity and completion

The main view keeps its draft, document and scroll state underneath temporary viewers. Permission handling precedes all of them, including clipboard paste. A wide outline temporarily reflows the conversation alongside a 40-column list. Narrow screens dedicate the view to the list. It uses the existing Markdown headings, preserves folds, reveals ancestors on jump and restores the saved scroll mode and offset on cancellation. The list snapshots headings when opened. Reopen it to include new headings streamed since then.

Short planning sentences can fold only when the corresponding model message ends with a tool-use stop. A conservative pattern leaves mixed content and unrecognized prose visible. Successful exploration blocks and eligible planning updates group at completion. Tab expands the originals. Search reveals them too. Failed operations, permissions, errors and final answers remain separate. This intentionally leaves some repetitive natural language visible.

Execution completion describes the harness result. It does not assert review coverage. A tool failure is shown on its own result. Explicit stop reasons identify context and output cutoffs, including restored incomplete dialogue. A v1 outcome event may supply partial or unverified status and coverage pairs. The current harness supplies stop reasons and has no general per-section verification oracle. A successful answer with missing coverage metadata stays unclassified for coverage. No prose keyword determines completeness. `/continue` prepares an editable follow-up. Only submission starts the next request.

References such as `src/main.rs:3-8` use the workspace index and a canonical-path check. Ambiguous suffixes show a chooser. The existing reader rejects paths outside the workspace, hidden components, blocked key extensions, binary files and files over 1 MiB. Linux also checks the opened file handle. The preview reads the current file, highlights the range, reports out-of-range citations and caches highlighted lines on demand. Missing or renamed files may be unavailable. Without an inspection digest Orbit cannot prove that current contents match the model's snapshot. E launches the configured VISUAL or EDITOR executable with the validated absolute path as one argument, only when idle. Configure a single executable, without shell flags. The client leaves raw mode and the alternate screen, then restores them on return.

Tables retain Markdown source independently of display cells. The inline layout caps wide columns, wraps cells independently, aligns each row by its tallest cell and stacks narrow tables. Headers and alternating backgrounds distinguish rows. The focused viewer keeps the header visible. TSV uses parsed cell text.

### Usage and trace

The footer and stats use the configured working window. Last occupancy is the last request's provider input plus output. The upcoming display uses prepared input plus reserved output, marked as an estimate. Remaining capacity subtracts last occupancy from the window and does not predict the next request's available input. The safety margin and output reservation appear separately. Shared thresholds use cyan below 60%, amber at 60%, orange at 80% and red at 95%, using rounded percentages.

For the existing Anthropic adapter, total input is uncached input plus read and creation tokens. Combined usage adds output once. Cache hit ratio divides reads by total input. Cache writes are not counted as savings. Costs use the harness estimate where available. Context components marked with a tilde come from selection estimates. Request totals are provider usage. The overview first-token measurement comes from the harness. Trace first text measures the first visible stream callback for that request and can be absent on tool-only calls.

The Rust client opts into v1 metric and outcome events through `ORBIT_UI_EVENTS=1` on its Bun child. Metrics use the current budget report, selected component counts, checkpoint state, request usage and tool execution results. They exclude hidden prompts, reasoning, response bodies, commands, URLs and tool output. Tool arguments are limited to filtered relative paths and numeric offsets and limits. Duplicate operations compare serialized name and arguments within one task. Repeated reads count additional accesses by reported path, including reads of different ranges. Durations sum measured tool time, which can overlap. Result sizes refer to serialized tool content in bytes. The trace is indexed by request number in memory. Resume restores saved usage totals, not historical trace events. Legacy adapters and direct shell commands can have totals with no detailed measurements. Failed requests can lack provider usage or timing.

## Keyboard reference

| Focus | Keys and behavior |
|---|---|
| Main | Enter submits or queues up to 16 prompts. Alt+Enter or Ctrl+J inserts a newline when distinguishable. Esc dismisses a menu or selection, cancels active execution or clears idle input. Ctrl+D exits. Ctrl+C copies a selection or retains the existing exit behavior. |
| Composition | Left/Right move by grapheme. Up/Down navigate visual rows and single-row history. Alt+P/N explicitly browse history. Home/End or Ctrl+A/E move to logical line boundaries. Backspace/Delete remove adjacent graphemes. Ctrl+W deletes the previous word. Ctrl+U deletes to line start. |
| Selection | Shift+arrows or Shift+Home/End extend the draft selection. Drag to select. Ctrl+C/X copy or cut draft text. Ctrl+Z/Y undo or redo. Shift+Insert uses the clipboard helper. Terminal-native Ctrl+Shift+C/V depend on the emulator. |
| Expanded draft | F4 toggles. Enter inserts a newline. Tab inserts a tab outside the picker. F4, Ctrl+S or Esc return. Alt+S submits. PageUp/Down scroll. Ctrl+Home/End move to first/last character. Ctrl+Up/Down scroll a row. |
| Commands and files | / filters commands and @ filters indexed files. Arrows and wheel move selection. Enter accepts. Tab completes. Esc dismisses. A leading ! uses the existing gated shell flow. Shift+Tab requests a mode change. |
| Conversation | Wheel scrolls under the pointer. PageUp/Down move a page. Ctrl+Up/Down or F7/F8 move a row. Ctrl+Home/End or F9/F10 jump to ends. Home/End also jump when reading with an empty draft. Tab toggles activity. F6 switches mouse capture. |
| Reading | Drag selects, double-click selects a word and triple-click selects a logical line. Alt+Y copies selection, focused code, current patch, path or last response. Alt+Up/Down jump between prompts. Alt+Home jumps to response start. Alt+Right advances a heading. F5 toggles code numbers. |
| Document | F2 enters or leaves. Up/Down move between actionable items. Space toggles. Left/Right close/open. Shift+Left/Right apply to all headings and code blocks. Enter opens a focused diagram. At a long prompt, Y copies, R reuses and E edits. Esc returns. |
| Outline | F11 opens. Up/Down select. Space folds. / starts filtering. Enter or Esc ends filter input. Enter jumps. Esc closes. Scroll the left pane to synchronize selection. |
| Diagram | Up/Down and Enter choose a diagram. Arrows and PageUp/Down pan. Wheel moves vertically and Shift+wheel horizontally. Tab/Shift+Tab cycle nodes. Space toggles details. Minus shows IDs and plus restores labels. S toggles source, L lists edges, Y copies source, E exports and Esc returns. |
| Table | Click a cell or use /table. Up/Down select rows. Shift+Up/Down extend a range. Tab/Shift+Tab cycle columns. Left/Right pan. Y copies the cell, R the rows, M original Markdown and T TSV. Esc returns. |
| Sources | F3 lists visible references. Arrows and Enter choose one. Click a cited range to preview directly. Arrows, wheel or PageUp/Down scroll. Drag selects whole lines. Y copies selection or citation. Alt+Y copies path. E opens an editor. Esc returns. |
| Search | Ctrl+F opens. Enter and Shift+Enter cycle matches. Esc restores reading position. |
| Stats and trace | Tab/Shift+Tab switch stats views. Tab from trace returns to Overview. Up/Down, wheel and page keys scroll or select. Enter or Space toggles details on Context, Timeline and Trace. Left/Right scroll details. Esc returns. |
| Sessions and diff | Ctrl+R opens history. Arrows and Enter resume. Ctrl+G opens changes. Tab/Shift+Tab cycle files. Arrows pan or scroll. Space folds the top hunk. Esc returns. |
| Permission | Up/Down or 1–4 select once, session, deny or explain. Page through long details before confirming. Enter confirms and Esc denies. |
| Help | ? with an empty draft or /help. Page keys scroll. Esc returns. |

## Slash commands

| Command | Behavior |
|---|---|
| `/editor`, `/outline`, `/table` | Open expanded composition, the heading list or the last table |
| `/diagram` | Open the only graph or choose among completed diagrams |
| `/diagram source`, `/diagram copy` | Show or copy the last source |
| `/diagram export`, `/diagram export mermaid` | Save original source to orbit-diagram.mmd or orbit-diagram.json, or request Mermaid conversion |
| `/stats`, `/cost`, `/context`, `/trace` | Overview, cost in Overview, Context or current trace |
| `/continue` | Prepare a follow-up for review before spending tokens |
| `/help`, `/model`, `/mode` | Reference, configured model or request a mode change |
| `/memory`, `/diff`, `/resume` | Notes, changes or saved sessions |
| `/compact`, `/clear` | Explain automatic compaction or clear visible history when idle |
| `/find`, `/mouse` | Search locally or toggle mouse capture |
| `/view compact`, `/view normal`, `/view focus`, `/view verbose` | Choose presentation density |
| `/width auto`, `/width full`, `/width N` | Set prose width. N accepts 24 through 1000 |
| `/copy`, `/copy markdown`, `/copy code`, `/copy code N` | Plain answer, original Markdown, latest code or one-based block |
| `/copy selection`, `/copy all`, `/copy diff`, `/copy command`, `/copy error` | Selection, visible transcript, patch, last reported command or error |
| `/exit` | Leave Orbit |

## Offline scenarios

```sh
orbit --demo --scenario long-prompt
orbit --demo --scenario architecture
orbit --demo --scenario diagrams
orbit --demo --scenario analytics
orbit --demo --scenario markdown
orbit --demo --scenario long-conversation
```

The new demos prefill deterministic data. The long prompt is unsent. The architecture review has 15 sections. Diagrams includes supported, cyclic, disconnected, large and invalid cases. Analytics uses synthetic measurements. Explicit clipboard actions can still use the host clipboard.

## Verification report

The six requested reference screenshots were unavailable in the session and workspace. Verification used the original implementation, existing regression tests, the written problem descriptions and [terminal buffer captures](SNAPSHOTS.md). These captures record cells and omit color attributes. Automated PTY interaction exercised the release executable. No human emulator review, live provider request, benchmark rerun against a paid endpoint, or system-wide installation change was performed.

| Feature | Status | Automated verification | Manual verification and remaining limits |
|---|---|---|---|
| Prompt scrolling and editor | Implemented | 100/1,000-line input, large paste, wheel routing, cursor follow, Unicode, resize, selection, cut, undo, redo, history and exact submission. PTY covers F4 and paste. | Check terminal-specific Alt, Ctrl+J and mouse reports. No external draft editor or on-disk draft storage. |
| Submitted prompts | Implemented | Fold counts, mouse expansion, original copy, reuse, undo and editing | Check preferred density. Restore a displaced draft with undo before submission. |
| Diagram guidance and validation | Implemented subset | Offline SDK format flag, directed, labeled and dashed edges, JSON, invalid input, limits, duplicates and cycles | Review model adherence on real projects. Subgraphs use a key. General Mermaid syntax and HTML directives remain unsupported. |
| Diagram layout and navigation | Implemented with fallback | TD, TB, LR, Unicode, branches, self-links, disconnected components, repeatability, pan, focus, source, conversion and PTY export collision | Inspect dense crossings and glyph coverage. Layout uses a shared box size. No proof of optimal routing. |
| Activity and outcomes | Implemented where supported | Tool-boundary folding, expansion, final text, coverage fixture, context cutoff, cancellation, session and permission tests | Some repetitive prose stays visible. The live harness has no structured section-by-section review coverage. |
| Outline and temporary views | Implemented | Heading jump, fold, focus, Esc, permission priority, wide and narrow buffers | Reopen for newly streamed headings. Check F11 interception. |
| Source preview | Implemented with limitations | Range copying, ambiguous paths, workspace bounds, syntax, preview navigation and restoration | Manual VISUAL/EDITOR check needed. Line selection is whole-line. No historical content comparison or rename detection. |
| Tables | Implemented | Inline width tests, focused view, Markdown and TSV copy | Inspect unusually wide cells and multiline tables. TSV uses plain parsed cell text. |
| Analytics and trace | Implemented for reported events | Five views, requests, token semantics, context growth, synthetic checkpoints and tool metrics, SDK redaction test | Confirm provider-specific values on a real session. No historical trace replay or private provider diagnostics. |
| Performance | Measured, partially optimized | Cached conversation benchmark, large-input and streaming tests | Cold full-history layout remains synchronous. Very large first layouts and whole-draft edits can pause the UI. |
| Terminal lifecycle | Verified in Linux PTYs | Raw mode, mouse, bracketed paste, resize, signal cleanup, mocked clipboard, OSC 52 and offline harness round trip | Desktop clipboard, remote multiplexers, native colors and font rendering still need human checks. |

### Commands and measurements

- `cargo fmt`, `cargo fmt --check`, `cargo check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` and `cargo build --release` succeeded. The default suite passed 44 tests with one opt-in measurement, which passed separately.
- `bun run orbit:test` and `bun run orbit:build` succeeded from the monorepo root. The existing `~/.local/bin/orbit` symlink resolved to this checkout's `apps/orbit-tui/target/release/orbit`. The version remained v0.1.0.
- `bun run typecheck` and `env -i HOME="$HOME" PATH="$PATH" bun --no-env-file test ./src` succeeded in `apps/anthropic`. All 123 tests passed. With inherited overrides the existing 5,121-token overflow fixture raised a configuration error because the active reserves totaled 10,240 tokens. The clean run used the test defaults without changing the user's settings. Subprocess fixtures required execution outside the sandbox.
- `python3 tests/workflows.py`, `python3 tests/selection.py`, `python3 tests/integration.py` and `python3 tests/terminal_smoke.py` succeeded from the Rust crate. The signal smoke test required execution outside the sandbox because its SIGTERM did not terminate the sandboxed child.
- TestBackend rendered 20 states at each of 80×24, 100×30, 120×40, 160×50 and 200×55. The captures include the compact prompt, expanded editor, folded conversation, source, outline, diagram, tables, analytics, trace and permission overlay.
- `cargo test --release viewport_measurement -- --ignored --nocapture` measured 116-column layouts and 33-row viewport generation on this machine. For 10,199 visual rows, cold layout took 87.8 ms and 1,000 cached viewport generations took 45.3 ms. For 101,999 rows the corresponding times were 859.3 ms and 44.1 ms. These are in-process timings excluding terminal I/O and inference. No before/after speedup or cost savings are inferred.

### File inventory

Paths below are relative to this crate except for the sibling Bun adapter. Existing local changes were retained. Historical benchmark artifacts, dependency manifests, lockfiles, Turborepo configuration, model routing, context algorithms and permission policy were outside this change.

| Files | Work |
|---|---|
| New `src/diagram.rs`, `src/panels.rs`, `src/analytics.rs` | Graph parsing, layout, viewers, analytics and trace |
| `src/editor.rs`, `src/app.rs`, `src/interaction.rs`, `src/main.rs` | Draft state, actions, focus, event routing, terminal handoff and CLI |
| `src/conversation.rs`, `src/document.rs`, `src/layout.rs`, `src/theme.rs`, `src/ui.rs` | Markdown, visual rows, activity, prompt rendering, tables, colors and footer |
| `src/agent.rs`, `src/protocol.rs` | Optional v1 events, history metadata and child opt-in |
| `src/demo.rs`, `src/tests.rs`, new `tests/workflows.py` | Offline fixtures, regression coverage, snapshots and release PTYs |
| `../anthropic/src/orbit.ts`, `../anthropic/src/orbit/session.ts` | Conditional instruction, recorded version and filtered measurements |
| New `../anthropic/src/orbit/diagram.ts`, `../anthropic/src/orbit/diagram.test.ts` | Formatting policy and offline SDK tests |
| `README.md`, new `UPGRADE.md` and `SNAPSHOTS.md` | Usage, limitations, report and representative buffers |

Investigation also covered the repository and Anthropic AGENTS files, Cargo and root package scripts, existing clipboard, syntax, diff and PTY code, and the adapter's dependencies in agent/agent.ts, agent/state.ts, ContextManager/{assembler,budget,cache,config,diagnostics,history,manager}.ts, memory/session.ts, retrieval/repository.ts, tools/core/executor.ts, orbit/session.test.ts and orbit/stream.fixture.ts.

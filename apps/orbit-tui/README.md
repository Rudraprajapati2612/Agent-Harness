# Orbit v0.1.0

Intelligence. Without waste.

See the [editor, diagram and trace guide](UPGRADE.md) and [offline terminal captures](SNAPSHOTS.md).

Orbit is a native Ratatui client for the Bun harness in `apps/anthropic`. It uses the directory where you launch the binary as its workspace. The terminal controls font, line height and glyph coverage. JetBrains Mono with true colour is a good match for the references. No Nerd Font is required.

## Run from the monorepo

Use current stable Rust with Cargo, Bun, Git and ripgrep (`rg`). The demo only needs Rust. Run these commands from the repository root.

```sh
bun install
bun run orbit:demo
bun run orbit
bun run orbit:build
bun run orbit:test
```

## AI Credits authentication

After installation, run these commands from any directory.

```sh
orbit auth login
orbit auth status
orbit doctor
```

Login reads a hidden key from the terminal and writes `AICREDITS_API_KEY` to `$XDG_CONFIG_HOME/orbit/.env` (default `~/.config/orbit/.env`). On Unix the new file has mode 0600. It is plaintext. Keep the configuration directory private. Use `orbit auth logout` to remove just the saved key. Neither status nor doctor calls the model provider. With web enabled, doctor checks the GitHub API rate limit. It does not bill a search or verify Firecrawl authentication. Doctor starts the actual Bun adapter, checks its JSONL reply and workspace, and reports the active model and available permissions.

The harness checks these sources in order on each model prompt.

1. A nonempty `AICREDITS_API_KEY` inherited at launch.
2. The user configuration file.
3. Only for a debug build, the trusted `apps/anthropic/.env` beside the harness.

Use an AI Credits credential for `https://api.aicredits.in`. The adapter does not forward an unrelated `ANTHROPIC_AUTH_TOKEN`. Orbit uses `anthropic/claude-haiku-5-5` with Anthropic Messages streaming. If the key is missing, log in from another terminal and retry the prompt in the running session. To replace an exported override, unset it and restart Orbit. The child inherits the launch directory with Bun's automatic dotenv and workspace bunfig loading disabled. Only allowlisted global credentials and the web switch are loaded. Set write and shell permissions explicitly in the environment.

Use `--no-animations` for static art and spinner, or set `NO_COLOR=1` to disable colours. Orbit uses the alternate screen and bracketed paste. Mouse capture defaults to on. Start with `--no-mouse` for native selection. Ctrl+D exits. Ctrl+C copies an active selection and exits if there is none.

## Launch from another project

The easiest local installation is a symlink to the release binary. From the monorepo root, run the following commands once. Keep the checkout and its Bun dependencies installed.

```sh
bun run orbit:build
mkdir -p "$HOME/.local/bin"
ln -s "$PWD/apps/orbit-tui/target/release/orbit" "$HOME/.local/bin/orbit"
export PATH="$HOME/.local/bin:$PATH"
```

Add the PATH export to your shell profile if needed. You can now run `orbit` from any project. For a copied binary or `cargo install --path apps/orbit-tui --locked`, set `ORBIT_HARNESS` to the absolute path of the trusted `apps/anthropic/src/orbit.ts` entry point, or symlink that file to `${XDG_CONFIG_HOME:-$HOME/.config}/orbit/harness.ts`. Orbit resolves that path independently of the launch directory.

## Tools and privacy

The existing harness starts with read-only project tools, notes and repository retrieval. Prompting it can send project data, including AGENTS.md, repository hints and tool results, to the configured provider. Use only workspaces you trust. File mentions insert paths. They do not attach file contents.

Set `ORBIT_TOOLS=1` before launch to enable Agent mode with approval-gated writes and POSIX shell commands. For example, run `ORBIT_TOOLS=1 orbit`, enter `!pwd`, review the operation and press Enter. Direct shell input needs no model key. Shift+Tab switches between Read and Agent when enabled. The original standalone agent CLI retains its original read-only tools.

- Review the entire operation before approving. Shell commands run with your account's privileges and can access files outside the workspace or the network. Orbit provides a permission check, not an OS sandbox. Do not enter secrets. Shell previews and stored transcripts cannot reliably detect arbitrary credentials.
- Session grants match an exact command and workspace. A script invoked by that command can change. Prefer Allow once. Mode changes, session changes and disconnects clear grants. Explain leaves the request pending. Cancellation aborts model streaming and kills the foreground shell process group. Other existing tools finish their current call before cancellation is acknowledged. Completed writes remain on disk.
- The write tool creates or replaces UTF-8 files in existing project directories. It rejects hidden paths, symlinks, several key file extensions, binary input and existing files over 256,000 bytes. Proposed content is limited to 128,000 UTF-16 units. The permission preview reports path, operation and line counts. Explain shows the content hash. The tool rechecks the original snapshot after approval.
- `/diff` shows the latest approved write per file in the current process, including outside Git repositories. It uses Git's no-index diff on temporary before/after snapshots. It does not label working-tree edits or arbitrary shell effects as Orbit writes. The viewer accepts unified hunks, empty files, deletion hunks and textual rename/binary summaries. There are no dedicated rename or delete tools.
- Visible model exchanges, recent notes and usage are stored under `~/.local/state/orbit/<workspace hash>/` with private file permissions. Set `ORBIT_HISTORY=0` to disable persistence. Resume restores visible messages and usage. Each local task gets a fresh repository index, up to eight preceding exchanges within a byte cap, and up to five prior notes. Raw tool transcripts, approvals, shell output and diffs are not persisted by Orbit. `/clear` only clears the display.

## Configuration and metrics

| Variable | Meaning |
| --- | --- |
| `AGENT_BUDGET` | Configured context budget in tokens, default 32,000. The harness reserves space for output and safety margin. |
| `AGENT_CACHE=0` | Disable ephemeral prompt caching (enabled by default). |
| `ORBIT_CONTEXT_DIAGNOSTICS=1` | With session history enabled, save detailed per-request component counts in the workspace's `diagnostics/` directory. |
| `AGENT_WEB` | Public reads default to on in Orbit. Use `0` or `false` to disable both web tools. |
| `FIRECRAWL_API_KEY` | Enables `web_search`. Direct `web_fetch` and GitHub reads require no Firecrawl account. |
| `GITHUB_TOKEN` | Optional GitHub API credential. Use a token restricted to reading public data. |
| `ORBIT_USD_PER_MTOK` | Four comma-separated provider prices in USD per million tokens, ordered as ordinary input, output, cache read, cache creation. Leave unset when unknown. |

Use `/stats` to compare the last completed request with the session peak. Both include output. Uncached input excludes both cache reads and writes. Context resets count recovered requests that received a provider response. The last recovery shows why it happened and how many complete exchanges survived. History token estimates cover only the assistant and result pairs, excluding checkpoint text and navigation hints.

Saved session JSON includes a `requestUsage` array with one record per completed request. Add `uncachedInput`, `cacheRead`, `cacheWrite` and `output` to reconstruct occupancy for each request. A `recovery` entry marks the first request after a reset. Older sessions lack these measurements. Start a fresh session for each benchmark. The additional diagnostics files contain request metadata and component counts without message bodies.

The footer shows cumulative input including cache reads and writes, cumulative output, estimated cost and last request occupancy relative to the configured budget. Occupancy uses the latest input plus output. It is distinct from cumulative usage and may differ from provider capacity. A dash means unavailable. There is no provider price catalogue, dollar limit or standardized test reporter. Exit status alone never implies a passing test count. Cost covers reported model tokens only.

## Public web tools

Keep web settings in `~/.config/orbit/.env` alongside the AI Credits key, or use top-level `AGENT_WEB`, `FIRECRAWL_API_KEY` and `GITHUB_TOKEN` in `config.toml` in the same directory. Exported values take precedence, followed by the global .env, then TOML. Keep credential files private (0600). Check `orbit doctor` from any directory for registered tools and the live GitHub probe. A failed probe can mean DNS or network restrictions.

Pure URL and explicit web research tasks skip workspace indexing, local tools, notes and previous dialogue. Provide the URL again for a self-contained follow-up. A URL starts with `web_fetch`, while a search starts with `web_search`. Mixed tasks retain local context and ask for approval before sending a query or URL. READ mode works without `ORBIT_TOOLS=1`. Search queries go to Firecrawl. GitHub profiles return public metadata, and selected repository URLs return README excerpts. Other pages are read directly without JavaScript. Dynamic sites may require a different public source.

Each turn caches successful reads and searches, budgets 20 retrieval operations (a GitHub profile or repo typically uses two), and limits a fetch to 15 seconds, four redirects, 2 MB per response and 12,000 characters per excerpt. GitHub lists page by 100. Follow `nextOffset` for more text and `nextPage` for more repositories. Tool rows show payload bytes and duration. Model usage is accounted separately.

## Scrolling

Orbit scrolls its own wrapped conversation history in the alternate screen. Wheel and trackpad reports move three visual rows each. Use `orbit --scroll-rows 1` for fine scrolling or `--no-scrollbar` to hide the right-hand position marker. Trackpads depend on the terminal or multiplexer forwarding wheel events. Some terminals intercept modified keys or function keys.

Scrolling up pauses following while output continues. The prompt divider shows **New output** when more arrives. Scroll to the bottom, press Ctrl+End or F10, or submit a prompt to follow again. Menus, file and session lists, permission details and other views receive navigation while open. For long permission requests, page through the details to the end before confirming.

## Reading responses

Use `/view normal` for adaptive prose width, `/view compact` for less spacing and folded routine tools, `/view focus` for narrower prose and fewer hints, or `/view verbose` for expanded tools and additional available usage details. Set `/width 100`, `/width full` or `/width auto`. Code, tables and tool output use the available space. Mouse mode, view and width are saved under `$XDG_CONFIG_HOME/orbit/ui.json` (default `~/.config/orbit/ui.json`). Demo changes are temporary.

Press **Ctrl+F** or enter `/find` to search locally. Search temporarily opens folded content. Enter and Shift+Enter cycle through matches. Esc restores the previous view. Search leaves the draft alone.

Press **F2** to move between headings and code blocks with the arrow keys. Space toggles a fold. Left closes it and Right opens it. Hold Shift with Left or Right to apply to all. Click a disclosure triangle for a single fold. Esc returns to the draft.

Press **F3** to list references in the viewport that match the workspace index. Choose with Up/Down and press Enter to preview a file at the cited line. Alt+Y copies the selected path. Esc returns. Previews require an indexed text file inside the workspace and have a 1 MiB limit. Hidden paths, keys and paths resolving outside the workspace are blocked. Set `ORBIT_OSC8=1` to add a terminal file link to the title of a verified preview. Orbit never opens links automatically.

## Copy and paste

Drag across the conversation, then press **Ctrl+C** or **Alt+Y**. Double-click selects a word, triple-click a logical line. Drag past the conversation edge to scroll. Esc clears the selection first. Visual wraps, code headers, gutters, line numbers and table padding are excluded. Click **Copy** in a completed code header or use Alt+Y on a code block focused with F2. Alt+Y also copies the active patch in the diff viewer, or the latest plain response from the prompt.

Press **F6** or enter **`/mouse`** to switch modes and see the resulting mode in the hints line. In native mode drag to select visible text anywhere, then use your terminal’s copy shortcut (usually Ctrl+Shift+C). Use Ctrl+Shift+V or Shift+Insert for native paste. Bracketed paste inserts a single edit, normalizes line endings, preserves tabs and Unicode, and never confirms a permission. Use a terminal that supports bracketed paste for multiline input. In application mode (the default, also `--mouse`), hold Shift while dragging if your emulator supports overriding mouse capture. Keyboard scrolling and bracketed paste work in both modes.

| Command | Copied text |
| --- | --- |
| `/copy` | Last completed assistant answer as plain text including folded sections |
| `/copy markdown` | Original Markdown including fences and source tables, with terminal controls stripped |
| `/copy selection` | Current application selection |
| `/copy all` | Visible transcript across scroll history, excluding folded content |
| `/copy command` | Last executed Run command as reported by the harness |
| `/copy code 2` | Second complete block in the latest answer, numbered from 1 |
| `/copy error` | Latest execution or connection error |
| `/copy code` | Latest complete fenced block without the fences |
| `/copy diff` | Selected file’s full patch, including folded lines. Leave the diff with Esc first. |

Orbit uses wl-clipboard on Wayland, xclip or xsel on X11, and pbcopy/pbpaste on macOS. If the terminal sends Shift+Insert as a key, Orbit uses the corresponding clipboard reader. Clipboard helpers run on the host running Orbit. Over SSH without a forwarded display or on a headless machine, use your local terminal’s native copy and paste. Missing helpers give a nonfatal status message. For SSH terminals that allow clipboard writes, set `ORBIT_OSC52=1` to enable a fallback for explicit copies only. This sends Base64 content to the terminal, which can ignore or truncate it. Orbit reports the request as sent because there is no acknowledgement. The helper-based paste limit is 4 MiB. Terminal-native bracketed paste does not use that helper.

Only data emitted by the harness can be copied. Some tools report a short result or a command target limited to 512 characters. Review commands before executing them.

## Keyboard

| Keys | Action |
| --- | --- |
| Enter | Send, or queue up to 16 follow-ups while busy |
| Alt+Enter or Ctrl+J | Insert a newline |
| Arrows, Home/End, Ctrl+A/E | Move through graphemes, wrapped rows and history |
| Ctrl+W, Ctrl+U, Delete, Backspace | Delete word, line prefix or adjacent grapheme |
| / and @ | Filter commands or select a workspace file. Use arrows, Tab, Enter and Esc. The picker indexes up to 50,000 ripgrep paths. |
| ! | Run a command through the harness when enabled |
| Tab | Toggle exploration details |
| PageUp/PageDown | Scroll a conversation page with two rows of overlap |
| Ctrl+Up/Down or F7/F8 | Scroll one row |
| Ctrl+Home/End or F9/F10 | Jump to first/latest. Plain Home/End also jump with an empty draft while reading history. |
| Ctrl+C / Alt+Y | Copy selection. Alt+Y also copies the focused block, path, patch or latest answer. |
| Ctrl+F / Enter / Shift+Enter | Search / next / previous |
| F2 / Space / Left or Right | Document navigation / toggle / close or open. Shift applies to all. |
| Alt+Up/Down / Alt+Home / Alt+Right | Previous or next user prompt / response start / next heading |
| F3 / F5 | File references / toggle code line numbers |
| F4 / F11 | Expand the current draft / navigate the outline |
| Ctrl+Z/Y / Ctrl+X | Undo or redo an edit / cut selected prompt text |
| Alt+P/N | Previous or next prompt from local history |
| Shift+arrows | Select prompt text across visual rows |
| Enter / Alt+S in expanded editor | Insert newline / submit |
| Ctrl+S / F4 / Esc in expanded editor | Return with the draft intact |
| ? | Help with an empty draft |
| F6 or `/mouse` | Toggle application scrolling and native selection |
| Ctrl+R | Browse recent sessions. Arrows select and Enter resumes. |
| Ctrl+G | Review changes without losing a draft |
| Tab, Shift+Tab, arrows, PageUp/PageDown, Space in diff | Switch files, scroll, pan and fold the top hunk |
| 1–4 or Up/Down, then Enter | Select and confirm a permission decision. Esc denies. |
| Esc | Close a view or menu, interrupt active work and clear the queue, or clear idle input |

Use `/help`, `/stats`, `/context`, `/cost`, `/memory`, `/diff`, `/resume`, `/mode`, `/clear` and `/exit`. The single configured model is shown by `/model`. The harness compacts automatically during request preparation. `/compact` explains that behavior.

## Offline demo

```sh
orbit --demo --scenario long-prompt
orbit --demo --scenario architecture
orbit --demo --scenario diagrams
orbit --demo --scenario analytics
```

Use F4 on the prefilled question. Try F11, F3, `/diagram` and `/table` on the review. The analytics demo opens Overview. Use Tab to cycle views or Esc followed by `/trace` to inspect the fixture events.

Run `orbit --demo --scenario markdown` for a simulated permission review with streamed Markdown, a table, code, a diff, an error and long tool output. Try Ctrl+Home, Ctrl+F, F2, F3 and `/copy code 2`. Clipboard actions in the demo still use the real clipboard.

From `apps/orbit-tui`, run `python tests/selection.py` after a release build to test SGR drag, OSC 52 and helper failure in a PTY. Use `--wayland` only on a disposable display because it changes that clipboard. Run `cargo test --release viewport_measurement -- --ignored --nocapture` to time cold layout and cached viewport generation.

Run `orbit --demo --scenario long-conversation` for 40 preloaded fixture reviews with tool results and code blocks followed by 500 streamed lines. Try PageUp during streaming, Ctrl+G and Esc to visit the diff, then Ctrl+End to follow.

Run `orbit --demo --no-animations` for a fixed planet frame, or omit the animation flag for the eight-second orbit. Press Enter on an empty prompt to start the Redis scenario. Watch concurrent reads finish in reverse order. Approve the test request, wait for the final message, then open `/diff`. Use Esc to return. Demo history, metrics, timing and code excerpts are fixtures. Demo execution never launches Bun, Git, ripgrep, a shell or a provider.

Enter `failed-tests`, `tool-failure`, `long` or `large-diff` as the demo prompt for alternate scenarios. Press Esc while running to cancel or during a permission request to deny. Use `--demo-empty` for empty history.

## Development

```sh
cd apps/orbit-tui
cargo fmt --check
cargo check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --release
python3 tests/terminal_smoke.py
python3 tests/workflows.py
python3 tests/integration.py
cd ../anthropic
bun run typecheck
bun test ./src
```

The integration test uses temporary credentials, a clipboard stand-in and an offline SDK stream through the release client and the actual agent loop. It checks workspace isolation, login, retry and logout. The Linux PTY smoke test runs an approved `pwd` in a temporary directory, checks demo cancellation, resizes the terminal and compares termios before and after Ctrl+D and SIGTERM. The SDK fixture feeds local SSE data into a subprocess. No provider credits are required for verification.

The Rust event loop selects keyboard, paste, resize, metadata, agent events and monotonic animation timers. Bounded channels carry 32 commands and 256 events. Up to 128 queued events are applied before drawing. Ratatui updates changed cells. Conversation blocks retain Markdown source and parsed logical lines. The visual cache maps each wrapped row to byte ranges in those lines. Resizing reflows parsed blocks. Selection and search overlays are painted only for visible rows. Diff syntax colouring runs on visible rows.

The child receives the launch directory through `ORBIT_ROOT`. JSON Lines v1 reserves stdout for protocol events. Rust isolates stderr. A request ID correlates each submit, delta, tool, permission decision and terminal outcome. Bun validates commands, assigns session and permission UUIDs, and awaits tool decisions before execution. Rust submits the next queued task only after successful completion. On protocol failure, restart Orbit after correcting the dependency or harness error.

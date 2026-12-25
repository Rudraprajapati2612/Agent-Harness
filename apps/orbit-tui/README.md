# Orbit v0.1.0

Intelligence. Without waste.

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

Set `AICREDITS_API_KEY` in your environment or the harness's private Bun environment file before sending a model prompt. Orbit uses the existing AI Credits endpoint and `anthropic/claude-haiku-5-5`. The provider must support Anthropic Messages streaming. A missing key produces a visible error. Normal launches never switch to the demo.

Use `--no-animations` for static art and spinner, or set `NO_COLOR=1` to disable colours. Orbit uses the alternate screen, bracketed paste and mouse wheel capture. Ctrl+D or Ctrl+C exits.

## Launch from another project

The easiest local installation is a symlink to the release binary. From the monorepo root, run the following commands once. Keep the checkout and its Bun dependencies installed.

```sh
bun run orbit:build
mkdir -p "$HOME/.local/bin"
ln -s "$PWD/apps/orbit-tui/target/release/orbit" "$HOME/.local/bin/orbit"
export PATH="$HOME/.local/bin:$PATH"
```

Add the PATH export to your shell profile if needed. You can now run `orbit` from any project. For a copied binary or `cargo install --path apps/orbit-tui --locked`, set `ORBIT_HARNESS` to the absolute path of the trusted `apps/anthropic/src/orbit.ts` entry point, or symlink that file to `~/.config/orbit/harness.ts`. Orbit resolves that path independently of the launch directory.

## Tools and privacy

The existing harness starts with read-only project tools, notes and repository retrieval. Prompting it can send project data, including AGENTS.md, repository hints and tool results, to the configured provider. Use only workspaces you trust. File mentions insert paths. They do not attach file contents.

Set `ORBIT_TOOLS=1` before launch to enable Agent mode with approval-gated writes and POSIX shell commands. For example, run `ORBIT_TOOLS=1 orbit`, enter `!pwd`, review the operation and press Enter. Direct shell input needs no model key. Shift+Tab switches between Read and Agent when enabled. The original standalone agent CLI retains its original read-only tools.

- Review the entire operation before approving. Shell commands run with your account's privileges and can access files outside the workspace or the network. Orbit provides a permission check, not an OS sandbox. Do not enter secrets. Shell previews and stored transcripts cannot reliably detect arbitrary credentials.
- Session grants match an exact command and workspace. A script invoked by that command can change. Prefer Allow once. Mode changes, session changes and disconnects clear grants. Explain leaves the request pending. Cancellation aborts model streaming and kills the foreground shell process group. Other existing tools finish their current call before cancellation is acknowledged. Completed writes remain on disk.
- The write tool creates or replaces UTF-8 files in existing project directories. It rejects hidden paths, symlinks, several key file extensions, binary input and existing files over 256,000 bytes. Proposed content is limited to 128,000 UTF-16 units. The permission preview reports path, operation and line counts. Explain shows the content hash. The tool rechecks the original snapshot after approval.
- `/diff` shows the latest approved write per file in the current process, including outside Git repositories. It uses Git's no-index diff on temporary before/after snapshots. It does not label working-tree edits or arbitrary shell effects as Orbit writes. The viewer accepts unified hunks, empty files, deletion hunks and textual rename/binary summaries. There are no dedicated rename or delete tools.
- Visible model exchanges, recent notes and usage are stored under `~/.local/state/orbit/<workspace hash>/` with private file permissions. Set `ORBIT_HISTORY=0` to disable persistence. Resume restores visible messages and usage. Each new task gets a fresh repository index, up to eight preceding exchanges within a byte cap, and up to five prior notes. Raw tool transcripts, approvals, shell output and diffs are not persisted by Orbit. `/clear` only clears the display.

## Configuration and metrics

| Variable | Meaning |
| --- | --- |
| `AGENT_BUDGET` | Configured context budget in tokens, default 32,000. The harness reserves space for output and safety margin. |
| `AGENT_CACHE=1` | Enable the existing ephemeral cache breakpoint. |
| `AGENT_WEB=1` | Enable the harness's optional Firecrawl tools. Requires `FIRECRAWL_API_KEY`. |
| `ORBIT_USD_PER_MTOK` | Four comma-separated provider prices in USD per million tokens, ordered as ordinary input, output, cache read, cache creation. Leave unset when unknown. |

The footer shows cumulative input including cache reads and writes, cumulative output, estimated cost and last request occupancy relative to the configured budget. Occupancy uses the latest input plus output. It is distinct from cumulative usage and may differ from provider capacity. A dash means unavailable. There is no provider price catalogue, dollar limit or standardized test reporter. Exit status alone never implies a passing test count. Cost covers reported model tokens only.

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
| PageUp/PageDown, mouse wheel | Scroll conversation. Home and End jump while scrolled. |
| Ctrl+R | Browse recent sessions. Arrows select and Enter resumes. |
| Ctrl+G | Review changes without losing a draft |
| Tab, Shift+Tab, arrows, PageUp/PageDown, Space in diff | Switch files, scroll, pan and fold the top hunk |
| 1–4 or Up/Down, then Enter | Select and confirm a permission decision. Esc denies. |
| Esc | Close a view or menu, interrupt active work and clear the queue, or clear idle input |

Use `/help`, `/stats`, `/context`, `/cost`, `/memory`, `/diff`, `/resume`, `/mode`, `/clear` and `/exit`. The single configured model is shown by `/model`. The harness compacts automatically during request preparation. `/compact` explains that behavior.

## Offline demo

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
cd ../anthropic
bun run typecheck
bun test ./src
```

The Linux PTY smoke test runs an approved `pwd` in a temporary directory, checks demo cancellation, resizes the terminal and compares termios before and after Ctrl+D and SIGTERM. The SDK fixture feeds local SSE data into a subprocess. No provider credits are required for verification.

The Rust event loop selects keyboard, paste, resize, metadata, agent events and monotonic animation timers. Bounded channels carry 32 commands and 256 events. Up to 128 queued events are applied before drawing. Ratatui updates changed cells. Conversation rows are cached by logical line and width. Diff syntax colouring runs on visible rows.

The child receives the launch directory through `ORBIT_ROOT`. JSON Lines v1 reserves stdout for protocol events. Rust isolates stderr. A request ID correlates each submit, delta, tool, permission decision and terminal outcome. Bun validates commands, assigns session and permission UUIDs, and awaits tool decisions before execution. Rust submits the next queued task only after successful completion. On protocol failure, restart Orbit after correcting the dependency or harness error.

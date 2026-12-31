# Orbit offline terminal buffers

These excerpts come from Ratatui TestBackend with deterministic demo data. Terminal colors, cursor and attributes are omitted. Wide graphemes occupy extra buffer cells. Trailing whitespace and empty margins are trimmed.

Regenerate all 100 captures from the crate directory.

```sh
mkdir -p /tmp/orbit-snapshots
ORBIT_SNAPSHOTS=/tmp/orbit-snapshots cargo test scenario_buffers
```

## Conversation, collapsed prompt and grouped activity · 80x24

````text
  ◎ ORBIT v0.1.0                                 ~/projects/hydra-market  main
  ────────────────────────────────────────────────────────────────────────────
  │ USER                                                   Copy · Reuse · Edit ┃
  │ 1. Check the event pipeline and cite the evidence.                         ┃
  │ 2. Check the event pipeline and cite the evidence.                         │
  │ 3. Check the event pipeline and cite the evidence.                         │
  │ 4. Check the event pipeline and cite the evidence.                         │
  │ 5. Check the event pipeline and cite the evidence.                         │
    ▸ Show full prompt · 19 more rows                                          │
    ▸ Activity · 2 updates · Tab to expand                                     │
                                                                               │
    ORBIT                                                                      │
    ▾ 01  Ingestion                                                            │
                                                                               │
    The watcher subscribes to slot updates and forwards each signature with    │
    its observed slot. Check the approval boundary in src/index.ts:3-5.        │
                                                                               │
    ▾ 02  Transport                                                            │
                                                                               │
    ↓ More below · 108 lines below · 13% read · Ctrl+End Latest ──────────────
   ❯ What are we building today?
  ────────────────────────────────────────────────────────────────────────────
  Enter Submit · Alt+Enter New line · @ Files · / Commands · ? Help
  ◎ AGENT  Sonnet  main                       In 0  Out 0  Cost $0.000  ctx 0%
````

## Normal multiline draft · 100x30

````text
             ▄▄▄▄   ▄▀▀▀▄ █▀▀▄ █▀▀▄ ▀█▀ ▀▀█▀▀
      ▄███████▄·▀   █ ◦ █ █▄▄▀ █▀▀▄  █    █
     ▄███████◆◦     ▀▄▄▄▀ ▀  ▀ ▀▀▀  ▄█▄   ▀
   ▄█▀█▀▀█▀▀▀▀
   ▀▀▀▀             Orbit v0.1.0 │ Intelligence. Without waste.
  ────────────────────────────────────────────────────────────────────────────────────────────────
  Workspace   ~/projects/hydra-market      Recent sessions                    ↑/↓ · Enter · Ctrl+R
  Branch      main                          ▸ Implement Rust matching engine               2h ago
  Model       Claude Sonnet                   Optimize Redis caching                    Yesterday
  Mode        Agent                           Fix gRPC authentication middleware           2d ago
  ────────────────────────────────────────────────────────────────────────────────────────────────
  /resume Resume previous session   /stats View efficiency analytics   /help Keyboard shortcuts






  ────────────────────────────────────────────────────────────────────────────────────────────────
   ❯ 093  Trace event → queue → consumer · 東 京  👩‍💻  · preserve é and tabs.                        │
     094  Trace event → queue → consumer · 東 京  👩‍💻  · preserve é and tabs.                        │
     095  Trace event → queue → consumer · 東 京  👩‍💻  · preserve é and tabs.                        │
     096  Trace event → queue → consumer · 東 京  👩‍💻  · preserve é and tabs.                        │
     097  Trace event → queue → consumer · 東 京  👩‍💻  · preserve é and tabs.                        │
     098  Trace event → queue → consumer · 東 京  👩‍💻  · preserve é and tabs.                        │
     099  Trace event → queue → consumer · 東 京  👩‍💻  · preserve é and tabs.                        │
     100  Trace event → queue → consumer · 東 京  👩‍💻  · preserve é and tabs.                        ┃
   Editing · 100 lines · Ln 100, Col 66 · F4 Expand
  Enter Submit · Alt+Enter New line · @ Files · / Commands · ? Help
  ◎ AGENT  Claude Sonnet  main
````

## Expanded draft · 80x24

````text
  ◎ ORBIT v0.1.0                                 ~/projects/hydra-market  main
  ────────────────────────────────────────────────────────────────────────────
  ────────────────────────────────────────────────────────────────────────────
   ❯ 083  Trace event → queue → consumer · 東 京  👩‍💻  · preserve é and tabs.    │
     084  Trace event → queue → consumer · 東 京  👩‍💻  · preserve é and tabs.    │
     085  Trace event → queue → consumer · 東 京  👩‍💻  · preserve é and tabs.    │
     086  Trace event → queue → consumer · 東 京  👩‍💻  · preserve é and tabs.    │
     087  Trace event → queue → consumer · 東 京  👩‍💻  · preserve é and tabs.    │
     088  Trace event → queue → consumer · 東 京  👩‍💻  · preserve é and tabs.    │
     089  Trace event → queue → consumer · 東 京  👩‍💻  · preserve é and tabs.    │
     090  Trace event → queue → consumer · 東 京  👩‍💻  · preserve é and tabs.    │
     091  Trace event → queue → consumer · 東 京  👩‍💻  · preserve é and tabs.    │
     092  Trace event → queue → consumer · 東 京  👩‍💻  · preserve é and tabs.    │
     093  Trace event → queue → consumer · 東 京  👩‍💻  · preserve é and tabs.    │
     094  Trace event → queue → consumer · 東 京  👩‍💻  · preserve é and tabs.    │
     095  Trace event → queue → consumer · 東 京  👩‍💻  · preserve é and tabs.    │
     096  Trace event → queue → consumer · 東 京  👩‍💻  · preserve é and tabs.    │
     097  Trace event → queue → consumer · 東 京  👩‍💻  · preserve é and tabs.    │
     098  Trace event → queue → consumer · 東 京  👩‍💻  · preserve é and tabs.    │
     099  Trace event → queue → consumer · 東 京  👩‍💻  · preserve é and tabs.    │
     100  Trace event → queue → consumer · 東 京  👩‍💻  · preserve é and tabs.    ┃
   Editing · 100 lines · Ln 100, Col 66 · 7044 chars · ~2217 tokens
  Enter Newline  F4/Esc/^S Back  Alt+S Send  ^Z/Y Undo/Redo  ^C/X Copy/Cut
  ◎ AGENT  Sonnet  main
````

## Inline diagrams · 80x24

````text
  ◎ ORBIT v0.1.0                                 ~/projects/hydra-market  main
  ────────────────────────────────────────────────────────────────────────────
    ORBIT                                                                      ┃
    ▾ Architecture · 2 components · 1 connection                   Open · Copy ┃
  ┌───────┐                                                                    │
  │   A   │                                                                    │
  └───┬───┘                                                                    │
      │                                                                        │
      │                                                                        │
      ▼                                                                        │
  ┌───┴───┐                                                                    │
  │   B   │                                                                    │
  └───────┘                                                                    │
                                                                               │
    ▾ Architecture · 3 components · 2 connections                  Open · Copy │
  ┌──────────┐   ┌──────────┐   ┌──────────┐                                   │
  │  Client  ├──▶┤   API    ├──▶┤ Database │                                   │
  └──────────┘   └──────────┘   └──────────┘                                   │
                                                                               │
    ↓ More below · 98 lines below · 14% read · Ctrl+End Latest ───────────────
   ❯ What are we building today?
  ────────────────────────────────────────────────────────────────────────────
  Enter Submit · Alt+Enter New line · @ Files · / Commands · ? Help
  ◎ AGENT  Sonnet  main
````

## Focused architecture · 160x50

````text
  ◎ ORBIT v0.1.0                                                                                                                 ~/projects/hydra-market  main
  ────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────
  Architecture  1/1 · 10 components · 9 connections
  ↔↕ Pan  Tab Node  Space Info  ± IDs  S Source  L List  Y Copy  E Export  Esc
            ┌───────────────┐
            │ RPC provider  │
            └───────┬───────┘
                    │
                    │ WebSocket
                    ▼
            ┌───────┴───────┐
            │    Watcher    │
            └───────┬───────┘
                    │
                    │
                    ▼
            ┌───────┴───────┐
            │    Parser     │
            └───────┬───────┘
                    │
          ┌─────────┴─────────┐
          ▼                   ▼
  ┌───────┴───────┐   ┌───────┴───────┐
  │  Event queue  │   │     Redis     │
  └───────┬───────┘   └───────────────┘
          │
          └─────────┐
                    ▼
            ┌───────┴───────┐
            │ Alert service │
            └───────┬───────┘
                    │
          ┌─────────┴┄┄┄┄┄┄┄┄┄┐
          ▼                   ▼
  ┌───────┴───────┐   ┌───────┴───────┐
  │  PostgreSQL   │   │  Dispatcher   │
  └───────────────┘   └───────┬───────┘
                              │
          ┌───────────────────┤
          ▼                   ▼
  ┌───────┴───────┐   ┌───────┴───────┐
  │    Discord    │   │   Telegram    │
  └───────────────┘   └───────────────┘
    Alert service ┄→ Dispatcher   unverified





  ◎ AGENT  Sonnet  main                                                                                              In 0  Out 0  Cost $0.000  ctx 0/200.0k 0%
````

## Unsupported syntax · 80x24

````text
  ◎ ORBIT v0.1.0                                 ~/projects/hydra-market  main
  ────────────────────────────────────────────────────────────────────────────
  Architecture  8/9 · Source fallback
  ↔↕ Pan  Tab Node  Space Info  ± IDs  S Source  L List  Y Copy  E Export  Esc
  sequenceDiagram
  A->>B: Hello

















  ◎ AGENT  Sonnet  main
````

## Wide outline · 160x50

````text
  ◎ ORBIT v0.1.0                                                                                                                 ~/projects/hydra-market  main
  ────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────
  │ USER                                                                                         Copy · Reuse · Edit  Outline · Enter Jump · Space Fold
  │ 1. Check the event pipeline and cite the evidence.                                                                / Filter    · Esc Back
  │ 2. Check the event pipeline and cite the evidence.                                                                01  ▾ Ingestion
  │ 3. Check the event pipeline and cite the evidence.                                                                02  ▾ Transport
  │ 4. Check the event pipeline and cite the evidence.                                                                03  ▾ Parsing
  │ 5. Check the event pipeline and cite the evidence.                                                                04  ▾ Event queue
    ▸ Show full prompt · 19 more rows                                                                                 05  ▾ Redis
    ▸ Activity · 2 updates · Tab to expand                                                                            06  ▾ Storage
                                                                                                                      07  ▾ Retries
    ORBIT                                                                                                             08  ▾ Duplicates
    ▾ 01  Ingestion                                                                                                   09  ▾ Notifications
                                                                                                                      10  ▾ Permissions
    The watcher subscribes to slot updates and forwards each signature with its observed slot. Check the approval     11  ▾ Evidence
    boundary in src/index.ts:3-5.                                                                                     12  ▾ Observability
                                                                                                                      13  ▾ Recovery
    ▾ 02  Transport                                                                                                   14  ▾ Architecture
                                                                                                                      15  ▾ Remaining work
    The client reconnects after a dropped stream. A reconnect alone cannot prove every update was delivered.

    ▾ 03  Parsing

    The parser extracts the signature before enqueueing work. Identical signatures can arrive on separate
    connections.

    ▾ 04  Event queue

    Partitioning by account keeps related updates ordered within one consumer group.

    ▾ 05  Redis

    The deduplication key expires after the retry window. A delayed replay can outlive that key.

    ▾ 06  Storage

    PostgreSQL owns the durable notification record. Inspect the insert and acknowledgement sequence together.

    ▾ 07  Retries

    Retry only after classifying a transport failure. Track attempts by destination.

    ▾ 08  Duplicates

    A process can exit after delivery but before acknowledgement. A unique delivery key bounds duplicate writes.

    ▾ 09  Notifications

    Discord and Telegram have separate delivery budgets. A slow destination should leave the other runnable.
  ◎ AGENT  Sonnet  main                                                                                              In 0  Out 0  Cost $0.000  ctx 0/200.0k 0%
````

## Source preview · 80x24

````text
  ◎ ORBIT v0.1.0                                 ~/projects/hydra-market  main
  ────────────────────────────────────────────────────────────────────────────
  Enter Preview · Drag lines · Y Copy · Alt+Y Path · ←→ Pan · E Editor · Esc
  src/index.ts · current workspace snapshot
       1  type Decision = 'once' | 'session' | 'deny';
       2
       3  export function finish(allowed: boolean, remember: boolean) {
       4      return { allowed, remember };
       5  }














  ◎ AGENT  Sonnet  main                       In 0  Out 0  Cost $0.000  ctx 0%
````

## Table viewer · 100x30

````text
  ◎ ORBIT v0.1.0                                                     ~/projects/hydra-market  main
  ────────────────────────────────────────────────────────────────────────────────────────────────
  Tab Cell  ←→ Pan  Shift+↑↓ Select  Y Cell  R Rows  M Markdown  T TSV  Esc
  Component   Boundary                                 Evidence
  Gateway     authorize()                              src/index.ts:3-5
  Worker      Queue acknowledgements and retry order   Needs runtime trace
  Database    Durable event identifier                 Schema review pending






















  ◎ AGENT  Sonnet  main                                  In 0  Out 0  Cost $0.000  ctx 0/200.0k 0%
````

## Analytics · 120x40

````text
  ◎ ORBIT v0.1.0                                                                         ~/projects/hydra-market  main
  ────────────────────────────────────────────────────────────────────────────────────────────────────────────────────
   Overview  Tokens  Context  Tools  Timeline                                                         Tab / ⇧Tab · Esc
  ────────────────────────────────────────────────────────────────────────────────────────────────────────────────────
  TOKEN USAGE                                               PERFORMANCE
  Input tokens                                      144100  LLM requests                                           6
  Output tokens                                       4800  Tool executions                                        5
  Cache reads                                        63400  Total execution time                              19.00s
  Cache writes                                        3600  First token                                        0.42s
  Uncached input                                     77100

  CONTEXT                                                   COST
  Context budget                                     65536  Estimated session cost                               N/A
  Last context used                                  14000  Cache hit ratio                                      44%
  Last utilization                ████░░░░░░░░░░░░░░░░ 21%  Budget                                               N/A
  Peak context used                                  58200
  Peak utilization                                     89%
  Context resets                                         1

  TESTS
  Passed / failed / skipped                      — / — / —

  ────────────────────────────────────────────────────────────────────────────────────────────────────────────────────
  Recent requests · provider input ↓  output ↑ · context occupancy
   R1   4.1k↓ 800↑  3100ms  █░░░░░░░░░ 7%  4.9k  tool_use
   R2   12.4k↓ 800↑  3100ms  ██░░░░░░░░ 20%  13.2k  tool_use
   R3   21.8k↓ 800↑  3100ms  ███░░░░░░░ 34%  22.6k  tool_use
   R4   35.2k↓ 800↑  3100ms  ██████░░░░ 55%  36.0k  tool_use
   R5   57.4k↓ 800↑  3100ms  █████████░ 89%  58.2k  tool_use
   R6   13.2k↓ 800↑  3100ms  ██░░░░░░░░ 21%  14.0k  end_turn









  ◎ AGENT  Sonnet  main                                                            144.1k↓ 4.8k↑   ctx 14.0k/65.5k 21%
````

## Context growth · 80x24

````text
  ◎ ORBIT v0.1.0                                 ~/projects/hydra-market  main
  ────────────────────────────────────────────────────────────────────────────
   Overview  Tokens  Context  Tools  Timeline                 Tab / ⇧Tab · Esc
  Context growth · last 14000/65536 · peak 58200 · 51536 left
  Output reserve 4096 · safety 2048 · session resets 1
  Trace · Checkpoints 1 · Results pruned 2 · Exchanges compacted 3
  ↑↓ Request · Enter Details · ←→ Scroll details · bars show context
   R1      4.9k  ██░░░░░░░░░░░░░░░░░░░░░░ 7%  tool_use
   R2     13.2k  █████░░░░░░░░░░░░░░░░░░░ 20%  tool_use
   R3     22.6k  ████████░░░░░░░░░░░░░░░░ 34%  tool_use
   R4     36.0k  █████████████░░░░░░░░░░░ 55%  tool_use · pruned
   R5     58.2k  █████████████████████░░░ 89%  tool_use · compacted
   R6     14.0k  █████░░░░░░░░░░░░░░░░░░░ 21%  end_turn · checkpoint










  ◎ AGENT  Sonnet  main                                144.1k↓ 4.8k↑   ctx 21%
````

## Trace · 100x30

````text
  ◎ ORBIT v0.1.0                                                     ~/projects/hydra-market  main
  ────────────────────────────────────────────────────────────────────────────────────────────────
  Execution trace · current run · Esc Return
  ↑↓ Request · Enter Details · ←→ Scroll details · bars show context
   R1   investigation · ~4.2k input · 0 pruned · 0 compacted
   R1   4.1k↓ 800↑  3100ms  █░░░░░░░░░ 7%  4.9k  tool_use
   R1     ✓ Read local  80ms  3400 B  src/middleware/rate-limit.ts
   R2   investigation · ~12.5k input · 0 pruned · 0 compacted
   R2   12.4k↓ 800↑  3100ms  ██░░░░░░░░ 20%  13.2k  tool_use
   R2     ✓ Read local  80ms  6800 B  src/index.ts
   R3   investigation · ~21.9k input · 0 pruned · 0 compacted
   R3   21.8k↓ 800↑  3100ms  ███░░░░░░░ 34%  22.6k  tool_use
   R3     ✗ Read local  80ms  10200 B  tests/rate-limit.test.ts
   R4   investigation · ~35.3k input · 2 pruned · 0 compacted
   R4   35.2k↓ 800↑  3100ms  ██████░░░░ 55%  36.0k  tool_use
   R4     ✓ Read local  80ms  13600 B  src/middleware/rate-limit.ts
   R5   investigation · ~57.5k input · 0 pruned · 3 compacted
   R5   57.4k↓ 800↑  3100ms  █████████░ 89%  58.2k  tool_use
   R5     ✓ Read local  80ms  17000 B  src/index.ts
   R6   synthesis · ~13.3k input · 0 pruned · 0 compacted · checkpoint
   R6   13.2k↓ 800↑  3100ms  ██░░░░░░░░ 21%  14.0k  end_turn








  ◎ AGENT  Sonnet  main                                        144.1k↓ 4.8k↑   ctx 14.0k/65.5k 21%
````

## Request detail · 120x40

````text
  ◎ ORBIT v0.1.0                                                                         ~/projects/hydra-market  main
  ────────────────────────────────────────────────────────────────────────────────────────────────────────────────────
  Execution trace · current run · Esc Return
  ↑↓ Request · Enter Details · ←→ Scroll details · bars show context
   R1   4.1k↓ 800↑  3100ms  █░░░░░░░░░ 7%  4.9k  tool_use
         ~4220 input · 4096 output reserve · 2048 safety
         dialogue  ~1100
         result  ~2100
         system  ~900
         Offline demo · First text 420ms · tool_use
         4100 in · 800 out · 0 cache read · 400 written
         Read local · 3400 B · 80ms
         src/middleware/rate-limit.ts  offset —  limit —
   R1     ✓ Read local  80ms  3400 B  src/middleware/rate-limit.ts
   R2   investigation · ~12.5k input · 0 pruned · 0 compacted
   R2   12.4k↓ 800↑  3100ms  ██░░░░░░░░ 20%  13.2k  tool_use
   R2     ✓ Read local  80ms  6800 B  src/index.ts
   R3   investigation · ~21.9k input · 0 pruned · 0 compacted
   R3   21.8k↓ 800↑  3100ms  ███░░░░░░░ 34%  22.6k  tool_use
   R3     ✗ Read local  80ms  10200 B  tests/rate-limit.test.ts
   R4   investigation · ~35.3k input · 2 pruned · 0 compacted
   R4   35.2k↓ 800↑  3100ms  ██████░░░░ 55%  36.0k  tool_use
   R4     ✓ Read local  80ms  13600 B  src/middleware/rate-limit.ts
   R5   investigation · ~57.5k input · 0 pruned · 3 compacted
   R5   57.4k↓ 800↑  3100ms  █████████░ 89%  58.2k  tool_use
   R5     ✓ Read local  80ms  17000 B  src/index.ts
   R6   synthesis · ~13.3k input · 0 pruned · 0 compacted · checkpoint
   R6   13.2k↓ 800↑  3100ms  ██░░░░░░░░ 21%  14.0k  end_turn











  ◎ AGENT  Sonnet  main                                                            144.1k↓ 4.8k↑   ctx 14.0k/65.5k 21%
````

## Timeline · 80x24

````text
  ◎ ORBIT v0.1.0                                 ~/projects/hydra-market  main
  ────────────────────────────────────────────────────────────────────────────
   Overview  Tokens  Context  Tools  Timeline                 Tab / ⇧Tab · Esc
  ↑↓ Request · Enter Details · ←→ Scroll details · bars show context
   R1   4.1k↓ 800↑  3100ms  █░░░░░░░░░ 7%  4.9k  tool_use
   R2   12.4k↓ 800↑  3100ms  ██░░░░░░░░ 20%  13.2k  tool_use
   R3   21.8k↓ 800↑  3100ms  ███░░░░░░░ 34%  22.6k  tool_use
   R4   35.2k↓ 800↑  3100ms  ██████░░░░ 55%  36.0k  tool_use
   R5   57.4k↓ 800↑  3100ms  █████████░ 89%  58.2k  tool_use
   R6   13.2k↓ 800↑  3100ms  ██░░░░░░░░ 21%  14.0k  end_turn













  ◎ AGENT  Sonnet  main                                144.1k↓ 4.8k↑   ctx 21%
````

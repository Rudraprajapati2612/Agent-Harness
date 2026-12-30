# How Orbit handles permission decisions

An operation can span several terminal frames. The **visible request** belongs to one tool call, even if the conversation moves while the user reviews it. See `src/index.ts:3` and `src/middleware/auth.ts:3` in this offline fixture.

## 1. Request and correlation

1. The worker describes the proposed operation.
   - Include the working directory and purpose.
   - Keep the exact shell command available for review.
2. The terminal waits for an *explicit* decision.
   - [x] Match the request and permission identifiers.
   - [ ] Simulate a disconnect during review.

> Input already waiting in the terminal must never confirm a newly displayed request.

### Decision matrix

| Decision | Rust | Backend | Effect |
|---|---|---|---|
| Once | `Decision::Once` | `finish(true, false)` | Execute once |
| Session | `Decision::Session` | `finish(true, true)` | Remember approval for matching operations in this session |
| Deny | `Decision::Deny` | `finish(false, false)` | Reject execution |

## 2. Mapping a decision

The worker keeps the decision separate from the lifetime of the prompt. In this small example, a session decision is the only one that persists beyond the current operation.

```typescript
type Decision = 'once' | 'session' | 'deny';

export function decide(value: Decision) {
    const remember = value === 'session';
    return finish(value !== 'deny', remember);
}
```

### Checking a reply

```rust
fn accept(pending: Option<u64>, reply: u64) -> bool {
    // A late reply cannot approve another request.
    matches!(pending, Some(id) if id == reply)
}
```

#### Example event

```json
{
    "request": 42,
    "decision": "once",
    "remember": false
}
```

## 3. Handling cancellation

Keep the draft intact when the worker stops. Show the last observable event and retain the previous result for inspection. A timeout is ~~success~~ an incomplete operation.

```bash
# Example only
cargo test --offline -- permission
```

---

## 4. Review checklist

- Compare the recorded decision with the visible command.
- Inspect the [local fixture](src/index.ts) and the diff with Ctrl+G.
- Try selecting **文件**, café, é and 👩‍💻 across a wrap.
- Search for `finish`, then use Shift+Enter to return to the previous match.

```diff
- finish(true, true)
+ finish(true, false)
```

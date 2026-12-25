# Using the context manager

Create one manager per read-only task. Bun and ripgrep (`rg` on PATH) are required.
Initialize once. Call `build()` just before each model request. The caller owns the
model, output allowance, stop handling and turn limit.

```ts
import { ContextManager } from "../ContextManager/manager";
import { executeCall } from "../tools/core/executor";

const manager = await ContextManager.initialize({ root, task });

// Inside your loop, before each request
const request = manager.build();
const response = await client.messages.create({ model, max_tokens: 4096, ...request });

// In the tool_use branch, after checking the stop reason
if (response.stop_reason === "tool_use") {
  const results = [];
  for (const call of response.content) {
    if (call.type === "tool_use") {
      results.push(await executeCall(manager.toolContext, call, manager.registry));
    }
  }
  manager.recordTurn(response.content, results);
}
```

The manager retains completed tool exchanges in memory. Each build reads the
registry again and appends fresh navigation hints to the final user message
after any tool results. Hints use the task and recent local sources. Pass an
optional search phrase to `build(focus)` to refine ranking. The raw exchanges
are preserved without hints. History compaction and persistent notes are out of scope.

Search uses an initialization snapshot. Reinitialize after project changes.
The index contains up to 3,000 text files, 1 MiB per file and 16 MiB overall.
Hidden, ignored, binary, dependency, generated, logs and bench files are
excluded from discovery. Exclusions are search filters, not permissions for
direct file reads. Use the isolated project copy for evaluation.

`search_files` matches partial paths. `search_content` matches exact text.
Both accept a project-relative path scope. Search pagination counts matches.
Each content hit gives a one-based line and a zero-based UTF-16 offset for
`read_files`. Structured reads default to 12,000 UTF-16 units. Pass
`metadata.nextOffset` as the next offset to continue. The legacy string API
still reads the full file when given only a path.

Run the offline tests from apps/anthropic with
`bun test src/ContextManager/manager.test.ts`.

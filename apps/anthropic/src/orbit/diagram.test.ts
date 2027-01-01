import { expect, test } from "bun:test";
import { diagramFormat, diagramHint } from "./diagram";
test("conditional versioned diagram guidance", () => {
  expect(diagramFormat("draw an architecture diagram", true)).toBe(
    "mermaid-v2",
  );
  expect(
    diagramFormat(
      "generate a backend architecture idagram explaining how services communicat",
      true,
    ),
  ).toBe("mermaid-v2");
  const seq = diagramFormat("Explain it with a sequence diagram.", true);
  expect(seq).toBe("sequence-v1");
  expect(diagramHint(seq!)).toContain("sequenceDiagram");
  expect(diagramHint(seq!)).not.toContain("flowchart");
  expect(diagramFormat("sequence diagram", false)).toBeUndefined();
  expect(diagramFormat("system design", false)).toBeUndefined();
  expect(diagramFormat("review this repository", true)).toBeUndefined();
});

import { mkdtemp, rm, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { tmpdir } from "node:os";
import { spawn } from "node:child_process";
import { createInterface } from "node:readline";

test("offline UI metrics contain accounting without replaying tool bodies", async () => {
  const root = await mkdtemp(join(tmpdir(), "orbit-metrics-"));
  await writeFile(join(root, "input.txt"), "fixture value");
  const child = spawn(
    process.execPath,
    [
      "--no-env-file",
      "--preload",
      join(import.meta.dir, "stream.fixture.ts"),
      join(import.meta.dir, "../orbit.ts"),
    ],
    {
      env: {
        HOME: root,
        PATH: process.env.PATH,
        ORBIT_ROOT: root,
        ORBIT_HISTORY: "0",
        ORBIT_UI_EVENTS: "1",
        AICREDITS_API_KEY: "offline-fixture",
      },
    },
  );
  try {
    child.stdin.write(
      JSON.stringify({
        v: 1,
        id: 1,
        type: "submit",
        text: "Draw an architecture diagram",
      }) + "\n",
    );
    const metrics = [];
    let done = false;
    for await (const line of createInterface({ input: child.stdout })) {
      const packet = JSON.parse(line);
      if (packet.type === "metric") metrics.push(packet.metric);
      if (packet.type === "error" || packet.type === "done") {
        done = packet.type === "done";
        break;
      }
    }
    expect(done).toBe(true);
    expect(metrics.map((m) => m.kind)).toEqual([
      "context",
      "model",
      "tool",
      "context",
      "model",
    ]);
    expect(metrics[0].format).toBe("mermaid-v2");
    expect(metrics[1]).toMatchObject({
      input: 26,
      read: 4,
      write: 2,
      output: 5,
      stop: "tool_use",
    });
    expect(metrics[2]).toMatchObject({ path: "input.txt", ok: true });
    expect(metrics[2].bytes).toBeGreaterThan(0);
    expect(JSON.stringify(metrics)).not.toMatch(
      /fixture value|offline-fixture|Visible answer|messages|system prompt/,
    );
  } finally {
    child.stdin.end();
    child.kill();
    await rm(root, { recursive: true, force: true });
  }
});

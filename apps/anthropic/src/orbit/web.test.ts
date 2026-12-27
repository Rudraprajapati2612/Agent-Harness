import { expect, test } from "bun:test";
import { runAgent } from "../agent/agent";
import { createRegistry } from "../tools";
import { ContextManager } from "../ContextManager/manager";
import { executeCall } from "../tools/core/executor";
import {
  publicURL,
  publicAddress,
  timed,
  checkStatus,
  WebError,
  type Read,
} from "../tools/web_search/http";
import { intent, orbitRegistry } from "./web";
import { mkdtemp, rm, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { tmpdir } from "node:os";
import { spawn } from "node:child_process";
import { createInterface } from "node:readline";

const task =
  "https://github.com/example/\ncheckout this repo and list out good projects";
const root = tmpdir();
function fixture(body: string, type = "text/html"): Read {
  return async (url) => ({ body, url, type, headers: new Headers() });
}

test("external request has web schemas without workspace evidence or shell access", async () => {
  const registry = createRegistry({ web: true, local: false });
  const m = await ContextManager.initialize({
    root,
    task,
    external: true,
    registry,
  });
  const req = JSON.parse(JSON.stringify(m.build()));
  expect(req.tools.map((t: any) => t.name)).toEqual([
    "web_search",
    "web_fetch",
  ]);
  expect(req.tools[1].input_schema.required).toEqual(["url"]);
  expect(req.tools[0].input_schema.required).toEqual(["query"]);
  expect(JSON.stringify(req)).not.toContain("Repository navigation");
  expect(req.system).not.toContain("top_level_files");
  expect(
    (
      await executeCall(
        m.toolContext,
        { name: "read_file", input: { path: "README.md" }, id: "1" },
        registry,
      )
    ).isError,
  ).toBe(true);
  expect(intent(task).external).toBe(true);
  expect(intent("Explain this project's architecture.").external).toBe(false);
  expect(
    intent(
      "Compare my current implementation with the latest official documentation.",
    ).external,
  ).toBe(false);
  expect(intent("Search the web for recent developments").external).toBe(true);
});

test("READ web registry and explicit disable, no shell or write tools", () => {
  const old = { ...process.env };
  try {
    delete process.env.AGENT_WEB;
    delete process.env.FIRECRAWL_API_KEY;
    expect(orbitRegistry(true).list()).toEqual(["web_fetch"]);
    process.env.FIRECRAWL_API_KEY = "fixture";
    expect(orbitRegistry(true).list()).toEqual(["web_search", "web_fetch"]);
    expect(orbitRegistry().list()).not.toContain("run_command");
    process.env.AGENT_WEB = "0";
    expect(orbitRegistry(true).list()).toEqual([]);
  } finally {
    for (const k of ["AGENT_WEB", "FIRECRAWL_API_KEY"])
      if (old[k] === undefined) delete process.env[k];
      else process.env[k] = old[k];
  }
});

test("URL retrieval extracts main text and links, strips active content and caches pages", async () => {
  let requests = 0;
  const read = fixture(
    '<html><title>Guide</title><body><nav>noise</nav><main>use this<script>alert()</script><a href="/docs">docs</a></main></body></html>',
  );
  const registry = createRegistry({
    options: {
      read: (...args) => {
        requests++;
        return read(...args);
      },
    },
  });
  const call = {
    name: "web_fetch",
    id: "one",
    input: { url: "https://example.org/" },
  };
  const first = await executeCall({ root }, call, registry);
  const data = JSON.parse(first.content);
  expect(data.title).toBe("Guide");
  expect(data.content).toContain("use this");
  expect(data.content).not.toMatch(/noise|alert/);
  expect(data.links).toEqual(["https://example.org/docs"]);
  expect(
    JSON.parse((await executeCall({ root }, call, registry)).content).cached,
  ).toBe(true);
  expect(requests).toBe(1);
});

test("GitHub profile, pagination, selected repo, file, issue, pull and org", async () => {
  const repo = {
    private: false,
    full_name: "example/tool",
    html_url: "https://github.com/example/tool",
  };
  const seen: string[] = [];
  const read: Read = async (url) => {
    seen.push(url.pathname + url.search);
    const data =
      url.pathname.startsWith("/users/") && !url.pathname.endsWith("/repos")
        ? {
            login: "example",
            public_repos: 101,
            type: url.pathname.endsWith("org") ? "Organization" : "User",
          }
        : url.pathname.endsWith("/repos")
          ? [repo]
          : /readme|contents/.test(url.pathname)
            ? {
                html_url: repo.html_url,
                encoding: "base64",
                content: Buffer.from("technical design").toString("base64"),
              }
            : /issues|pulls/.test(url.pathname)
              ? { body: "discussion", html_url: repo.html_url }
              : repo;
    return {
      url,
      type: "application/json",
      body: JSON.stringify(data),
      headers: new Headers(),
    };
  };
  const fetch = createRegistry({ options: { read } }).get("web_fetch");
  const get = async (path: string, page = 1) =>
    JSON.parse(
      await fetch.execute(
        { url: "https://github.com/" + path, page },
        { root },
      ),
    );
  expect((await get("example")).nextPage).toBe(2);
  expect((await get("example", 2)).content).toContain("example/tool");
  expect(seen.at(-1)).toContain("per_page=100&page=2");
  expect((await get("example/tool")).content).toContain("technical design");
  expect((await get("example/tool/blob/main/src/index.ts")).kind).toBe(
    "GitHub file",
  );
  expect((await get("example/tool/issues/1")).content).toContain("discussion");
  expect((await get("example/tool/pull/2")).kind).toBe("GitHub pull request");
  expect((await get("orgs/org")).kind).toBe("GitHub organization");
});

test("invalid and redirected destinations, timeouts and safe errors", async () => {
  for (const url of [
    "file:///etc",
    "http://127.1",
    "http://[::ffff:127.0.0.1]",
    "http://169.254.169.254",
    "https://a:b@example.org",
    "http://localhost",
    "https://example.org:8080",
    "https://example.org/?token=test",
  ])
    expect(() => publicURL(url, new URL("https://example.org"))).toThrow(
      WebError,
    );
  for (const ip of [
    "fe80::1",
    "fd00::1",
    "192.168.1.1",
    "0.0.0.0",
    "100.64.1.1",
  ])
    expect(publicAddress(ip)).toBe(false);
  expect(() => checkStatus(401, new Headers(), "Firecrawl")).toThrow(
    "authentication",
  );
  expect(() =>
    checkStatus(
      403,
      new Headers({ "x-ratelimit-remaining": "0" }),
      "GitHub API",
    ),
  ).toThrow("rate limit");
  await expect(
    timed(() => new Promise(() => {}), undefined, 5),
  ).rejects.toThrow("timed out");
  const registry = createRegistry({
    options: {
      read: async () => {
        throw Error("sensitive upstream data");
      },
    },
  });
  const r = await executeCall(
    { root },
    { name: "web_fetch", id: "f", input: { url: "https://example.org" } },
    registry,
  );
  expect(r.isError).toBe(true);
  expect(r.content).not.toContain("sensitive");
});

test("READ JSONL from another directory: global keys, real SSE decoder, tool result and status", async () => {
  const dir = await mkdtemp(join(root, "orbit-web-"));
  const config = await mkdtemp(join(root, "orbit-config-"));
  await writeFile(
    join(config, ".env"),
    "AICREDITS_API_KEY=offline-agent\nFIRECRAWL_API_KEY=fixture-search\n",
  );
  await writeFile(join(config, "config.toml"), "AGENT_WEB = true\n");
  await writeFile(join(dir, ".env"), "AGENT_WEB=0\nORBIT_TOOLS=1");
  const child = spawn(
    process.execPath,
    [
      "--no-env-file",
      "--preload",
      join(import.meta.dir, "stream.fixture.ts"),
      join(import.meta.dir, "../orbit.ts"),
    ],
    {
      cwd: dir,
      env: {
        HOME: dir,
        PATH: process.env.PATH,
        ORBIT_CONFIG_DIR: config,
        ORBIT_FIXTURE_WEB: "1",
        ORBIT_HISTORY: "0",
      },
    },
  );
  try {
    child.stdin.write(
      '{"v":1,"type":"initialize"}\n{"v":1,"type":"submit","id":1,"text":"Search the web for agent benchmarks"}\n',
    );
    const events = [];
    for await (const line of createInterface({ input: child.stdout })) {
      const event = JSON.parse(line);
      events.push(event);
      if (["done", "error"].includes(event.type)) break;
    }
    expect(events[0]?.mode).toBe("Read");
    expect(events.find((e) => e.type === "tool")?.op).toBe("Search web");
    expect(events.find((e) => e.type === "result")?.detail).toContain(
      "1 result",
    );
    expect(events.at(-1)?.type).toBe("done");
    expect(JSON.stringify(events)).not.toContain("fixture-search");
  } finally {
    child.stdin.end();
    child.kill();
    for (const path of [dir, config])
      await rm(path, { recursive: true, force: true });
  }
});

test("remote loop returns linked evidence, distinguishing README from metadata-only results", async () => {
  const read: Read = async (url) => {
    const path = url.pathname;
    const repo = (name: string) => ({
      private: false,
      full_name: "example/" + name,
      html_url: "https://github.com/example/" + name,
    });
    if (path === "/repos/example/empty/readme")
      throw new WebError("GitHub API HTTP 404.");
    const data =
      path === "/users/example"
        ? { login: "example", public_repos: 2 }
        : path === "/users/example/repos"
          ? [repo("one"), repo("empty")]
          : path.endsWith("/readme")
            ? {
                encoding: "base64",
                content: Buffer.from("Design evidence").toString("base64"),
                html_url: "https://github.com/example/one/blob/main/README.md",
              }
            : repo(path.split("/").at(-1)!);
    return {
      url,
      headers: new Headers(),
      type: "application/json",
      body: JSON.stringify(data),
    };
  };
  const registry = createRegistry({ local: false, options: { read } });
  const manager = await ContextManager.initialize({
    root,
    task,
    external: true,
    registry,
  });
  const call = (id: string, name: string) => ({
    id,
    caller: { type: "direct" as const },
    type: "tool_use" as const,
    name: "web_fetch",
    input: { url: "https://github.com/example/" + name },
  });
  let round = 0;
  const result = await runAgent({
    root,
    task,
    interactive: {
      manager,
      signal: new AbortController().signal,
      execute: (_call, run) => run(),
    },
    async send(request) {
      const last = request.messages.at(-1)!.content;
      expect(JSON.stringify(request)).not.toContain("Repository navigation");
      if (round++ === 0)
        return { stop_reason: "tool_use", content: [call("profile", "")] };
      if (round === 2) {
        expect(JSON.stringify(last)).toContain("example/one");
        return {
          stop_reason: "tool_use",
          content: [call("docs", "one"), call("missing", "empty")],
        };
      }
      if (!Array.isArray(last)) throw Error("Missing result blocks");
      const evidence = last.map((b) => {
        if (b.type !== "tool_result") throw Error("Unexpected result");
        return [b.tool_use_id, JSON.parse(String(b.content)).readmeRetrieved];
      });
      expect(evidence).toEqual([
        ["docs", true],
        ["missing", false],
      ]);
      expect(JSON.stringify(last)).toContain("Design evidence");
      return {
        stop_reason: "end_turn",
        content: [
          {
            type: "text",
            text: "https://github.com/example/one",
            citations: null,
          },
        ],
      };
    },
  });
  expect(result.state.filesRead).toEqual([]);
  expect(result.state.executions.map((x) => x.name)).toEqual([
    "web_fetch",
    "web_fetch",
    "web_fetch",
  ]);
  expect(result.reason).toBe("end_turn");
});

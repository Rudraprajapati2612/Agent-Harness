import { homedir } from "node:os";
import { join } from "node:path";
import { mkdir, readFile, readdir, writeFile, rename } from "node:fs/promises";
import { redact } from "../agent/agent";
import { DEFAULT_BUDGET } from "../ContextManager/budget";
import type Anthropic from "@anthropic-ai/sdk";

export const capacity = Number(process.env.AGENT_BUDGET ?? DEFAULT_BUDGET);
export const model = "anthropic/claude-haiku-5-5";
export function fresh() {
  return {
    session: String(crypto.randomUUID()),
    time: Date.now(),
    messages: [] as { user: boolean; text: string }[],
    notes: [] as string[],
    usage: {
      requests: 0,
      tools: 0,
      seconds: 0,
      capacity,
      input: undefined as number | undefined,
      output: undefined as number | undefined,
      cached: undefined as number | undefined,
      used: undefined as number | undefined,
      ttft: undefined as number | undefined,
      cost: undefined as number | undefined,
    },
  };
}
type Session = ReturnType<typeof fresh>;
export function account(u: Session["usage"], usage: Anthropic.Usage) {
  const read = usage.cache_read_input_tokens ?? 0,
    write = usage.cache_creation_input_tokens ?? 0;
  const input = usage.input_tokens + read + write;
  u.used = input + usage.output_tokens;
  u.input = (u.input ?? 0) + input;
  u.cached = (u.cached ?? 0) + read;
  u.output = (u.output ?? 0) + usage.output_tokens;
  const rates = process.env.ORBIT_USD_PER_MTOK?.split(",").map(Number);
  if (rates?.length === 4 && rates.every((r) => Number.isFinite(r) && r >= 0)) {
    u.cost =
      (u.cost ?? 0) +
      [usage.input_tokens, usage.output_tokens, read, write].reduce(
        (sum, n, i) => sum + n * rates[i]!,
        0,
      ) /
        1e6;
  }
}
export class Store {
  private dir: string;
  private enabled = process.env.ORBIT_HISTORY !== "0";
  constructor(root: string) {
    this.dir = join(
      homedir(),
      ".local",
      "state",
      "orbit",
      new Bun.CryptoHasher("sha256").update(root).digest("hex"),
    );
  }
  async save(data: Session) {
    if (!this.enabled || !data.messages.length) return;
    await mkdir(this.dir, { recursive: true, mode: 0o700 });
    data.time = Date.now();
    const dest = join(this.dir, data.session + ".json");
    const temp = dest + "." + crypto.randomUUID();
    await writeFile(temp, redact(JSON.stringify(data)), {
      mode: 0o600,
      flag: "wx",
    });
    await rename(temp, dest);
  }
  async load(session: string) {
    if (!this.enabled || !/^[-a-f0-9]{36}$/.test(session))
      throw Error("Invalid session");
    const data: Session = JSON.parse(
      await readFile(join(this.dir, session + ".json"), "utf8"),
    );
    if (
      data.session !== session ||
      !Array.isArray(data.messages) ||
      !data.messages.length ||
      !data.usage
    )
      throw Error("Invalid session");
    data.usage.capacity = capacity;
    return data;
  }
  async recent() {
    if (!this.enabled) return [];
    const names = await readdir(this.dir).catch(() => [] as string[]);
    const list = [];
    for (const name of names) {
      const item = await this.load(name.replace(/\.json$/, "")).catch(
        () => null,
      );
      if (!item) continue;
      const mins = Math.floor((Date.now() - item.time) / 60000);
      list.push({
        session: item.session,
        title: item.messages[0]!.text.split("\n")[0]!.slice(0, 100),
        age:
          mins < 60
            ? mins + "m ago"
            : mins < 1440
              ? Math.floor(mins / 60) + "h ago"
              : Math.floor(mins / 1440) + "d ago",
        time: item.time,
      });
    }
    return list.sort((a, b) => b.time - a.time).slice(0, 50);
  }
}

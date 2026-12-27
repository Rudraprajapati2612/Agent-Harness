import { parse } from "dotenv";
import { readFile, lstat } from "node:fs/promises";
import { homedir } from "node:os";
import { isAbsolute, join } from "node:path";

const xdg = process.env.XDG_CONFIG_HOME;
const config =
  process.env.ORBIT_CONFIG_DIR ||
  join(xdg && isAbsolute(xdg) ? xdg : join(homedir(), ".config"), "orbit");
export const credentialFile = join(config, ".env");
const names = [
  "AICREDITS_API_KEY",
  "FIRECRAWL_API_KEY",
  "GITHUB_TOKEN",
  "AGENT_WEB",
] as const;
const exported = Object.fromEntries(
  names.map((k) => [k, process.env[k]?.trim()]),
);
const development = process.env.ORBIT_DEVELOPMENT === "1";
async function settings(path: string): Promise<Record<string, unknown>> {
  try {
    const info = await lstat(path);
    if (!info.isFile() || info.size > 65536)
      throw Error("Invalid configuration");
    const text = await readFile(path, "utf8");
    return path.endsWith(".toml")
      ? (Bun.TOML.parse(text) as Record<string, unknown>)
      : parse(text);
  } catch (e) {
    if ((e as NodeJS.ErrnoException).code === "ENOENT") return {};
    throw e;
  }
}

// Only these values cross into the process. Never load cwd configuration,
// endpoint overrides, shell permissions or executable dotenv expansions.
export async function credentials() {
  let source = "exported environment";
  try {
    const files = [
      exported,
      await settings(credentialFile),
      await settings(join(config, "config.toml")),
    ];
    if (development)
      files.push(await settings(join(import.meta.dir, "../../.env")));
    for (const name of names) {
      const i = files.findIndex(
        (f, index) =>
          !(index === 2 && name === "AICREDITS_API_KEY") &&
          f[name] !== undefined &&
          String(f[name]).trim() !== "",
      );
      if (i < 0) {
        delete process.env[name];
        continue;
      }
      const value = String(files[i]![name]).trim();
      if (!/^[!-~]+$/.test(value)) throw Error("Invalid configuration");
      process.env[name] = value;
      if (name === "AICREDITS_API_KEY" && i > 0)
        source =
          i === 3 ? "trusted development configuration" : "user configuration";
    }
  } catch {
    for (const name of names) delete process.env[name];
    process.env.AGENT_WEB = "invalid";
    return "unavailable (check file type and permissions)";
  }
  return process.env.AICREDITS_API_KEY ? "configured via " + source : "missing";
}

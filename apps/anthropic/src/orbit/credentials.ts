import { parse } from "dotenv";
import { readFile, lstat } from "node:fs/promises";
import { homedir } from "node:os";
import { isAbsolute, join } from "node:path";

const xdg = process.env.XDG_CONFIG_HOME;
const config =
  process.env.ORBIT_CONFIG_DIR ||
  join(xdg && isAbsolute(xdg) ? xdg : join(homedir(), ".config"), "orbit");
export const credentialFile = join(config, ".env");
const exported = process.env.AICREDITS_API_KEY?.trim();
const development = process.env.ORBIT_DEVELOPMENT === "1";
const devFile = join(import.meta.dir, "../../.env");

// Parse only the allowlisted key. Never execute dotenv expansion or merge settings
// such as endpoints, Bun preloads or tool permissions into the environment.
async function readKey(path: string) {
  try {
    const info = await lstat(path);
    if (!info.isFile() || info.size > 65536)
      throw Error("Invalid credential file");
    return parse(await readFile(path)).AICREDITS_API_KEY?.trim();
  } catch (e) {
    if ((e as NodeJS.ErrnoException).code === "ENOENT") return;
    throw e;
  }
}

export async function credentials() {
  let key = exported;
  let source = "exported environment";
  try {
    if (!key) {
      key = await readKey(credentialFile);
      source = "user configuration";
    }
    if (!key && development) {
      key = await readKey(devFile);
      source = "trusted development configuration";
    }
  } catch {
    delete process.env.AICREDITS_API_KEY;
    return "unavailable (check file type and permissions)";
  }
  // Keep the harness's existing redactor synchronized with the active key.
  if (key) process.env.AICREDITS_API_KEY = key;
  else delete process.env.AICREDITS_API_KEY;
  return key ? "configured via " + source : "missing";
}

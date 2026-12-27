import ipaddr from "ipaddr.js";
import { lookup } from "node:dns/promises";
import { request as http } from "node:http";
import { request as https } from "node:https";

// Only constant, locally constructed failures are safe for the model and UI.
export class WebError extends Error {}
export function publicAddress(address: string) {
  if (!ipaddr.isValid(address)) return false;
  const ip = ipaddr.parse(address);
  return (
    address !== "168.63.129.16" &&
    ip.range() === "unicast" &&
    (ip.kind() === "ipv4" || (ip.toByteArray()[0]! & 0xe0) === 0x20)
  );
}

export function publicURL(value: string, base?: URL) {
  let u: URL;
  try {
    u = new URL(value, base);
  } catch {
    throw new WebError("Invalid URL.");
  }
  const host = u.hostname.replace(/^\[|\]$/g, "").replace(/\.$/, "");
  if (
    u.href.length > 2048 ||
    !/^https?:$/.test(u.protocol) ||
    u.username ||
    u.password ||
    u.port ||
    (ipaddr.isValid(host)
      ? !publicAddress(host)
      : !host.includes(".") ||
        /(^|\.)(localhost|internal|local|home|lan|arpa|onion)$/.test(host)) ||
    [...u.searchParams.keys()].some((k) =>
      /token|secret|password|signature|api[_-]?key|credential/i.test(k),
    )
  )
    throw new WebError(
      "Only public HTTP(S) URLs without credentials or custom ports are allowed.",
    );
  u.hash = "";
  return u;
}

export type Page = { url: URL; body: string; type: string; headers: Headers };
export type Read = (
  url: URL,
  signal: AbortSignal,
  token?: string,
) => Promise<Page>;
const MAX = 2_000_000;

export function checkStatus(status: number, headers: Headers, service: string) {
  if (
    status === 429 ||
    (status === 403 &&
      (headers.get("x-ratelimit-remaining") === "0" ||
        headers.has("retry-after")))
  )
    throw new WebError(service + " rate limit reached.");
  if (status === 401 || status === 403)
    throw new WebError(service + " authentication failed or access denied.");
  if (status < 200 || status >= 300)
    throw new WebError(service + " HTTP " + status + ".");
}

async function once(
  u: URL,
  signal: AbortSignal,
  token?: string,
): Promise<Page | URL> {
  const host = u.hostname.replace(/^\[|\]$/g, "");
  const addresses = await lookup(host, { all: true });
  signal.throwIfAborted();
  if (!addresses.length || addresses.some((a) => !publicAddress(a.address)))
    throw new WebError("Blocked non-public network destination.");
  const address = (addresses.find((a) => a.family === 4) ?? addresses[0]!)
    .address;
  const api = u.origin === "https://api.github.com";
  const headers: Record<string, string> = {
    Host: u.host,
    "User-Agent": "Orbit-public-reader",
    "Accept-Encoding": "identity",
  };
  if (api && token) headers.Authorization = "Bearer " + token;
  // Connect directly to the validated numeric address. Preserve HTTPS SNI
  // and certificate checks for the original hostname. No second DNS lookup.
  return new Promise((resolve, reject) => {
    const request = u.protocol === "https:" ? https : http;
    const req = request(
      {
        hostname: address,
        servername: host,
        path: u.pathname + u.search,
        headers,
        agent: false,
        signal,
      },
      (res) => {
        try {
          const h = new Headers(res.headers as Record<string, string>);
          const status = res.statusCode ?? 0;
          if ([301, 302, 303, 307, 308].includes(status) && h.get("location")) {
            const next = publicURL(h.get("location")!, u);
            if (api || (u.protocol === "https:" && next.protocol !== "https:"))
              throw new WebError("Unsafe redirect blocked.");
            res.destroy();
            resolve(next);
            return;
          }
          checkStatus(status, h, api ? "GitHub API" : "Web fetch");
          const type =
            h.get("content-type")?.split(";")[0]?.trim().toLowerCase() ?? "";
          if (
            !/^(text\/(html|plain|markdown|x-markdown|csv)|application\/(json|xhtml\+xml|[\w.+-]+\+json))$/.test(
              type,
            )
          )
            throw new WebError("Unsupported web content type.");
          if (Number(h.get("content-length")) > MAX)
            throw new WebError("Response exceeds 2 MB.");
          const chunks: Buffer[] = [];
          let size = 0;
          res.on("error", reject);
          res.on("data", (chunk: Buffer) => {
            if ((size += chunk.length) > MAX) {
              reject(new WebError("Response exceeds 2 MB."));
              res.destroy();
              return;
            }
            chunks.push(chunk);
          });
          res.on("end", () =>
            resolve({
              body: Buffer.concat(chunks).toString(),
              type,
              url: u,
              headers: h,
            }),
          );
        } catch (e) {
          reject(e);
          res.destroy();
        }
      },
    );
    req.on("error", reject);
    req.end();
  });
}

export const readPublic: Read = async (url, signal, token) => {
  let current = publicURL(url.href);
  for (let i = 0; i <= 4; i++) {
    const result = await once(current, signal, token);
    if (!(result instanceof URL)) return result;
    current = result;
  }
  throw new WebError("Too many redirects.");
};

export async function timed<T>(
  run: (s: AbortSignal) => Promise<T>,
  parent?: AbortSignal,
  ms = 15000,
) {
  const timeout = AbortSignal.timeout(ms);
  const signal = parent ? AbortSignal.any([parent, timeout]) : timeout;
  let abort: () => void;
  const stopped = new Promise<never>((_, reject) => {
    abort = () =>
      reject(
        new WebError(
          timeout.aborted ? "Web request timed out." : "Web request cancelled.",
        ),
      );
    signal.addEventListener("abort", abort, { once: true });
    if (signal.aborted) abort();
  });
  try {
    return await Promise.race([stopped, run(signal)]);
  } catch (e) {
    if (e instanceof WebError) throw e;
    if (timeout.aborted || (e instanceof Error && e.name === "TimeoutError"))
      throw new WebError("Web request timed out.");
    throw new WebError(
      "Web request failed. Check connectivity or response format.",
    );
  } finally {
    signal.removeEventListener("abort", abort!);
  }
}

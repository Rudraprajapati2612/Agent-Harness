import type { RequestContext } from "./budget";
import { capabilities } from "../agent/policy";
import { GATEWAY, MODEL } from "./config";

// Keep the previous write boundary for long batches and add the latest one.
// Only edit request-owned user blocks. Assistant signatures remain opaque.
export function rollCache(
  req: RequestContext,
  slots = capabilities(GATEWAY, MODEL).cacheSlots,
) {
  if (!Array.isArray(req.system)) return [];
  const positions: string[] = [];
  const mark = (location: string, block: { cache_control?: unknown }) => {
    if (positions.length < slots) {
      block.cache_control = { type: "ephemeral" };
      positions.push(location);
    } else delete block.cache_control;
  };
  for (const b of req.system) if (b.cache_control) mark("system", b);
  const boundaries = [];
  for (const [i, m] of req.messages.entries()) {
    if (m.role !== "user" || !Array.isArray(m.content)) continue;
    let result;
    for (const b of m.content) {
      if (b.type === "text" && b.cache_control) mark("task", b);
      if (b.type === "tool_result") {
        delete b.cache_control;
        result = b;
      }
    }
    if (result) boundaries.push({ i, result });
  }
  for (const { i, result } of boundaries.reverse().slice(0, 2))
    mark("message-" + i, result);
  return positions;
}

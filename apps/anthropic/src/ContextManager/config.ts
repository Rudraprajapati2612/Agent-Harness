export const MODEL = "anthropic/claude-haiku-5.5";
export const GATEWAY = "https://api.aicredits.in";
export const DEFAULT_BUDGET = 32000;
export const OUTPUT_TOKENS = 4096;
type Env = Record<string, string | undefined>;

// The catalog may use another identifier. Never infer limits across aliases.
export function contextConfig(env: Env = process.env) {
  const enabled = (key: string) =>
    env["ORBIT_" + key] === undefined
      ? env.ORBIT_PROFILE !== "legacy"
      : env["ORBIT_" + key] === "1";
  const flag = (key: string) => env["ORBIT_" + key] === "1";
  function number(key: string, fallback: number) {
    const n = Number(env[key] ?? fallback);
    if (!Number.isSafeInteger(n) || n <= 0)
      throw new RangeError("Invalid " + key);
    return n;
  }
  const watermark = number("ORBIT_CONTEXT_WATERMARK_PERCENT", 90);
  if (watermark > 100) throw RangeError("Invalid context watermark");
  const verified =
    env.ORBIT_VERIFIED_ROUTE === GATEWAY + "/v1/messages#" + MODEL;
  const maxWindow = verified
    ? number("ORBIT_VERIFIED_WINDOW", DEFAULT_BUDGET)
    : DEFAULT_BUDGET;
  const maxOutput = verified
    ? number("ORBIT_VERIFIED_OUTPUT", OUTPUT_TOKENS)
    : OUTPUT_TOKENS;
  const mode = env.ORBIT_BUDGET_MODE ?? "fixed";
  if (mode !== "fixed" && mode !== "adaptive")
    throw RangeError("Invalid ORBIT_BUDGET_MODE");
  const adaptive = mode === "adaptive";
  if (
    adaptive &&
    (!verified || !env.ORBIT_VERIFIED_WINDOW || !env.ORBIT_VERIFIED_OUTPUT)
  )
    throw RangeError(
      "Adaptive budgeting requires confirmed window and output limits for " +
        GATEWAY +
        "/v1/messages#" +
        MODEL,
    );
  const expanded = flag("EXPANDED_CONTEXT");
  // Preserve explicit operator caps, even when sizing from the route.
  const window = number(
    "AGENT_BUDGET",
    adaptive ? maxWindow : expanded ? 65536 : DEFAULT_BUDGET,
  );
  const output = number(
    "ORBIT_OUTPUT_TOKENS",
    adaptive ? maxOutput : flag("EXPANDED_OUTPUT") ? 8192 : OUTPUT_TOKENS,
  );
  const margin = number(
    "ORBIT_SAFETY_MARGIN",
    adaptive ? Math.ceil(window / 32) : expanded ? 2048 : 1024,
  );
  const reserve = adaptive ? Math.min(output, Math.ceil(window / 8)) : output;
  if (window > maxWindow || output > maxOutput)
    throw new RangeError(
      "Requested budget exceeds confirmed gateway limits for " + MODEL,
    );
  if (window <= reserve + margin)
    throw new RangeError("No input budget after output and safety reserves");
  return {
    mode,
    sources: Object.fromEntries(
      [
        "AGENT_BUDGET",
        "AGENT_CACHE",
        ...[
          "PROFILE",
          "BUDGET_MODE",
          "VERIFIED_WINDOW",
          "VERIFIED_OUTPUT",
          "VERIFIED_ROUTE",
          "EXPANDED_OUTPUT",
          "EXPANDED_CONTEXT",
          "OUTPUT_TOKENS",
          "OUTPUT_CONTINUATION",
          "CONTEXT_WATERMARK_PERCENT",
          "CONTEXT_DIAGNOSTICS",
          "LINE_READS",
          "FILTER_TOOLS",
          "RELEVANCE",
          "DYNAMIC_CONTEXT",
          "SESSION_CENTS",
          "SESSION_TOKENS",
          "CONTINUATIONS",
          "SAFETY_MARGIN",
          "MAX_CONTEXT_RESETS",
          "PROVIDER_TIMEOUT_MS",
          "SHELL_TIMEOUT_MS",
          "TOOL_TIMEOUT_MS",
          "CONCURRENCY",
          "PAGE_TOKENS",
          "RANGE_TOKENS",
          "COST_WEIGHT",
          "MATCH_WEIGHT",
        ].map((key) => "ORBIT_" + key),
      ].map((key) => [key, env[key] === undefined ? "default" : "environment"]),
    ),
    profile: env.ORBIT_PROFILE === "legacy" ? "legacy" : "production",
    continuations: Math.min(3, number("ORBIT_CONTINUATIONS", 1)),
    sessionTokens: number("ORBIT_SESSION_TOKENS", Number.MAX_SAFE_INTEGER),
    sessionUSD: env.ORBIT_SESSION_CENTS
      ? number("ORBIT_SESSION_CENTS", 1) / 100
      : undefined,
    concurrency: Math.min(8, number("ORBIT_CONCURRENCY", 4)),
    toolTimeout: number("ORBIT_TOOL_TIMEOUT_MS", 30000),
    shellTimeout: number("ORBIT_SHELL_TIMEOUT_MS", 600000),
    timeout: number("ORBIT_PROVIDER_TIMEOUT_MS", 180000),
    continueOutput: env.ORBIT_OUTPUT_CONTINUATION !== "0",
    reserve,
    expandedContext: expanded,
    expandedOutput: flag("EXPANDED_OUTPUT"),
    watermark,
    maxResets: number("ORBIT_MAX_CONTEXT_RESETS", 3),
    window,
    output,
    margin,
    maxWindow,
    maxOutput,
    input: window - reserve - margin,
    dynamic: enabled("DYNAMIC_CONTEXT"),
    relevance: enabled("RELEVANCE"),
    filter: enabled("FILTER_TOOLS"),
    lines: enabled("LINE_READS"),
    diagnostics: enabled("CONTEXT_DIAGNOSTICS"),
    page: number("ORBIT_PAGE_TOKENS", 2000),
    range: number("ORBIT_RANGE_TOKENS", 4000),
    costWeight: number("ORBIT_COST_WEIGHT", 3),
    matchWeight: number("ORBIT_MATCH_WEIGHT", 40),
  };
}
export type ContextConfig = ReturnType<typeof contextConfig>;

// Measure with the ceiling first. Reducing max_tokens can only shorten
// the serialized request. inputLimit already excludes margin and reserve.
export function requestOutput(
  config: ContextConfig,
  estimatedInput: number,
  inputLimit = config.input,
) {
  return Math.min(
    config.output,
    config.reserve + Math.max(0, inputLimit - estimatedInput),
  );
}

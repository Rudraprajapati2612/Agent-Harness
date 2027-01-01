// Keep this version stable in request usage so runs with different formatting
// instructions can be distinguished. ORBIT_DIAGRAMS=0 restores the old prompt.
export function diagramFormat(
  task: string,
  enabled = process.env.ORBIT_DIAGRAMS !== "0",
) {
  return enabled &&
    /\b(?:diagrams?|flowcharts?|system design|component relationships?|data[ -]?flow (?:chart|visuali[sz]ation)|visuali[sz]e (?:the )?(?:architecture|data[ -]?flow))\b/i.test(
      task,
    )
    ? "mermaid-v1"
    : undefined;
}

export const diagramHint =
  '\nFor diagrams use fenced mermaid, flowchart TD or LR, one edge per line, short IDs and labels like A["Client"] -->|reads| B[("Store")]. Use -.-> for uncertain links. Only include supported relationships. Explain details outside the graph.';

// Keep this version stable in request usage so runs with different formatting
// instructions can be distinguished. ORBIT_DIAGRAMS=0 restores the old prompt.
export function diagramFormat(
  task: string,
  enabled = process.env.ORBIT_DIAGRAMS !== "0",
) {
  if (
    enabled &&
    /\bsequence[ -]?(?:diagrams?|idagrams?|diagarms?)\b/i.test(task)
  )
    return "sequence-v1";
  return enabled &&
    /\b(?:diagrams?|idagrams?|diagarms?|flow[ -]?charts?|system design|component relationships?|data[ -]?flow (?:chart|visuali[sz]ation)|visuali[sz]e (?:the )?(?:architecture|data[ -]?flow))\b/i.test(
      task,
    )
    ? "mermaid-v2"
    : undefined;
}

export function diagramHint(
  format: NonNullable<ReturnType<typeof diagramFormat>>,
) {
  if (format === "sequence-v1")
    return "\nUse a fenced mermaid block starting with sequenceDiagram. Declare participants with short IDs like participant GW as Gateway. Show calls as C->>GW: Request and replies as GW-->>C: Result, one per line in chronological order. Keep labels short. Explain unverified steps separately in prose. Avoid styling, HTML and directives.";
  return '\nFor diagrams use a fenced mermaid block starting with flowchart TD. Use short ASCII IDs and short quoted labels like A["Client"] -->|reads| B[("Store")]. Use one connection per line and -.-> for uncertain links. Prefer a small overview with direct service-to-service arrows. Keep paths, ports and explanations in prose below. Avoid HTML, styling, directives and subgraphs.';
}

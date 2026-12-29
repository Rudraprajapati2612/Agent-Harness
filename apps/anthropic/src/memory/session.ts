import { TaskProgress } from "./progress";
import type { ToolExecution } from "../tools/core/executor";

interface Observation {
  turn: number;
  id: string;
  tool: string;
  sources: string[];
  offset?: number;
  nextOffset?: number;
  error?: string;
}

export class SessionMemory {
  readonly progress = new TaskProgress();
  readonly observations: Observation[] = [];
  readonly notes: { text: string; evidence: string[] }[] = [];

  observe(turn: number, result: ToolExecution) {
    if (
      result.name === "update_progress" ||
      result.name === "read_notes" ||
      result.name === "update_notes"
    )
      return;
    const { source, sources, offset, nextOffset } = result.metadata;
    this.observations.push({
      turn,
      id: result.id,
      tool: result.name,
      sources: source ? [source] : (sources ?? []),
      offset,
      nextOffset,
      ...(result.isError && { error: result.content.slice(0, 200) }),
    });
  }

  add(text: string, evidence: string[]) {
    for (const id of evidence) {
      if (
        !this.observations.some(
          (o) => o.id === id && !o.error && o.sources.length,
        )
      )
        throw new Error("Unknown evidence reference");
    }
    this.notes.push({ text, evidence: [...new Set(evidence)] });
    return this.notes.length;
  }

  // References always point to recorded tool calls, never invented file paths.
  recent(limit = 5) {
    const notes = this.notes.slice(-limit);
    const ids = new Set(notes.flatMap((note) => note.evidence));
    const observations = this.observations.filter(
      (o, i) => ids.has(o.id) || i >= this.observations.length - limit,
    );
    return { notes, observations };
  }
}

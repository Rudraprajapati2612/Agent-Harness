import { z } from "zod";
import { defineTool } from "../tools/core/define-tool";
import type { EvidenceStore } from "./evidence";

export class ProgressError extends Error {
  constructor(
    readonly code:
      | "missing_memory"
      | "unknown_source"
      | "stale_source"
      | "failed_source"
      | "unsupported_source"
      | "duplicate_item",
    readonly item?: number,
    readonly reference?: number,
  ) {
    super(code);
  }
}

// Return only indexes, fixed field names and error categories. Never echo
// rejected arguments, arbitrary user text, or credentials into the tool result.
export function progressError(error: unknown) {
  if (error instanceof ProgressError) {
    const { code, item, reference } = error;
    const hint =
      code === "duplicate_item"
        ? "Send one update per item ID."
        : code === "missing_memory"
          ? "Task memory unavailable."
          : "Use a successful source tool call ID from an earlier completed batch. Check read_pending_work with section=evidence. For stale evidence read the source again.";
    return JSON.stringify({ saved: false, code, item, reference, hint });
  }
  if (error instanceof z.ZodError) {
    const issues = error.issues.slice(0, 5).map((i) => ({
      field: i.path
        .filter(
          (p) =>
            typeof p === "number" ||
            [
              "items",
              "phase",
              "nextAction",
              "status",
              "text",
              "id",
              "evidence",
            ].includes(String(p)),
        )
        .join("."),
      code: i.code,
    }));
    return JSON.stringify({
      saved: false,
      code: "invalid_progress",
      issues,
      hint: "Use phase exploring, verifying or synthesizing. Supply up to 12 items with id, status, text and up to 5 evidence IDs. Check the schema for length limits.",
    });
  }
}

const schema = z.object({
  phase: z.enum(["exploring", "verifying", "synthesizing"]),
  nextAction: z.string().trim().max(240).optional(),
  items: z
    .array(
      z.object({
        id: z.string().trim().min(1).max(48),
        status: z.enum([
          "pending",
          "completed",
          "decision",
          "blocker",
          "finding",
        ]),
        text: z.string().trim().min(1).max(320),
        evidence: z.array(z.string().min(1)).max(5).default([]),
      }),
    )
    .max(12),
});
type Update = z.output<typeof schema>;

// The original task remains the objective. IDs let a later update resolve a
// blocker or revise a finding without accumulating contradictory summaries.
export class TaskProgress {
  private items = new Map<string, Update["items"][number]>();
  phase: Update["phase"] = "exploring";
  nextAction = "";

  update(change: Update, store: EvidenceStore) {
    const items = new Map(this.items);
    const seen = new Set<string>();
    for (const [i, item] of change.items.entries()) {
      if (seen.has(item.id)) throw new ProgressError("duplicate_item", i);
      seen.add(item.id);
      for (const [j, id] of item.evidence.entries()) {
        const e = store.entries.get(id);
        if (!e) throw new ProgressError("unknown_source", i, j);
        if (e.status === "invalid")
          throw new ProgressError("stale_source", i, j);
        if (e.result.isError) throw new ProgressError("failed_source", i, j);
        if (!(
          e.result.file ||
          e.result.metadata.source ||
          e.result.metadata.sources?.length
        ))
          throw new ProgressError("unsupported_source", i, j);
      }
      items.set(item.id, item);
    }
    this.items = items;
    this.phase = change.phase;
    this.nextAction =
      change.nextAction ??
      (change.phase === "synthesizing" ? "" : this.nextAction);
  }

  snapshot(store: EvidenceStore) {
    const items = [...this.items.values()].map((item) => ({
      ...item,
      stale: item.evidence.some((id) => {
        const e = store.entries.get(id);
        return !e || e.status === "invalid";
      }),
    }));
    return { phase: this.phase, nextAction: this.nextAction, items };
  }
}

export const progressTool = defineTool({
  name: "update_progress",
  description:
    "On multi-step tasks record requirements, decisions and findings alongside regular tool calls. Reuse an item id to change status. Cite original source tool call IDs from earlier completed batches only. Never cite sibling calls or internal ev_ IDs. Set synthesizing when requirements are covered. Claims remain unverified.",
  schema,
  async execute(change, { memory, evidence }) {
    if (!memory || !evidence) throw new ProgressError("missing_memory");
    memory.progress.update(change, evidence);
    return "Progress saved";
  },
});

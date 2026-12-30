import { z } from "zod";
import { defineTool } from "./core/define-tool";

export const updateNotesTool = defineTool({
  name: "update_notes",
  description:
    "Save one short progress note for this task. Cite earlier successful tool use IDs as evidence. No cross-session storage.",
  schema: z.object({
    text: z.string().trim().min(1).max(500),
    evidence: z.array(z.string().min(1)).max(5).default([]),
  }),
  async execute({ text, evidence }, { memory }) {
    if (!memory) throw new Error("Session memory unavailable");
    return "Saved note " + memory.add(text, evidence);
  },
});
export const readNotesTool = defineTool({
  name: "read_notes",
  description:
    "Read task progress, recent session notes, tool observations and evidence IDs.",
  schema: z.object({ limit: z.number().int().min(1).max(10).default(5) }),
  async execute({ limit }, { memory, evidence }) {
    if (!memory) throw new Error("Session memory unavailable");
    return JSON.stringify({
      ...memory.recent(limit),
      progress: evidence && memory.progress.snapshot(evidence),
    });
  },
});

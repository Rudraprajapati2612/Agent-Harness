import type { EvidenceStore } from "../../memory/evidence";

export function numbered(raw: string, start: number) {
  const lines = raw.split("\n");
  return lines
    .map((line, i) =>
      !line && i === lines.length - 1
        ? ""
        : start + i + ": " + line.replace(/\r$/, ""),
    )
    .join("\n");
}

// Validate provenance and exact source location, never claim semantic entailment.
export function citations(answer: string, store: EvidenceStore) {
  return Array.from(
    answer.matchAll(/([\w./-]+\.[\w-]+)(?::|#L)(\d+)(?:[-–]L?(\d+))?/g),
    (m) => {
      const path = m[1]!,
        start = Number(m[2]),
        end = Number(m[3] ?? start);
      const evidence = [...store.entries.values()].find((e) => {
        const f = e.result.file,
          lines = e.result.metadata.lines;
        return (
          e.status !== "invalid" &&
          f?.path === path &&
          lines &&
          lines.start <= start &&
          start <= end &&
          end <= lines.end
        );
      });
      return {
        path,
        start,
        end,
        verified: !!evidence,
        version: evidence?.result.file?.version,
        hash: evidence?.result.file?.hash,
      };
    },
  );
}

import { readFile, stat } from "node:fs/promises";
import { extname } from "node:path";
import { safePath } from "./safe_path";

const extensions = new Set([
  ".pdf",
  ".doc",
  ".docx",
  ".rtf",
  ".odt",
  ".xls",
  ".xlsx",
  ".ods",
  ".ppt",
  ".pptx",
  ".odp",
  ".epub",
]);

export function isDocument(path: string) {
  return extensions.has(extname(path).toLowerCase());
}

// Only fixed messages from this class can be sent back to the model.
export class FileReadError extends Error {}

export async function readText(root: string, path: string): Promise<string> {
  const full = await safePath(root, path);
  const info = await stat(full);
  if (!info.isFile())
    throw new FileReadError("Expected a file. Use list_files for directories.");

  if (!isDocument(full)) {
    const bytes = await readFile(full);
    if (bytes.includes(0)) throw new FileReadError("Unsupported binary file.");
    return bytes.toString("utf8");
  }

  if (info.size > 64 * 1024 * 1024)
    throw new FileReadError("Document exceeds the 64 MiB extraction limit.");

  const parser = await import("@kreuzberg/node").catch(() => {
    throw new FileReadError(
      "Document parser unavailable. Check the Orbit installation.",
    );
  });
  const bytes = await readFile(full);
  let content: string;
  try {
    const mime = parser.detectMimeTypeFromPath(full.toLowerCase(), false);
    ({ content } = await parser.extractBytes(bytes, mime, { useCache: false }));
  } catch {
    throw new FileReadError(
      "Cannot extract text. The document may be damaged, encrypted or unsupported.",
    );
  }
  if (!content.trim())
    throw new FileReadError(
      "No readable text found. Scanned documents may need OCR.",
    );
  return content;
}

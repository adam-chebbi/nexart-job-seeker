// Turns a CV file into plain text, entirely on this computer (no AI, no upload).
// PDF: pdf.js text layer, lines rebuilt from positions. DOCX: the XML of the
// document, paragraphs kept. Scanned PDFs (images only) have no text: the
// caller says so and offers to fill the fields by hand.

import { unzipSync, strFromU8 } from "fflate";

export async function fileToText(file: File): Promise<string> {
  const ext = file.name.split(".").pop()?.toLowerCase();
  const bytes = new Uint8Array(await file.arrayBuffer());
  if (ext === "pdf") return pdfToText(bytes);
  if (ext === "docx") return docxToText(bytes);
  if (ext === "txt") return new TextDecoder().decode(bytes);
  throw new Error("Use a PDF, Word (.docx) or text file.");
}

export async function pdfToText(bytes: Uint8Array): Promise<string> {
  const pdfjs = await import("pdfjs-dist");
  const worker = await import("pdfjs-dist/build/pdf.worker.min.mjs?url");
  pdfjs.GlobalWorkerOptions.workerSrc = worker.default;
  const task = pdfjs.getDocument({ data: bytes.slice() });
  const doc = await task.promise;
  const pages: string[] = [];
  for (let n = 1; n <= Math.min(doc.numPages, 6); n++) {
    const page = await doc.getPage(n);
    const content = await page.getTextContent();
    // Group pieces by baseline (y), then sort by x: keeps two-column CVs readable line by line.
    const rows = new Map<number, { x: number; s: string }[]>();
    for (const it of content.items) {
      if (!("str" in it) || !it.str.trim()) continue;
      const y = Math.round(it.transform[5] / 3) * 3;
      const row = rows.get(y) ?? [];
      row.push({ x: it.transform[4], s: it.str });
      rows.set(y, row);
    }
    const lines = [...rows.entries()]
      .sort((a, b) => b[0] - a[0])
      .map(([, r]) => r.sort((a, b) => a.x - b.x).reduce((acc, p, i, arr) => acc + (i && p.x - (arr[i - 1].x + arr[i - 1].s.length * 4) > 40 ? "   " : i ? " " : "") + p.s, ""));
    pages.push(lines.join("\n"));
  }
  await task.destroy();
  return pages.join("\n\n");
}

export function docxToText(bytes: Uint8Array): string {
  const files = unzipSync(bytes, { filter: (f) => f.name === "word/document.xml" });
  const xml = files["word/document.xml"];
  if (!xml) throw new Error("This Word file has no readable text.");
  return strFromU8(xml)
    .replace(/<w:tab\/>/g, "\t")
    .replace(/<w:br[^>]*\/>/g, "\n")
    .replace(/<\/w:p>/g, "\n")
    .replace(/<[^>]+>/g, "")
    .replace(/&amp;/g, "&")
    .replace(/&lt;/g, "<")
    .replace(/&gt;/g, ">")
    .replace(/&quot;/g, '"')
    .replace(/&apos;/g, "'");
}

export function fileToBase64(file: File): Promise<string> {
  return new Promise((resolve, reject) => {
    const r = new FileReader();
    r.onload = () => resolve(String(r.result).split(",")[1] ?? "");
    r.onerror = () => reject(new Error("The file could not be read."));
    r.readAsDataURL(file);
  });
}

import { useCallback, useEffect, useState } from "react";
import { api, filters, pickDir, pickFiles, pickSave, type PdfReport } from "../lib/api";
import { fileName, formatBytes, messageOf } from "../lib/format";
import { useShell } from "../shell";
import { Empty, field, primary, quiet, useFileDrop } from "../ui";

type Mode = "merge" | "split" | "images";

export function Pdf({ inbox }: { inbox: string[] | null }) {
  const { toast, clearInbox } = useShell();
  const [mode, setMode] = useState<Mode>("merge");
  const [files, setFiles] = useState<string[]>([]);
  const [spec, setSpec] = useState("each");
  const [page, setPage] = useState("a4");
  const [pages, setPages] = useState<number | null>(null);
  const [reports, setReports] = useState<PdfReport[]>([]);

  const add = useCallback((paths: string[]) => {
    setFiles((current) => [...new Set([...current, ...paths])]);
    setReports([]);
  }, []);
  useFileDrop(add);

  useEffect(() => {
    if (!inbox?.length) return;
    const pdfs = inbox.filter((path) => path.toLowerCase().endsWith(".pdf"));
    if (pdfs.length) {
      setMode(pdfs.length > 1 ? "merge" : "split");
      add(pdfs);
    } else {
      setMode("images");
      add(inbox);
    }
    clearInbox();
  }, [inbox, add, clearInbox]);

  useEffect(() => {
    if (mode !== "split" || files.length !== 1) {
      const timer = window.setTimeout(() => setPages(null), 0);
      return () => window.clearTimeout(timer);
    }
    let alive = true;
    void api.pdfInfo(files[0]).then((count) => {
      if (alive) setPages(count);
    }).catch(() => {
      if (alive) setPages(null);
    });
    return () => {
      alive = false;
    };
  }, [files, mode]);

  const run = async () => {
    try {
      if (mode === "merge") {
        const output = await pickSave("merged.pdf", filters.pdf);
        if (!output) return;
        const report = await api.pdfMerge(files, output);
        setReports([report]);
        toast(`Merged ${report.pages} pages.`);
      } else if (mode === "split") {
        const dir = await pickDir();
        if (!dir || !files[0]) return;
        const next = await api.pdfSplit(files[0], dir, spec);
        setReports(next);
        toast(`Wrote ${next.length} PDF${next.length === 1 ? "" : "s"}.`);
      } else {
        const output = await pickSave("images.pdf", filters.pdf);
        if (!output) return;
        const report = await api.pdfFromImages(files, output, page);
        setReports([report]);
        toast(`Built a ${report.pages}-page PDF.`);
      }
    } catch (err) {
      toast(messageOf(err), "err");
    }
  };

  return (
    <div className="grid gap-4">
      <div className="flex flex-wrap gap-2">
        {(["merge", "split", "images"] as Mode[]).map((item) => (
          <button key={item} className={mode === item ? primary : quiet} onClick={() => { setMode(item); setFiles([]); setReports([]); }}>
            {item === "images" ? "Images to PDF" : item[0].toUpperCase() + item.slice(1)}
          </button>
        ))}
        <button
          className={quiet}
          onClick={() => void pickFiles(mode === "images" ? filters.images : filters.pdf).then(add)}
        >
          Add files
        </button>
        <button className={primary} disabled={files.length === 0} onClick={() => void run()}>Run</button>
      </div>
      {mode === "split" ? (
        <label className="grid max-w-sm gap-1 text-xs text-muted">
          Pages {pages ? `(${pages} in this file)` : ""}
          <input className={field} value={spec} onChange={(event) => setSpec(event.target.value)} placeholder="1-3, 5 or each" />
        </label>
      ) : null}
      {mode === "images" ? (
        <label className="grid max-w-xs gap-1 text-xs text-muted">
          Page
          <select className={field} value={page} onChange={(event) => setPage(event.target.value)}>
            <option value="a4">A4</option>
            <option value="letter">Letter</option>
            <option value="match">Match image</option>
          </select>
        </label>
      ) : null}
      {files.length === 0 ? (
        <Empty
          title="Drop PDFs or images"
          body="Merge needs at least two PDFs. Split understands ranges like 1-3,5 and the word each. Images are placed one per page. Encrypted PDFs are refused."
        />
      ) : (
        <ul className="grid gap-2">
          {files.map((path, index) => (
            <li key={path} className="flex items-center justify-between rounded-2xl border border-line bg-raised px-3 py-2 text-sm">
              <span className="truncate">{index + 1}. {fileName(path)}</span>
              <button className="text-xs text-muted" onClick={() => setFiles((current) => current.filter((item) => item !== path))}>Remove</button>
            </li>
          ))}
        </ul>
      )}
      {reports.length ? (
        <ul className="grid gap-1 text-sm text-muted">
          {reports.map((report) => (
            <li key={report.output}>{fileName(report.output)} · {report.pages} pages · {formatBytes(report.bytes)}</li>
          ))}
        </ul>
      ) : null}
    </div>
  );
}

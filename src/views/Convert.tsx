import { useCallback, useEffect, useState } from "react";
import { api, filters, pickDir, pickFiles, type ConvertedFile } from "../lib/api";
import { fileName, formatBytes, messageOf } from "../lib/format";
import { useShell } from "../shell";
import { Empty, field, primary, quiet, useFileDrop } from "../ui";

const formats = ["png", "jpg", "webp", "bmp", "ico", "gif"];

export function Convert({ inbox }: { inbox: string[] | null }) {
  const { toast, clearInbox } = useShell();
  const [files, setFiles] = useState<string[]>([]);
  const [format, setFormat] = useState("webp");
  const [quality, setQuality] = useState(82);
  const [maxEdge, setMaxEdge] = useState("");
  const [dir, setDir] = useState("");
  const [busy, setBusy] = useState(false);
  const [results, setResults] = useState<ConvertedFile[]>([]);

  const add = useCallback((paths: string[]) => {
    setFiles((current) => [...new Set([...current, ...paths])]);
  }, []);
  useFileDrop(add);

  useEffect(() => {
    if (!inbox?.length) return;
    add(inbox);
    clearInbox();
  }, [inbox, add, clearInbox]);

  const run = async () => {
    if (!files.length) return;
    let outputDir = dir;
    if (!outputDir) {
      const picked = await pickDir();
      if (!picked) return;
      outputDir = picked;
      setDir(picked);
    }
    setBusy(true);
    try {
      const edge = Number(maxEdge);
      const converted = await api.convert({
        inputs: files,
        outputDir,
        format,
        quality,
        maxWidth: Number.isFinite(edge) && edge > 0 ? edge : null,
        maxHeight: Number.isFinite(edge) && edge > 0 ? edge : null,
      });
      setResults(converted);
      const failed = converted.filter((file) => file.error).length;
      toast(failed ? `${converted.length - failed} converted, ${failed} failed.` : `Converted ${converted.length}.`);
    } catch (err) {
      toast(messageOf(err), "err");
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="grid gap-4">
      <div className="grid gap-3 rounded-3xl border border-line bg-raised p-4 md:grid-cols-[1fr_1fr_140px_auto]">
        <label className="grid gap-1 text-xs text-muted">
          Format
          <select className={field} value={format} onChange={(event) => setFormat(event.target.value)}>
            {formats.map((item) => (
              <option key={item} value={item}>{item.toUpperCase()}</option>
            ))}
          </select>
        </label>
        <label className="grid gap-1 text-xs text-muted">
          Quality {quality}
          <input
            className="accent-copper"
            type="range"
            min={1}
            max={100}
            value={quality}
            onChange={(event) => setQuality(Number(event.target.value))}
          />
        </label>
        <label className="grid gap-1 text-xs text-muted">
          Max edge
          <input className={field} inputMode="numeric" placeholder="px" value={maxEdge} onChange={(event) => setMaxEdge(event.target.value)} />
        </label>
        <div className="flex items-end gap-2">
          <button className={quiet} onClick={() => void pickFiles(filters.images).then(add)}>Add</button>
          <button className={primary} disabled={busy || files.length === 0} onClick={() => void run()}>
            {busy ? "Converting" : "Convert"}
          </button>
        </div>
      </div>
      <p className="text-xs text-faint">
        JPEG and WebP use the quality slider. WebP at 100 is lossless. PNG, BMP, GIF, and ICO ignore it. Re-encoding strips EXIF.
        GIF keeps the first frame. ICO is padded to a square up to 256 px. AVIF is not in this build.
      </p>
      <div className="flex items-center gap-2 text-sm">
        <button className={quiet} onClick={() => void pickDir().then((path) => path && setDir(path))}>Output folder</button>
        <span className="truncate text-muted">{dir || "Asked when you convert"}</span>
      </div>
      {files.length === 0 ? (
        <Empty title="Drop images" body="Batch convert stays on this computer. Add files, pick a folder, and write the new copies beside the originals' names." />
      ) : (
        <ul className="grid gap-2">
          {files.map((path) => {
            const result = results.find((item) => item.input === path);
            return (
              <li key={path} className="flex items-center justify-between gap-3 rounded-2xl border border-line bg-raised px-3 py-2">
                <div className="min-w-0">
                  <div className="truncate text-sm">{fileName(path)}</div>
                  <div className="truncate text-xs text-faint">
                    {result?.error
                      ? result.error
                      : result
                        ? `${result.width}×${result.height} · ${formatBytes(result.bytes)} · ${fileName(result.output)}`
                        : path}
                  </div>
                </div>
                <button className="text-xs text-muted" onClick={() => setFiles((current) => current.filter((item) => item !== path))}>
                  Remove
                </button>
              </li>
            );
          })}
        </ul>
      )}
    </div>
  );
}

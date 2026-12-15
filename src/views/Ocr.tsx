import { listen } from "@tauri-apps/api/event";
import { useEffect, useState } from "react";
import { api, type OcrLanguage } from "../lib/api";
import { messageOf } from "../lib/format";
import { useShell } from "../shell";
import { useFileDrop, field, primary, quiet } from "../ui";

export function Ocr() {
  const { toast, entitled, go } = useShell();
  const [languages, setLanguages] = useState<OcrLanguage[]>([]);
  const [tag, setTag] = useState("");
  const [text, setText] = useState("");
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    let alive = true;
    let stop = () => {};
    void api.ocrLanguages().then((next) => {
      if (alive) setLanguages(next);
    }).catch(() => undefined);
    void listen<string>("onekit-ocr-text", (event) => {
      if (event.payload) setText(event.payload);
    }).then((unlisten) => {
      if (alive) stop = unlisten;
      else unlisten();
    }).catch(() => undefined);
    return () => {
      alive = false;
      stop();
    };
  }, []);

  const recognize = async (action: () => Promise<string>) => {
    if (!entitled) {
      go("license");
      return;
    }
    setBusy(true);
    try {
      const next = await action();
      setText(next);
      toast("Copied to the clipboard.");
    } catch (err) {
      toast(messageOf(err), "err");
    } finally {
      setBusy(false);
    }
  };

  useFileDrop((paths) => {
    const image = paths.find((path) => /\.(png|jpe?g|webp|bmp|gif|tif)$/i.test(path));
    if (image) void recognize(() => api.ocrFile(image));
  });

  return (
    <div className="grid max-w-3xl gap-4">
      {entitled ? null : (
        <div className="flex flex-wrap items-center justify-between gap-3 rounded-3xl border border-line bg-raised px-4 py-3">
          <div>
            <p className="text-sm font-medium">Pro · locked</p>
            <p className="text-sm text-muted">Screen OCR is included in the trial and in Pro. The rest of OneKit stays available.</p>
          </div>
          <button className={quiet} onClick={() => go("license")}>View license</button>
        </div>
      )}
      <section className="grid gap-3 rounded-3xl border border-line bg-raised p-4">
        <div className="flex flex-wrap items-end justify-between gap-3">
          <label className="grid min-w-52 flex-1 gap-1 text-sm">
            Language
            <select
              className={field}
              value={tag}
              disabled={!entitled}
              onChange={(event) => {
                const next = event.target.value;
                setTag(next);
                void api.setOcrLanguage(next).catch((err: unknown) => toast(messageOf(err), "err"));
              }}
            >
              <option value="">Installed default</option>
              {languages.map((language) => (
                <option key={language.tag} value={language.tag}>{language.name}</option>
              ))}
            </select>
          </label>
          <p className="text-xs text-faint">{/Mac/i.test(navigator.userAgent) ? "Cmd Shift T" : "Ctrl Shift T"} grabs a region. Line breaks are kept.</p>
        </div>
        <div className="flex flex-wrap gap-2">
          <button
            className={primary}
            disabled={!entitled || busy}
            onClick={() => {
              if (!entitled) {
                go("license");
                return;
              }
              void api.beginOcr().catch((err: unknown) => toast(messageOf(err), "err"));
            }}
          >
            Select a region
          </button>
          <button className={quiet} disabled={!entitled || busy} onClick={() => void recognize(() => api.ocrClipboard())}>
            Read clipboard image
          </button>
        </div>
        <p className="text-sm text-muted">Or drop an image here. Recognition uses Windows OCR on a Windows PC, and Tesseract when that command is installed elsewhere.</p>
      </section>
      <textarea className={`${field} min-h-56 font-mono`} readOnly value={text} placeholder="Recognized text appears here and is copied to the clipboard." />
    </div>
  );
}

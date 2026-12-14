import { useCallback, useEffect, useState } from "react";
import { api, filters, pickFiles, pickSave } from "../lib/api";
import { messageOf } from "../lib/format";
import { useShell } from "../shell";
import { field, primary, quiet, useFileDrop } from "../ui";

export function Qr({ inbox }: { inbox: string[] | null }) {
  const { toast, clearInbox } = useShell();
  const [text, setText] = useState("https://github.com/alimed123/onekit");
  const [foreground, setForeground] = useState("#1c1612");
  const [background, setBackground] = useState("#f4efe8");
  const [image, setImage] = useState("");
  const [found, setFound] = useState<string[]>([]);

  const draw = useCallback(async (value: string) => {
    if (!value.trim()) {
      setImage("");
      return;
    }
    try {
      const qr = await api.qrGenerate(value, 512, foreground, background);
      setImage(`data:image/png;base64,${qr.pngBase64}`);
    } catch (err) {
      setImage("");
      toast(messageOf(err), "err");
    }
  }, [background, foreground, toast]);

  useEffect(() => {
    const timer = window.setTimeout(() => {
      void draw(text);
    }, 180);
    return () => window.clearTimeout(timer);
  }, [text, draw]);

  const read = useCallback(async (path: string) => {
    try {
      const values = await api.qrRead(path);
      setFound(values);
      if (values[0]) setText(values[0]);
      toast(values.length ? "Read the code." : "No QR code in that image.");
    } catch (err) {
      toast(messageOf(err), "err");
    }
  }, [toast]);

  useFileDrop((paths) => {
    if (paths[0]) void read(paths[0]);
  });

  useEffect(() => {
    if (!inbox?.[0]) return;
    void read(inbox[0]);
    clearInbox();
  }, [inbox, read, clearInbox]);

  return (
    <div className="grid items-start gap-5 lg:grid-cols-[1fr_280px]">
      <div className="grid gap-3">
        <textarea className={`${field} min-h-36`} value={text} onChange={(event) => setText(event.target.value)} placeholder="Text or URL" />
        <div className="flex flex-wrap gap-3">
          <label className="text-xs text-muted">Mark
            <input className="ml-2" type="color" value={foreground} onChange={(event) => setForeground(event.target.value)} />
          </label>
          <label className="text-xs text-muted">Ground
            <input className="ml-2" type="color" value={background} onChange={(event) => setBackground(event.target.value)} />
          </label>
          <button
            className={primary}
            onClick={() => {
              void pickSave("onekit-qr.png", [{ name: "PNG", extensions: ["png"] }]).then(async (path) => {
                if (!path) return;
                try {
                  await api.qrSave(text, path, 768, foreground, background);
                  toast("Saved the QR code.");
                } catch (err) {
                  toast(messageOf(err), "err");
                }
              });
            }}
          >
            Save PNG
          </button>
          <button className={quiet} onClick={() => {
            void pickFiles(filters.images, false).then((paths) => {
              if (paths[0]) void read(paths[0]);
            });
          }}>
            Read from image
          </button>
        </div>
        {found.length ? (
          <ul className="grid gap-1 text-sm">
            {found.map((value) => (
              <li key={value} className="rounded-2xl bg-sunken px-3 py-2 font-mono text-xs">{value}</li>
            ))}
          </ul>
        ) : (
          <p className="text-sm text-muted">Drop a picture that contains a QR code to read it locally.</p>
        )}
      </div>
      <div className="grid place-items-center rounded-3xl border border-line bg-raised p-4">
        {image ? <img src={image} alt="QR code" className="w-full rounded-2xl" /> : <p className="text-sm text-muted">The code appears here.</p>}
      </div>
    </div>
  );
}

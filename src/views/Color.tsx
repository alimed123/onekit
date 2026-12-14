import { useCallback, useState } from "react";
import { api, filters, pickFiles, type ColorValue } from "../lib/api";
import { messageOf } from "../lib/format";
import { useShell } from "../shell";
import { field, primary, quiet, useFileDrop } from "../ui";

export function Color() {
  const { toast } = useShell();
  const [input, setInput] = useState("#d4652f");
  const [value, setValue] = useState<ColorValue | null>(null);
  const [palette, setPalette] = useState<string[]>([]);

  const parse = async (text = input) => {
    try {
      setValue(await api.color(text));
    } catch (err) {
      toast(messageOf(err), "err");
    }
  };

  const sample = useCallback(async (path: string) => {
    try {
      setPalette(await api.palette(path, 6));
      toast("Sampled a palette.");
    } catch (err) {
      toast(messageOf(err), "err");
    }
  }, [toast]);

  useFileDrop((paths) => {
    if (paths[0]) void sample(paths[0]);
  });

  return (
    <div className="grid gap-4 lg:grid-cols-[280px_1fr]">
      <form
        className="grid content-start gap-3"
        onSubmit={(event) => {
          event.preventDefault();
          void parse();
        }}
      >
        <input className={field} value={input} onChange={(event) => setInput(event.target.value)} placeholder="#d4652f or oklch(0.7 0.12 50)" />
        <button className={primary} type="submit">Translate</button>
        <div className="h-40 rounded-3xl border border-line" style={{ background: value?.hex ?? input }} />
        {value ? (
          <dl className="grid gap-1 font-mono text-xs text-muted">
            <div>hex {value.hex}</div>
            <div>rgb {value.rgb.join(" ")}</div>
            <div>hsl {value.hsl.map((part) => part.toFixed(1)).join(" ")}</div>
            <div>oklch {value.oklch.map((part) => part.toFixed(3)).join(" ")}</div>
          </dl>
        ) : (
          <p className="text-sm text-muted">Hex, rgb(), hsl(), or oklch().</p>
        )}
      </form>
      <section className="rounded-3xl border border-line bg-raised p-4">
        <div className="mb-3 flex items-center justify-between">
          <h3 className="font-display text-2xl tracking-tight">Palette</h3>
          <button className={quiet} onClick={() => {
            void pickFiles(filters.images, false).then((paths) => {
              if (paths[0]) void sample(paths[0]);
            });
          }}>
            From image
          </button>
        </div>
        {palette.length === 0 ? (
          <p className="text-sm text-muted">Drop an image to pull a few dominant colors. Sampling stays local.</p>
        ) : (
          <div className="grid grid-cols-2 gap-3 sm:grid-cols-3">
            {palette.map((hex) => (
              <button key={hex} className="overflow-hidden rounded-2xl border border-line text-left" onClick={() => { setInput(hex); void parse(hex); }}>
                <div className="h-20" style={{ background: hex }} />
                <div className="px-2 py-1 font-mono text-xs">{hex}</div>
              </button>
            ))}
          </div>
        )}
      </section>
    </div>
  );
}

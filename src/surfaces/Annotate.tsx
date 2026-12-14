import { useCallback, useEffect, useRef, useState, type PointerEvent as ReactPointerEvent } from "react";
import { api, pickSave } from "../lib/api";
import { messageOf } from "../lib/format";
import { field, primary, quiet } from "../ui";

type Point = { x: number; y: number };
type Op =
  | { kind: "pen"; points: Point[]; color: string; size: number; highlight: boolean }
  | { kind: "rect"; x: number; y: number; w: number; h: number; color: string; size: number }
  | { kind: "arrow"; x1: number; y1: number; x2: number; y2: number; color: string; size: number }
  | { kind: "text"; x: number; y: number; text: string; color: string; size: number }
  | { kind: "number"; x: number; y: number; n: number; color: string };

type Tool = "arrow" | "rect" | "pen" | "text" | "highlight" | "blur" | "pixel" | "number" | "crop";
type Snapshot = { path: string; url: string; ops: Op[]; step: number };

const tools: { id: Tool; label: string }[] = [
  { id: "arrow", label: "Arrow" },
  { id: "rect", label: "Rectangle" },
  { id: "pen", label: "Pen" },
  { id: "highlight", label: "Highlight" },
  { id: "text", label: "Text" },
  { id: "number", label: "Step" },
  { id: "blur", label: "Blur" },
  { id: "pixel", label: "Pixelate" },
  { id: "crop", label: "Crop" },
];

const colors = ["#e58a52", "#f4efe8", "#1c1612", "#f2d36b", "#1c6b58", "#c23b3b"];

function drawOps(ctx: CanvasRenderingContext2D, ops: Op[]) {
  for (const op of ops) {
    ctx.save();
    ctx.lineCap = "round";
    ctx.lineJoin = "round";
    if (op.kind === "pen") {
      ctx.strokeStyle = op.color;
      ctx.globalAlpha = op.highlight ? 0.35 : 1;
      ctx.lineWidth = op.highlight ? op.size * 6 : op.size;
      ctx.beginPath();
      op.points.forEach((point, index) => {
        if (index === 0) ctx.moveTo(point.x, point.y);
        else ctx.lineTo(point.x, point.y);
      });
      ctx.stroke();
    } else if (op.kind === "rect") {
      ctx.strokeStyle = op.color;
      ctx.lineWidth = op.size;
      ctx.strokeRect(op.x, op.y, op.w, op.h);
    } else if (op.kind === "arrow") {
      ctx.strokeStyle = op.color;
      ctx.fillStyle = op.color;
      ctx.lineWidth = op.size;
      ctx.beginPath();
      ctx.moveTo(op.x1, op.y1);
      ctx.lineTo(op.x2, op.y2);
      ctx.stroke();
      const angle = Math.atan2(op.y2 - op.y1, op.x2 - op.x1);
      const head = 12 + op.size;
      ctx.beginPath();
      ctx.moveTo(op.x2, op.y2);
      ctx.lineTo(op.x2 - head * Math.cos(angle - 0.4), op.y2 - head * Math.sin(angle - 0.4));
      ctx.lineTo(op.x2 - head * Math.cos(angle + 0.4), op.y2 - head * Math.sin(angle + 0.4));
      ctx.closePath();
      ctx.fill();
    } else if (op.kind === "text") {
      ctx.fillStyle = op.color;
      ctx.font = `${18 + op.size * 2}px "Outfit Variable", sans-serif`;
      ctx.fillText(op.text, op.x, op.y);
    } else if (op.kind === "number") {
      ctx.fillStyle = op.color;
      ctx.beginPath();
      ctx.arc(op.x, op.y, 16, 0, Math.PI * 2);
      ctx.fill();
      ctx.fillStyle = "#fffaf4";
      ctx.font = "600 16px Outfit, sans-serif";
      ctx.textAlign = "center";
      ctx.textBaseline = "middle";
      ctx.fillText(String(op.n), op.x, op.y + 1);
    }
    ctx.restore();
  }
}

export function Annotate() {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const imageRef = useRef<HTMLImageElement | null>(null);
  const [path, setPath] = useState(window.__ONEKIT_SHOT__ ?? "");
  const [url, setUrl] = useState("");
  const [ops, setOps] = useState<Op[]>([]);
  const [undo, setUndo] = useState<Snapshot[]>([]);
  const [redo, setRedo] = useState<Snapshot[]>([]);
  const [tool, setTool] = useState<Tool>("arrow");
  const [color, setColor] = useState(colors[0]);
  const [size, setSize] = useState(3);
  const [step, setStep] = useState(1);
  const [draft, setDraft] = useState<Op | null>(null);
  const [textAt, setTextAt] = useState<Point | null>(null);
  const [text, setText] = useState("");
  const [notice, setNotice] = useState("");
  const [busy, setBusy] = useState(false);

  const remember = useCallback((nextPath: string, nextUrl: string, nextOps: Op[], nextStep: number) => {
    setUndo((current) => [...current.slice(-11), { path, url, ops, step }]);
    setRedo([]);
    setPath(nextPath);
    setUrl(nextUrl);
    setOps(nextOps);
    setStep(nextStep);
  }, [ops, path, step, url]);

  useEffect(() => {
    const apply = (next: string) => {
      setPath(next);
      setOps([]);
      setUndo([]);
      setRedo([]);
      setStep(1);
    };
    const onShot = () => {
      if (window.__ONEKIT_SHOT__) apply(window.__ONEKIT_SHOT__);
    };
    window.addEventListener("onekit-shot", onShot);
    return () => window.removeEventListener("onekit-shot", onShot);
  }, []);

  useEffect(() => {
    if (!path) return;
    let alive = true;
    void api.imageUrl(path).then((next) => {
      if (!alive) return;
      const image = new Image();
      image.onload = () => {
        if (!alive) return;
        imageRef.current = image;
        setUrl(next);
      };
      image.src = next;
    }).catch((err: unknown) => setNotice(messageOf(err)));
    return () => {
      alive = false;
    };
  }, [path]);

  const paint = useCallback(() => {
    const canvas = canvasRef.current;
    const image = imageRef.current;
    if (!canvas || !image) return;
    const maxWidth = Math.min(980, window.innerWidth - 48);
    const scale = Math.min(1, maxWidth / image.width);
    canvas.width = Math.max(1, Math.round(image.width * scale));
    canvas.height = Math.max(1, Math.round(image.height * scale));
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    ctx.clearRect(0, 0, canvas.width, canvas.height);
    ctx.drawImage(image, 0, 0, canvas.width, canvas.height);
    ctx.save();
    ctx.scale(scale, scale);
    drawOps(ctx, draft ? [...ops, draft] : ops);
    ctx.restore();
  }, [draft, ops]);

  useEffect(() => {
    paint();
  }, [paint, url]);

  const toImage = (event: ReactPointerEvent<HTMLCanvasElement>): Point => {
    const canvas = canvasRef.current;
    const image = imageRef.current;
    const rect = canvas?.getBoundingClientRect();
    if (!canvas || !image || !rect || rect.width === 0) return { x: 0, y: 0 };
    return {
      x: ((event.clientX - rect.left) / rect.width) * image.width,
      y: ((event.clientY - rect.top) / rect.height) * image.height,
    };
  };

  const flatten = async (): Promise<string> => {
    const image = imageRef.current;
    if (!image) throw new Error("The screenshot is still loading.");
    const canvas = document.createElement("canvas");
    canvas.width = image.width;
    canvas.height = image.height;
    const ctx = canvas.getContext("2d");
    if (!ctx) throw new Error("Could not draw the annotation.");
    ctx.drawImage(image, 0, 0);
    drawOps(ctx, ops);
    return canvas.toDataURL("image/png");
  };

  const pushFlat = async () => {
    const png = await flatten();
    const staged = await api.annotateStage(png);
    const nextUrl = await api.imageUrl(staged);
    return { staged, nextUrl };
  };

  const applyEffect = async (op: "blur" | "pixel" | "crop", box: { x: number; y: number; w: number; h: number }) => {
    setBusy(true);
    try {
      const flat = await pushFlat();
      const next = await api.annotateEffect({
        path: flat.staged,
        op,
        x: Math.round(box.x),
        y: Math.round(box.y),
        width: Math.max(1, Math.round(box.w)),
        height: Math.max(1, Math.round(box.h)),
        amount: op === "pixel" ? 16 : 8,
      });
      const nextUrl = await api.imageUrl(next);
      remember(next, nextUrl, [], step);
      const image = new Image();
      image.onload = () => {
        imageRef.current = image;
        setUrl(nextUrl);
      };
      image.src = nextUrl;
    } catch (err) {
      setNotice(messageOf(err));
    } finally {
      setBusy(false);
    }
  };

  const commit = (op: Op) => {
    setUndo((current) => [...current.slice(-11), { path, url, ops, step }]);
    setRedo([]);
    setOps((current) => [...current, op]);
  };

  const restore = (snapshot: Snapshot) => {
    setPath(snapshot.path);
    setOps(snapshot.ops);
    setStep(snapshot.step);
    const image = new Image();
    image.onload = () => {
      imageRef.current = image;
      setUrl(snapshot.url);
    };
    image.src = snapshot.url;
  };

  const undoOnce = () => {
    const previous = undo[undo.length - 1];
    if (!previous) return;
    setUndo((current) => current.slice(0, -1));
    setRedo((current) => [...current, { path, url, ops, step }]);
    restore(previous);
  };

  const redoOnce = () => {
    const next = redo[redo.length - 1];
    if (!next) return;
    setRedo((current) => current.slice(0, -1));
    setUndo((current) => [...current, { path, url, ops, step }]);
    restore(next);
  };

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      const meta = event.metaKey || event.ctrlKey;
      if (meta && event.key.toLowerCase() === "z") {
        event.preventDefault();
        if (event.shiftKey) redoOnce();
        else undoOnce();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  const exportPng = async () => flatten();

  const copy = async () => {
    try {
      await api.annotateCopy(await exportPng());
      setNotice("Copied to the clipboard.");
    } catch (err) {
      setNotice(messageOf(err));
    }
  };

  const save = async (format: "png" | "jpg") => {
    const dest = await pickSave(`onekit-shot.${format}`, [{ name: format.toUpperCase(), extensions: [format] }]);
    if (!dest) return;
    try {
      await api.annotateExport({ pngBase64: await exportPng(), dest, format });
      setNotice(`Saved ${dest}`);
    } catch (err) {
      setNotice(messageOf(err));
    }
  };

  const send = async (toolId: "background" | "convert") => {
    try {
      const flat = await pushFlat();
      await api.navigate({ tool: toolId, action: "", paths: [flat.staged] });
    } catch (err) {
      setNotice(messageOf(err));
    }
  };

  return (
    <div className="grid h-full grid-rows-[auto_1fr_auto] bg-paper text-ink">
      <header className="flex flex-wrap items-center gap-2 border-b border-line px-4 py-3">
        {tools.map((item) => (
          <button key={item.id} className={tool === item.id ? primary : quiet} onClick={() => setTool(item.id)}>{item.label}</button>
        ))}
        <span className="mx-1 h-6 w-px bg-line" />
        {colors.map((item) => (
          <button key={item} aria-label={item} className="h-6 w-6 rounded-full border border-line" style={{ background: item, outline: color === item ? "2px solid var(--copper)" : undefined }} onClick={() => setColor(item)} />
        ))}
        <input className="w-24" type="range" min={1} max={12} value={size} onChange={(event) => setSize(Number(event.target.value))} />
        <button className={quiet} onClick={undoOnce} disabled={undo.length === 0}>Undo</button>
        <button className={quiet} onClick={redoOnce} disabled={redo.length === 0}>Redo</button>
      </header>
      <div className="app-scroll overflow-auto p-4">
        {url ? (
          <canvas
            ref={canvasRef}
            className="mx-auto max-w-full cursor-crosshair rounded-2xl shadow-[var(--shadow)]"
            onPointerDown={(event) => {
              const point = toImage(event);
              if (tool === "text") {
                setTextAt(point);
                setText("");
                return;
              }
              if (tool === "number") {
                commit({ kind: "number", x: point.x, y: point.y, n: step, color });
                setStep((value) => value + 1);
                return;
              }
              event.currentTarget.setPointerCapture(event.pointerId);
              if (tool === "pen" || tool === "highlight") {
                setDraft({ kind: "pen", points: [point], color, size, highlight: tool === "highlight" });
              } else if (tool === "rect" || tool === "blur" || tool === "pixel" || tool === "crop") {
                setDraft({ kind: "rect", x: point.x, y: point.y, w: 0, h: 0, color, size });
              } else {
                setDraft({ kind: "arrow", x1: point.x, y1: point.y, x2: point.x, y2: point.y, color, size });
              }
            }}
            onPointerMove={(event) => {
              if (!draft) return;
              const point = toImage(event);
              if (draft.kind === "pen") setDraft({ ...draft, points: [...draft.points, point] });
              if (draft.kind === "rect") setDraft({ ...draft, w: point.x - draft.x, h: point.y - draft.y });
              if (draft.kind === "arrow") setDraft({ ...draft, x2: point.x, y2: point.y });
            }}
            onPointerUp={() => {
              const current = draft;
              setDraft(null);
              if (!current) return;
              if (current.kind === "rect" && (tool === "blur" || tool === "pixel" || tool === "crop")) {
                const box = {
                  x: current.w < 0 ? current.x + current.w : current.x,
                  y: current.h < 0 ? current.y + current.h : current.y,
                  w: Math.abs(current.w),
                  h: Math.abs(current.h),
                };
                if (box.w > 4 && box.h > 4) void applyEffect(tool, box);
                return;
              }
              if (current.kind === "pen" && current.points.length < 2) return;
              commit(current);
            }}
          />
        ) : (
          <p className="text-sm text-muted">{path ? "Loading the screenshot…" : "No screenshot is open."}</p>
        )}
        {textAt ? (
          <form
            className="mx-auto mt-3 flex max-w-md gap-2"
            onSubmit={(event) => {
              event.preventDefault();
              if (text.trim()) commit({ kind: "text", x: textAt.x, y: textAt.y, text: text.trim(), color, size });
              setTextAt(null);
              setText("");
            }}
          >
            <input autoFocus className={field} placeholder="Text" value={text} onChange={(event) => setText(event.target.value)} />
            <button className={primary} type="submit">Add</button>
          </form>
        ) : null}
      </div>
      <footer className="flex flex-wrap items-center gap-2 border-t border-line px-4 py-3">
        <button className={primary} disabled={busy} onClick={() => void copy()}>Copy</button>
        <button className={quiet} disabled={busy} onClick={() => void save("png")}>Save PNG</button>
        <button className={quiet} disabled={busy} onClick={() => void save("jpg")}>Save JPG</button>
        <button className={quiet} disabled={busy} onClick={() => void send("background")}>Send to cutout</button>
        <button className={quiet} disabled={busy} onClick={() => void send("convert")}>Send to convert</button>
        {notice ? <span className="text-sm text-muted">{notice}</span> : null}
      </footer>
    </div>
  );
}

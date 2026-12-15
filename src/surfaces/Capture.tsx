import { useEffect, useRef, useState } from "react";
import { api, type WindowChoice } from "../lib/api";
import { messageOf } from "../lib/format";

type Box = { x: number; y: number; w: number; h: number };

export function Capture() {
  const payload = window.__ONEKIT_CAPTURE__;
  const stage = useRef<HTMLDivElement>(null);
  const [url, setUrl] = useState("");
  const [drag, setDrag] = useState<Box | null>(null);
  const [origin, setOrigin] = useState<{ x: number; y: number } | null>(null);
  const [windows, setWindows] = useState<WindowChoice[] | null>(null);
  const [notice, setNotice] = useState("");

  useEffect(() => {
    if (!payload?.path) return;
    let alive = true;
    void api.imageUrl(payload.path).then((next) => {
      if (alive) setUrl(next);
    }).catch((err: unknown) => setNotice(messageOf(err)));
    return () => {
      alive = false;
    };
  }, [payload?.path]);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        void api.cancelCapture();
      }
      if (event.key.toLowerCase() === "f") {
        event.preventDefault();
        void takeFull();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  const viewSize = () => {
    const box = stage.current?.getBoundingClientRect();
    return { width: box?.width ?? window.innerWidth, height: box?.height ?? window.innerHeight };
  };

  const ocr = payload?.mode === "ocr";

  const send = async (box: Box) => {
    if (!payload) return;
    const view = viewSize();
    const request = {
      path: payload.path,
      x: Math.round(box.x),
      y: Math.round(box.y),
      width: Math.max(1, Math.round(box.w)),
      height: Math.max(1, Math.round(box.h)),
      viewWidth: view.width,
      viewHeight: view.height,
    };
    try {
      if (ocr) await api.ocrRegion(request);
      else await api.captureRegion(request);
    } catch (err) {
      setNotice(messageOf(err));
    }
  };

  const takeFull = async () => {
    const view = viewSize();
    await send({ x: 0, y: 0, w: view.width, h: view.height });
  };

  if (!payload) {
    return <div className="grid h-full place-items-center text-sm text-white">This capture window has no image.</div>;
  }

  return (
    <div
      ref={stage}
      className="relative h-full w-full cursor-crosshair overflow-hidden bg-black"
      onPointerDown={(event) => {
        const box = stage.current?.getBoundingClientRect();
        if (!box) return;
        const point = { x: event.clientX - box.left, y: event.clientY - box.top };
        setOrigin(point);
        setDrag({ ...point, w: 0, h: 0 });
        event.currentTarget.setPointerCapture(event.pointerId);
      }}
      onPointerMove={(event) => {
        if (!origin) return;
        const box = stage.current?.getBoundingClientRect();
        if (!box) return;
        const x = event.clientX - box.left;
        const y = event.clientY - box.top;
        setDrag({
          x: Math.min(origin.x, x),
          y: Math.min(origin.y, y),
          w: Math.abs(x - origin.x),
          h: Math.abs(y - origin.y),
        });
      }}
      onPointerUp={() => {
        const box = drag;
        setOrigin(null);
        if (box && box.w > 6 && box.h > 6) void send(box);
      }}
    >
      {url ? <img src={url} alt="" className="pointer-events-none h-full w-full object-fill" /> : null}
      <div className="pointer-events-none absolute inset-0 bg-black/35" />
      {drag && drag.w > 0 ? (
        <div
          className="pointer-events-none absolute border-2 border-white shadow-[0_0_0_9999px_rgb(0_0_0/45%)]"
          style={{ left: drag.x, top: drag.y, width: drag.w, height: drag.h }}
        >
          {url ? (
            <img
              src={url}
              alt=""
              className="absolute max-w-none"
              style={{
                width: stage.current?.clientWidth,
                height: stage.current?.clientHeight,
                left: -drag.x,
                top: -drag.y,
              }}
            />
          ) : null}
        </div>
      ) : null}
      <div className="pointer-events-auto absolute bottom-6 left-1/2 flex -translate-x-1/2 items-center gap-2 rounded-full bg-black/75 px-3 py-2 text-sm text-white">
        <span className="px-2 text-white/80">{ocr ? "Drag a region to copy the text · Esc cancel" : "Drag a region · F full screen · Esc cancel"}</span>
        {ocr ? null : <button
          className="rounded-full bg-white/15 px-3 py-1"
          onPointerDown={(event) => event.stopPropagation()}
          onClick={() => void takeFull()}
        >
          Full screen
        </button>}
        {ocr ? null : <button
          className="rounded-full bg-white/15 px-3 py-1"
          onPointerDown={(event) => event.stopPropagation()}
          onClick={() => {
            void api.windows().then(setWindows).catch((err: unknown) => setNotice(messageOf(err)));
          }}
        >
          Window
        </button>}
      </div>
      {windows ? (
        <div
          className="absolute right-4 top-4 max-h-[70vh] w-80 overflow-auto rounded-3xl bg-[#1c1916] p-2 text-white shadow-2xl"
          onPointerDown={(event) => event.stopPropagation()}
        >
          {windows.length === 0 ? <p className="px-3 py-4 text-sm text-white/70">No windows to capture.</p> : null}
          {windows.map((item) => (
            <button
              key={`${item.app}-${item.title}`}
              className="block w-full rounded-2xl px-3 py-2 text-left hover:bg-white/10"
              onClick={() => {
                void api.captureWindow(item.title, item.app).catch((err: unknown) => setNotice(messageOf(err)));
              }}
            >
              <span className="block truncate text-sm">{item.title}</span>
              <span className="block truncate text-xs text-white/60">{item.app} · {item.width}×{item.height}</span>
            </button>
          ))}
        </div>
      ) : null}
      {notice ? <p className="absolute left-4 top-4 rounded-2xl bg-black/80 px-3 py-2 text-sm text-white">{notice}</p> : null}
    </div>
  );
}

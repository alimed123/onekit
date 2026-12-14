import { useEffect, useRef, useState, type ReactNode } from "react";
import { setDropListener } from "./lib/dropbus";

export function useFileDrop(onDrop: (paths: string[]) => void) {
  useEffect(() => {
    setDropListener(onDrop);
    return () => setDropListener(null);
  }, [onDrop]);
}

export function Empty({ title, body, action }: { title: string; body: string; action?: ReactNode }) {
  return (
    <div className="grid min-h-56 place-items-center rounded-3xl border border-dashed border-line bg-raised/70 px-6 py-12 text-center">
      <div className="max-w-md">
        <h3 className="font-display text-[28px] leading-none tracking-tight">{title}</h3>
        <p className="mt-3 text-sm leading-relaxed text-muted">{body}</p>
        {action ? <div className="mt-5 flex justify-center gap-2">{action}</div> : null}
      </div>
    </div>
  );
}

export function Compare({ before, after }: { before: string; after: string }) {
  const ref = useRef<HTMLDivElement>(null);
  const [x, setX] = useState(58);
  const move = (clientX: number) => {
    const box = ref.current?.getBoundingClientRect();
    if (!box || box.width === 0) return;
    setX(Math.min(100, Math.max(0, ((clientX - box.left) / box.width) * 100)));
  };
  return (
    <div
      ref={ref}
      className="compare checker mx-auto aspect-square w-full max-w-[480px]"
      onPointerDown={(event) => {
        event.currentTarget.setPointerCapture(event.pointerId);
        move(event.clientX);
      }}
      onPointerMove={(event) => {
        if (event.currentTarget.hasPointerCapture(event.pointerId)) move(event.clientX);
      }}
    >
      <img src={before} alt="Original" />
      <img src={after} alt="Cutout" style={{ clipPath: `inset(0 0 0 ${x}%)` }} />
      <div className="compare-bar" style={{ left: `${x}%` }} />
      <span className="absolute left-3 top-3 rounded-full bg-raised/90 px-2 py-1 text-[11px] text-muted">Before</span>
      <span className="absolute right-3 top-3 rounded-full bg-raised/90 px-2 py-1 text-[11px] text-muted">After</span>
    </div>
  );
}

export const primary =
  "inline-flex items-center justify-center gap-2 rounded-full bg-copper px-4 py-2 text-sm font-medium text-copperink transition hover:brightness-105 disabled:opacity-45";
export const quiet =
  "inline-flex items-center justify-center gap-2 rounded-full border border-line bg-raised px-4 py-2 text-sm text-ink transition hover:border-copper disabled:opacity-45";
export const field =
  "w-full rounded-2xl border border-line bg-raised px-3 py-2 text-sm outline-none ring-copper/40 placeholder:text-faint focus:ring-2";
export const card = "rounded-3xl border border-line bg-raised shadow-[var(--shadow)]";

import { useEffect, useState } from "react";
import { primary, quiet } from "../ui";

const modes = [
  { id: "focus", label: "Focus", seconds: 25 * 60 },
  { id: "short", label: "Short break", seconds: 5 * 60 },
  { id: "long", label: "Long break", seconds: 15 * 60 },
] as const;

type Stored = { mode: string; endsAt: number; running: boolean; remaining: number };

const key = "onekit-focus";

function read(): Stored {
  try {
    const raw = localStorage.getItem(key);
    if (raw) return JSON.parse(raw) as Stored;
  } catch {
    /* keep the default */
  }
  return { mode: "focus", endsAt: 0, running: false, remaining: 25 * 60 };
}

export function Focus() {
  const [state, setState] = useState<Stored>(read);
  const [now, setNow] = useState(() => Date.now());

  useEffect(() => {
    localStorage.setItem(key, JSON.stringify(state));
  }, [state]);

  useEffect(() => {
    if (!state.running) return;
    const timer = window.setInterval(() => setNow(Date.now()), 250);
    return () => window.clearInterval(timer);
  }, [state.running]);

  const mode = modes.find((item) => item.id === state.mode) ?? modes[0];
  const remaining = state.running ? Math.max(0, Math.ceil((state.endsAt - now) / 1000)) : state.remaining;
  const done = state.running && remaining === 0;
  const minutes = Math.floor(remaining / 60).toString().padStart(2, "0");
  const seconds = (remaining % 60).toString().padStart(2, "0");

  return (
    <div className="grid min-h-[420px] place-items-center">
      <div className="text-center">
        <div className="mb-4 flex justify-center gap-2">
          {modes.map((item) => (
            <button
              key={item.id}
              className={state.mode === item.id ? primary : quiet}
              onClick={() => setState({ mode: item.id, endsAt: 0, running: false, remaining: item.seconds })}
            >
              {item.label}
            </button>
          ))}
        </div>
        <p className="font-display text-8xl tracking-tight tabular-nums">{minutes}:{seconds}</p>
        <p className="mt-2 text-sm text-muted">{done ? "Time. Stretch, then start the next one." : "Stored in this window only."}</p>
        <div className="mt-6 flex justify-center gap-2">
          <button
            className={primary}
            onClick={() => {
              if (state.running) {
                setState({ ...state, running: false, remaining });
              } else {
                const next = remaining > 0 ? remaining : mode.seconds;
                setState({ ...state, running: true, remaining: next, endsAt: Date.now() + next * 1000 });
              }
            }}
          >
            {state.running && !done ? "Pause" : "Start"}
          </button>
          <button className={quiet} onClick={() => setState({ mode: mode.id, endsAt: 0, running: false, remaining: mode.seconds })}>
            Reset
          </button>
        </div>
      </div>
    </div>
  );
}

import { useEffect, useState } from "react";
import { api, type UnitCategory } from "../lib/api";
import { messageOf } from "../lib/format";
import { useShell } from "../shell";
import { field, primary } from "../ui";

function defaultPair(item: UnitCategory): [string, string] {
  const ids = item.units.map((unit) => unit.id);
  const preferred: Record<string, [string, string]> = {
    length: ["m", "ft"],
    mass: ["kg", "lb"],
    temperature: ["C", "F"],
    data: ["MB", "MiB"],
    time: ["min", "h"],
  };
  const [from, to] = preferred[item.id] ?? [ids[0] ?? "", ids[1] ?? ids[0] ?? ""];
  return [ids.includes(from) ? from : ids[0] ?? "", ids.includes(to) ? to : ids[1] ?? ids[0] ?? ""];
}

export function Units() {
  const { toast } = useShell();
  const [catalog, setCatalog] = useState<UnitCategory[]>([]);
  const [category, setCategory] = useState("length");
  const [value, setValue] = useState("1");
  const [from, setFrom] = useState("m");
  const [to, setTo] = useState("ft");
  const [result, setResult] = useState<number | null>(null);

  useEffect(() => {
    const timer = window.setTimeout(() => {
      void api.units().then((items) => {
        setCatalog(items);
        const first = items.find((item) => item.id === "length") ?? items[0];
        if (!first) return;
        const [nextFrom, nextTo] = defaultPair(first);
        setCategory(first.id);
        setFrom(nextFrom);
        setTo(nextTo);
      }).catch((err: unknown) => toast(messageOf(err), "err"));
    }, 0);
    return () => window.clearTimeout(timer);
  }, [toast]);

  const current = catalog.find((item) => item.id === category);

  const convert = async () => {
    try {
      setResult(await api.convertUnit(category, Number(value), from, to));
    } catch (err) {
      toast(messageOf(err), "err");
    }
  };

  return (
    <div className="grid max-w-xl gap-4">
      <div className="flex flex-wrap gap-2">
        {catalog.map((item) => (
          <button
            key={item.id}
            className={item.id === category ? primary : "rounded-full border border-line px-3 py-1.5 text-sm"}
            onClick={() => {
              const [nextFrom, nextTo] = defaultPair(item);
              setCategory(item.id);
              setFrom(nextFrom);
              setTo(nextTo);
              setResult(null);
            }}
          >
            {item.label}
          </button>
        ))}
      </div>
      <div className="grid gap-3 rounded-3xl border border-line bg-raised p-4">
        <input className={`${field} font-display text-3xl`} value={value} onChange={(event) => setValue(event.target.value)} />
        <div className="grid grid-cols-2 gap-2">
          <select className={field} value={from} onChange={(event) => setFrom(event.target.value)}>
            {current?.units.map((unit) => <option key={unit.id} value={unit.id}>{unit.label}</option>)}
          </select>
          <select className={field} value={to} onChange={(event) => setTo(event.target.value)}>
            {current?.units.map((unit) => <option key={unit.id} value={unit.id}>{unit.label}</option>)}
          </select>
        </div>
        <button className={primary} onClick={() => void convert()}>Convert</button>
        <p className="font-display text-4xl tracking-tight">{result === null ? "—" : result.toLocaleString(undefined, { maximumFractionDigits: 6 })}</p>
      </div>
    </div>
  );
}

import { useCallback, useState } from "react";
import { api, pickFiles } from "../lib/api";
import { fileName, formatBytes, messageOf } from "../lib/format";
import { useShell } from "../shell";
import { field, primary, quiet, useFileDrop } from "../ui";

const tabs = ["JSON", "Base64", "URL", "Hash", "UUID", "Time"] as const;
type Tab = (typeof tabs)[number];

export function Dev() {
  const { toast } = useShell();
  const [tab, setTab] = useState<Tab>("JSON");
  const [input, setInput] = useState('{\n  "app": "OneKit"\n}');
  const [output, setOutput] = useState("");
  const [algo, setAlgo] = useState("sha256");
  const [fileHash, setFileHash] = useState("");

  const run = async () => {
    try {
      if (tab === "JSON") setOutput(await api.json(input, true));
      if (tab === "Base64") setOutput(await api.base64(input, false, false));
      if (tab === "URL") setOutput(await api.url(input, false));
      if (tab === "Hash") setOutput(await api.hash(input, algo));
      if (tab === "UUID") setOutput((await api.uuid("v4", 4)).join("\n"));
      if (tab === "Time") {
        const parsed = input.trim() ? Number(input.trim()) : null;
        const parts = await api.time(parsed !== null && Number.isFinite(parsed) ? parsed : null);
        setOutput(`${parts.isoUtc}\n${parts.rfc2822}\nseconds ${parts.unixSeconds}\nmillis ${parts.unixMillis}`);
      }
    } catch (err) {
      toast(messageOf(err), "err");
    }
  };

  const inverse = async () => {
    try {
      if (tab === "JSON") setOutput(await api.json(input, false));
      if (tab === "Base64") setOutput(await api.base64(input, true, false));
      if (tab === "URL") setOutput(await api.url(input, true));
      if (tab === "UUID") setOutput((await api.uuid("v7", 4)).join("\n"));
    } catch (err) {
      toast(messageOf(err), "err");
    }
  };

  const hashPath = useCallback(async (path: string) => {
    try {
      const result = await api.hashFile(path, algo);
      setFileHash(`${result.algo}  ${result.hex}\n${fileName(path)} · ${formatBytes(result.bytes)}`);
      toast("Hashed the file.");
    } catch (err) {
      toast(messageOf(err), "err");
    }
  }, [algo, toast]);

  useFileDrop((paths) => {
    if (paths[0]) void hashPath(paths[0]);
  });

  return (
    <div className="grid gap-4">
      <div className="flex flex-wrap gap-2">
        {tabs.map((item) => (
          <button key={item} className={tab === item ? primary : quiet} onClick={() => { setTab(item); setOutput(""); }}>{item}</button>
        ))}
        {tab === "Hash" ? (
          <select className={`${field} w-auto`} value={algo} onChange={(event) => setAlgo(event.target.value)}>
            {["md5", "sha1", "sha256", "sha512"].map((item) => <option key={item}>{item}</option>)}
          </select>
        ) : null}
      </div>
      <textarea className={`${field} min-h-40 font-mono text-[13px]`} value={input} onChange={(event) => setInput(event.target.value)} />
      <div className="flex flex-wrap gap-2">
        <button className={primary} onClick={() => void run()}>{tab === "JSON" ? "Format" : tab === "UUID" ? "UUID v4" : "Run"}</button>
        {tab === "JSON" || tab === "Base64" || tab === "URL" || tab === "UUID" ? (
          <button className={quiet} onClick={() => void inverse()}>
            {tab === "JSON" ? "Minify" : tab === "UUID" ? "UUID v7" : "Decode"}
          </button>
        ) : null}
        <button className={quiet} disabled={!output} onClick={() => void navigator.clipboard.writeText(output).then(() => toast("Copied."))}>Copy</button>
        {tab === "Hash" ? (
          <button className={quiet} onClick={() => {
            void pickFiles([{ name: "Any file", extensions: ["*"] }], false).then((paths) => {
              if (paths[0]) void hashPath(paths[0]);
            });
          }}>
            Hash a file
          </button>
        ) : null}
      </div>
      <pre className="min-h-24 overflow-auto rounded-3xl border border-line bg-sunken p-4 font-mono text-xs leading-relaxed">{output || "Result"}</pre>
      {fileHash ? <pre className="overflow-auto rounded-3xl border border-line bg-raised p-4 font-mono text-xs">{fileHash}</pre> : null}
      {tab === "Time" ? <p className="text-xs text-faint">Leave the box empty for now. A short number is seconds. A long one is milliseconds.</p> : null}
    </div>
  );
}

import { useEffect, useState } from "react";
import initWasm, { smoke_check } from "./wasm-pkg/engine_wasm";

export default function App() {
  const [status, setStatus] = useState<string>("Loading Rust/WASM engine...");
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;

    initWasm()
      .then(() => {
        if (cancelled) return;
        setStatus(smoke_check());
      })
      .catch((err: unknown) => {
        if (cancelled) return;
        setError(err instanceof Error ? err.message : String(err));
      });

    return () => {
      cancelled = true;
    };
  }, []);

  return (
    <div className="h-full w-full flex flex-col items-center justify-center bg-zinc-950 text-zinc-100 p-6">
      <div className="max-w-md w-full rounded-2xl border border-zinc-800 bg-zinc-900/80 p-6 shadow-xl">
        <div className="flex items-center justify-between mb-3">
          <h1 className="text-lg font-semibold tracking-tight">SCRL Studio</h1>
          <span className="text-xs px-2 py-0.5 rounded-full bg-emerald-500/15 text-emerald-400 border border-emerald-500/30">
            Task 1 Scaffold
          </span>
        </div>
        <p className="text-sm text-zinc-400 mb-4">
          Monorepo &amp; Rust/WASM toolchain smoke check.
        </p>
        {error ? (
          <div className="rounded-lg bg-red-950/60 border border-red-800/60 p-3 text-xs text-red-300 font-mono">
            {error}
          </div>
        ) : (
          <div className="rounded-lg bg-zinc-950 border border-zinc-800 p-3 text-xs text-emerald-300 font-mono">
            {status}
          </div>
        )}
      </div>
    </div>
  );
}

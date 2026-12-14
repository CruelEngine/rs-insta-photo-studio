import React, { createContext, useCallback, useContext, useRef } from "react";
import initWasm, { CanvasEngine } from "../wasm-pkg/engine_wasm";
import { useEditorStore } from "../store/useEditorStore";

interface EngineContextValue {
  engineRef: React.MutableRefObject<CanvasEngine | null>;
  initCanvas: (canvas: HTMLCanvasElement) => () => void;
}

const EngineContext = createContext<EngineContextValue | null>(null);

let wasmBootPromise: Promise<unknown> | null = null;
function ensureWasmLoaded() {
  if (!wasmBootPromise) {
    wasmBootPromise = initWasm();
  }
  return wasmBootPromise;
}

export function EngineProvider({ children }: { children: React.ReactNode }) {
  const engineRef = useRef<CanvasEngine | null>(null);
  const inFlightRef = useRef<Promise<void>>(Promise.resolve());
  const setReady = useEditorStore((s) => s.setReady);
  const setError = useEditorStore((s) => s.setError);

  const initCanvas = useCallback(
    (canvas: HTMLCanvasElement) => {
      let cancelled = false;

      const start = async () => {
        try {
          setError(null);
          await ensureWasmLoaded();
          if (cancelled) return;

          const rect = canvas.getBoundingClientRect();
          const width = Math.max(rect.width, 1);
          const height = Math.max(rect.height, 1);
          const dpr = window.devicePixelRatio || 1;

          canvas.width = Math.round(width * dpr);
          canvas.height = Math.round(height * dpr);

          const engine = await CanvasEngine.create(canvas, width, height, dpr);
          if (cancelled) {
            engine.free();
            return;
          }

          engineRef.current = engine;
          setReady(true);
        } catch (err) {
          if (!cancelled) {
            setError(err instanceof Error ? err.message : String(err));
          }
        }
      };

      // Serialize initialization across React StrictMode double-mounts
      inFlightRef.current = inFlightRef.current.then(start, start);

      return () => {
        cancelled = true;
        setReady(false);
        if (engineRef.current) {
          engineRef.current.free();
          engineRef.current = null;
        }
      };
    },
    [setError, setReady]
  );

  return (
    <EngineContext.Provider value={{ engineRef, initCanvas }}>
      {children}
    </EngineContext.Provider>
  );
}

export function useEngine() {
  const ctx = useContext(EngineContext);
  if (!ctx) {
    throw new Error("useEngine must be used inside EngineProvider");
  }
  return ctx;
}

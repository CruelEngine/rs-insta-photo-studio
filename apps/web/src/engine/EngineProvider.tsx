import React, {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useRef,
} from "react";
import initWasm, { CanvasEngine } from "../wasm-pkg/engine_wasm";
import { decodeImageProxy, originalBlobRegistry } from "./imageLoader";
import { loadAutosaveProject, saveAutosaveProject } from "./projectStorage";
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
  const skipInitialAutosaveRef = useRef(true);
  const ready = useEditorStore((s) => s.ready);
  const revision = useEditorStore((s) => s.revision);
  const assets = useEditorStore((s) => s.assets);
  const setReady = useEditorStore((s) => s.setReady);
  const setError = useEditorStore((s) => s.setError);
  const setSaveStatus = useEditorStore((s) => s.setSaveStatus);
  const registerAsset = useEditorStore((s) => s.registerAsset);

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

          try {
            const saved = await loadAutosaveProject();
            if (saved && !cancelled) {
              for (const item of saved.assets) {
                const proxy = await decodeImageProxy(item.blob);
                const hash = engine.restore_texture_rgba(
                  proxy.rgba,
                  proxy.proxyWidth,
                  proxy.proxyHeight
                );
                if (!originalBlobRegistry.has(hash)) {
                  originalBlobRegistry.set(hash, item.blob);
                }
                registerAsset({
                  hash,
                  name: item.meta.name,
                  previewUrl: URL.createObjectURL(item.blob),
                  naturalWidth: item.meta.naturalWidth,
                  naturalHeight: item.meta.naturalHeight,
                });
              }
              engine.import_project_json(saved.projectJson);
              setSaveStatus("saved", saved.updatedAt);
            }
          } catch (restoreErr) {
            console.warn("IndexedDB autosave restore skipped:", restoreErr);
          }

          if (cancelled) {
            engine.free();
            return;
          }

          skipInitialAutosaveRef.current = true;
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
    [setError, setReady, setSaveStatus, registerAsset]
  );

  useEffect(() => {
    if (!ready || revision === 0) return;
    if (skipInitialAutosaveRef.current) {
      skipInitialAutosaveRef.current = false;
      return;
    }

    const timer = window.setTimeout(async () => {
      const engine = engineRef.current;
      if (!engine) return;
      try {
        setSaveStatus("saving");
        const projectJson = engine.export_project_json();
        const refs = (engine.referenced_texture_hashes() as string[]) ?? [];
        const updatedAt = await saveAutosaveProject(projectJson, assets, refs);
        setSaveStatus("saved", updatedAt);
      } catch (err) {
        console.warn("IndexedDB autosave failed:", err);
        setSaveStatus("idle");
      }
    }, 900);

    return () => window.clearTimeout(timer);
  }, [ready, revision, assets, setSaveStatus]);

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

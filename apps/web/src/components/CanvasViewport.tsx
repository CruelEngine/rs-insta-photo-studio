import { useEffect, useRef, useState } from "react";
import { useEngine } from "../engine/EngineProvider";
import { uploadImageFileToEngine } from "../engine/imageLoader";
import { useRenderLoop } from "../engine/useRenderLoop";
import { useEditorStore } from "../store/useEditorStore";

export function CanvasViewport() {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const { engineRef, initCanvas } = useEngine();
  const error = useEditorStore((s) => s.error);
  const ready = useEditorStore((s) => s.ready);
  const registerAsset = useEditorStore((s) => s.registerAsset);
  const [dragOver, setDragOver] = useState(false);
  const [cursor, setCursor] = useState<string>("grab");

  useRenderLoop();

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    return initCanvas(canvas);
  }, [initCanvas]);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;

    const observer = new ResizeObserver((entries) => {
      const entry = entries[0];
      if (!entry) return;
      const { width, height } = entry.contentRect;
      const dpr = window.devicePixelRatio || 1;
      canvas.width = Math.max(1, Math.round(width * dpr));
      canvas.height = Math.max(1, Math.round(height * dpr));
      engineRef.current?.resize(width, height, dpr);
    });

    observer.observe(canvas);
    return () => observer.disconnect();
  }, [engineRef]);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.target instanceof HTMLInputElement || e.target instanceof HTMLTextAreaElement) return;
      const engine = engineRef.current;
      if (!engine) return;

      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "z") {
        e.preventDefault();
        if (e.shiftKey) {
          engine.redo();
        } else {
          engine.undo();
        }
        return;
      }
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "y") {
        e.preventDefault();
        engine.redo();
        return;
      }
      if (e.key === "Backspace" || e.key === "Delete") {
        e.preventDefault();
      }
      engine.on_key_down(e.key);
    };
    const onKeyUp = (e: KeyboardEvent) => {
      engineRef.current?.on_key_up(e.key);
    };
    window.addEventListener("keydown", onKeyDown);
    window.addEventListener("keyup", onKeyUp);
    return () => {
      window.removeEventListener("keydown", onKeyDown);
      window.removeEventListener("keyup", onKeyUp);
    };
  }, [engineRef]);

  const toLocalCoords = (clientX: number, clientY: number) => {
    const rect = canvasRef.current?.getBoundingClientRect();
    if (!rect) return { x: clientX, y: clientY };
    return { x: clientX - rect.left, y: clientY - rect.top };
  };

  const handleDrop = async (e: React.DragEvent<HTMLDivElement>) => {
    e.preventDefault();
    setDragOver(false);
    const engine = engineRef.current;
    if (!engine) return;

    const { x, y } = toLocalCoords(e.clientX, e.clientY);
    const files = Array.from(e.dataTransfer.files).filter((f) =>
      f.type.startsWith("image/")
    );
    for (let i = 0; i < files.length; i++) {
      const offset = i * 24;
      const asset = await uploadImageFileToEngine(
        engine,
        files[i],
        x + offset,
        y + offset
      );
      registerAsset(asset);
    }
  };

  return (
    <div
      className="relative flex-1 w-full h-full overflow-hidden bg-zinc-950"
      onDragOver={(e) => {
        e.preventDefault();
        if (!dragOver) setDragOver(true);
      }}
      onDragLeave={() => setDragOver(false)}
      onDrop={handleDrop}
    >
      <canvas
        ref={canvasRef}
        style={{ cursor }}
        className="w-full h-full block touch-none"
        onPointerDown={(e) => {
          e.currentTarget.setPointerCapture(e.pointerId);
          const { x, y } = toLocalCoords(e.clientX, e.clientY);
          engineRef.current?.on_pointer_down(e.pointerId, x, y, e.button, performance.now());
          if (engineRef.current) {
            setCursor(engineRef.current.cursor_for_point(x, y));
          }
        }}
        onPointerMove={(e) => {
          const { x, y } = toLocalCoords(e.clientX, e.clientY);
          engineRef.current?.on_pointer_move(e.pointerId, x, y, performance.now());
          if (engineRef.current) {
            setCursor(engineRef.current.cursor_for_point(x, y));
          }
        }}
        onPointerUp={(e) => {
          if (e.currentTarget.hasPointerCapture(e.pointerId)) {
            e.currentTarget.releasePointerCapture(e.pointerId);
          }
          engineRef.current?.on_pointer_up(e.pointerId);
          const { x, y } = toLocalCoords(e.clientX, e.clientY);
          if (engineRef.current) {
            setCursor(engineRef.current.cursor_for_point(x, y));
          }
        }}
        onPointerCancel={(e) => {
          engineRef.current?.on_pointer_cancel(e.pointerId);
        }}
        onWheel={(e) => {
          const { x, y } = toLocalCoords(e.clientX, e.clientY);
          engineRef.current?.on_wheel(x, y, e.deltaX, e.deltaY, e.ctrlKey || e.metaKey);
        }}
      />

      {dragOver && (
        <div className="pointer-events-none absolute inset-3 rounded-2xl border-2 border-dashed border-blue-400 bg-blue-500/10 flex items-center justify-center">
          <span className="rounded-lg bg-zinc-900/90 px-4 py-2 text-xs font-medium text-blue-200 border border-blue-500/40">
            Drop photo onto canvas or inside a frame
          </span>
        </div>
      )}

      {!ready && !error && (
        <div className="pointer-events-none absolute inset-0 flex items-center justify-center">
          <div className="rounded-xl bg-zinc-900/90 border border-zinc-800 px-4 py-2.5 text-xs text-zinc-300 shadow-lg">
            Initializing WebGPU / WebGL2 renderer...
          </div>
        </div>
      )}

      {error && (
        <div className="absolute inset-0 flex items-center justify-center p-6">
          <div className="max-w-md rounded-xl bg-red-950/90 border border-red-800 p-4 text-xs text-red-200 font-mono">
            {error}
          </div>
        </div>
      )}
    </div>
  );
}

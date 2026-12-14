import { useEffect, useRef } from "react";
import { useEngine } from "../engine/EngineProvider";
import { useRenderLoop } from "../engine/useRenderLoop";
import { useEditorStore } from "../store/useEditorStore";

export function CanvasViewport() {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const { engineRef, initCanvas } = useEngine();
  const error = useEditorStore((s) => s.error);
  const ready = useEditorStore((s) => s.ready);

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
      engineRef.current?.on_key_down(e.key);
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

  return (
    <div className="relative flex-1 w-full h-full overflow-hidden bg-zinc-950">
      <canvas
        ref={canvasRef}
        className="w-full h-full block touch-none cursor-grab active:cursor-grabbing"
        onPointerDown={(e) => {
          e.currentTarget.setPointerCapture(e.pointerId);
          const { x, y } = toLocalCoords(e.clientX, e.clientY);
          engineRef.current?.on_pointer_down(e.pointerId, x, y, e.button, performance.now());
        }}
        onPointerMove={(e) => {
          const { x, y } = toLocalCoords(e.clientX, e.clientY);
          engineRef.current?.on_pointer_move(e.pointerId, x, y, performance.now());
        }}
        onPointerUp={(e) => {
          if (e.currentTarget.hasPointerCapture(e.pointerId)) {
            e.currentTarget.releasePointerCapture(e.pointerId);
          }
          engineRef.current?.on_pointer_up(e.pointerId);
        }}
        onPointerCancel={(e) => {
          engineRef.current?.on_pointer_cancel(e.pointerId);
        }}
        onWheel={(e) => {
          const { x, y } = toLocalCoords(e.clientX, e.clientY);
          engineRef.current?.on_wheel(x, y, e.deltaX, e.deltaY, e.ctrlKey || e.metaKey);
        }}
      />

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

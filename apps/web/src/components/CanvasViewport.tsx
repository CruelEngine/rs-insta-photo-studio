import { useCallback, useEffect, useRef, useState } from "react";
import { useEngine } from "../engine/EngineProvider";
import { uploadImageFileToEngine } from "../engine/imageLoader";
import { OverlaySyncPayload, useRenderLoop } from "../engine/useRenderLoop";
import { useEditorStore } from "../store/useEditorStore";

export function CanvasViewport() {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const overlayContainerRef = useRef<HTMLDivElement | null>(null);
  const textNodeRefs = useRef<Map<string, HTMLDivElement>>(new Map());
  const lastCameraTransformRef = useRef({ scale: 0.35, tx: 0, ty: 0 });
  const { engineRef, initCanvas } = useEngine();
  const error = useEditorStore((s) => s.error);
  const ready = useEditorStore((s) => s.ready);
  const textLayers = useEditorStore((s) => s.textLayers);
  const editingTextId = useEditorStore((s) => s.editingTextId);
  const setEditingTextId = useEditorStore((s) => s.setEditingTextId);
  const registerAsset = useEditorStore((s) => s.registerAsset);
  const [dragOver, setDragOver] = useState(false);
  const [cursor, setCursor] = useState<string>("grab");

  const handleOverlaySync = useCallback((payload: OverlaySyncPayload) => {
    lastCameraTransformRef.current = {
      scale: payload.scale,
      tx: payload.tx,
      ty: payload.ty,
    };
    if (overlayContainerRef.current) {
      overlayContainerRef.current.style.transform = `translate(${payload.tx}px, ${payload.ty}px) scale(${payload.scale})`;
    }
    for (const node of payload.nodes) {
      const el = textNodeRefs.current.get(node.id);
      if (!el) continue;
      el.style.width = `${node.width}px`;
      el.style.height = `${node.height}px`;
      el.style.transform = `translate(${node.x - node.width * 0.5}px, ${
        node.y - node.height * 0.5
      }px) rotate(${node.rotationRad}rad)`;
    }
  }, []);

  useRenderLoop(handleOverlaySync);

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
    const canvas = canvasRef.current;
    if (!canvas) return;
    // Prevent iOS Safari native pinch-zoom gesture from hijacking 2-finger canvas zoom
    const preventGesture = (e: Event) => e.preventDefault();
    canvas.addEventListener("gesturestart", preventGesture, { passive: false });
    canvas.addEventListener("gesturechange", preventGesture, { passive: false });
    return () => {
      canvas.removeEventListener("gesturestart", preventGesture);
      canvas.removeEventListener("gesturechange", preventGesture);
    };
  }, []);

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
      className="relative flex-1 w-full h-full overflow-hidden bg-zinc-950 touch-none select-none"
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
        onContextMenu={(e) => e.preventDefault()}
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
        onDoubleClick={(e) => {
          const { x, y } = toLocalCoords(e.clientX, e.clientY);
          const hitTextId = engineRef.current?.text_node_at_screen(x, y);
          if (hitTextId) {
            setEditingTextId(hitTextId);
          }
        }}
      />

      {/* Hybrid DOM Text Overlay Layer synced 1:1 to WASM camera matrix */}
      <div
        ref={overlayContainerRef}
        style={{
          transformOrigin: "0 0",
          transform: `translate(${lastCameraTransformRef.current.tx}px, ${lastCameraTransformRef.current.ty}px) scale(${lastCameraTransformRef.current.scale})`,
        }}
        className="pointer-events-none absolute left-0 top-0 w-0 h-0"
      >
        {textLayers.map((layer) => {
          if (!layer.visible) return null;
          const isEditing = editingTextId === layer.id;

          return (
            <div
              key={layer.id}
              ref={(el) => {
                if (el) {
                  textNodeRefs.current.set(layer.id, el);
                } else {
                  textNodeRefs.current.delete(layer.id);
                }
              }}
              style={{
                position: "absolute",
                left: 0,
                top: 0,
                width: `${layer.width}px`,
                height: `${layer.height}px`,
                opacity: layer.opacity,
                transformOrigin: "center center",
                transform: `translate(${layer.x - layer.width * 0.5}px, ${
                  layer.y - layer.height * 0.5
                }px) rotate(${layer.rotationRad}rad)`,
                pointerEvents: isEditing ? "auto" : "none",
              }}
              className="flex items-center justify-center p-2 box-border overflow-hidden select-none"
            >
              {isEditing ? (
                <textarea
                  autoFocus
                  value={layer.content}
                  onPointerDown={(e) => e.stopPropagation()}
                  onDoubleClick={(e) => e.stopPropagation()}
                  onChange={(e) =>
                    engineRef.current?.set_text_properties(
                      layer.id,
                      e.target.value,
                      layer.fontFamily,
                      layer.fontSize,
                      layer.color,
                      false
                    )
                  }
                  onKeyDown={(e) => {
                    if (e.key === "Escape") {
                      e.preventDefault();
                      engineRef.current?.commit_text_edit();
                      setEditingTextId(null);
                    }
                  }}
                  onBlur={() => {
                    engineRef.current?.commit_text_edit();
                    setEditingTextId(null);
                  }}
                  style={{
                    fontFamily: `"${layer.fontFamily}", sans-serif`,
                    fontSize: `${layer.fontSize}px`,
                    lineHeight: 1.2,
                    color: layer.color,
                  }}
                  className="w-full h-full bg-transparent text-center outline-none resize-none overflow-hidden select-text"
                />
              ) : (
                <div
                  style={{
                    fontFamily: `"${layer.fontFamily}", sans-serif`,
                    fontSize: `${layer.fontSize}px`,
                    lineHeight: 1.2,
                    color: layer.color,
                  }}
                  className="w-full text-center whitespace-pre-wrap break-words"
                >
                  {layer.content}
                </div>
              )}
            </div>
          );
        })}
      </div>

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

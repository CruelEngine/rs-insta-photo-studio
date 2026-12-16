import { useEffect, useRef } from "react";
import { useEngine } from "./EngineProvider";
import { UiSnapshot, useEditorStore } from "../store/useEditorStore";

export interface OverlayNodeTransform {
  id: string;
  x: number;
  y: number;
  width: number;
  height: number;
  rotationRad: number;
}

export interface OverlaySyncPayload {
  scale: number;
  tx: number;
  ty: number;
  nodes: OverlayNodeTransform[];
}

export function useRenderLoop(
  onOverlaySync?: (payload: OverlaySyncPayload) => void
) {
  const { engineRef } = useEngine();
  const ready = useEditorStore((s) => s.ready);
  const applySnapshot = useEditorStore((s) => s.applySnapshot);
  const overlaySyncRef = useRef(onOverlaySync);
  overlaySyncRef.current = onOverlaySync;

  useEffect(() => {
    if (!ready) return;
    let rafId = 0;

    const frame = (now: number) => {
      const engine = engineRef.current;
      if (engine) {
        engine.render(now);
        const ui = engine.poll_ui_state() as UiSnapshot | undefined;
        if (ui) {
          applySnapshot(ui);
        }
        const overlay = engine.poll_overlay_transforms() as
          | OverlaySyncPayload
          | undefined;
        if (overlay) {
          overlaySyncRef.current?.(overlay);
        }
      }
      rafId = requestAnimationFrame(frame);
    };

    rafId = requestAnimationFrame(frame);
    return () => cancelAnimationFrame(rafId);
  }, [ready, engineRef, applySnapshot]);
}

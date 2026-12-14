import { useEffect } from "react";
import { useEngine } from "./EngineProvider";
import { UiSnapshot, useEditorStore } from "../store/useEditorStore";

export function useRenderLoop() {
  const { engineRef } = useEngine();
  const ready = useEditorStore((s) => s.ready);
  const applySnapshot = useEditorStore((s) => s.applySnapshot);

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
      }
      rafId = requestAnimationFrame(frame);
    };

    rafId = requestAnimationFrame(frame);
    return () => cancelAnimationFrame(rafId);
  }, [ready, engineRef, applySnapshot]);
}

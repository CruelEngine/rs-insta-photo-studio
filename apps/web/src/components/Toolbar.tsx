import {
  Check,
  Maximize2,
  Minus,
  Plus,
  Redo2,
  Undo2,
  ZoomIn,
  ZoomOut,
} from "lucide-react";
import { useEngine } from "../engine/EngineProvider";
import { AspectRatioLabel, useEditorStore } from "../store/useEditorStore";

const ASPECT_RATIOS: { label: AspectRatioLabel; title: string }[] = [
  { label: "4:5", title: "Portrait (1080×1350)" },
  { label: "1:1", title: "Square (1080×1080)" },
  { label: "9:16", title: "Story (1080×1920)" },
];

export function Toolbar() {
  const { engineRef } = useEngine();
  const slideCount = useEditorStore((s) => s.slideCount);
  const aspectRatio = useEditorStore((s) => s.aspectRatio);
  const zoomPercent = useEditorStore((s) => s.zoomPercent);
  const backendName = useEditorStore((s) => s.backendName);
  const canUndo = useEditorStore((s) => s.canUndo);
  const canRedo = useEditorStore((s) => s.canRedo);
  const saveStatus = useEditorStore((s) => s.saveStatus);
  const lastSavedAt = useEditorStore((s) => s.lastSavedAt);

  const savedLabel =
    saveStatus === "saving"
      ? "Saving..."
      : saveStatus === "saved" && lastSavedAt
      ? `Saved ${new Date(lastSavedAt).toLocaleTimeString([], {
          hour: "2-digit",
          minute: "2-digit",
        })}`
      : null;

  return (
    <header className="h-12 shrink-0 border-b border-zinc-800 bg-zinc-900/95 px-3 flex items-center justify-between gap-3 z-10">
      <div className="flex items-center gap-2.5">
        <span className="font-semibold text-sm tracking-tight text-zinc-100">
          SCRL Studio
        </span>
        {backendName && (
          <span className="hidden md:inline-block text-[11px] px-2 py-0.5 rounded-full bg-zinc-800 text-zinc-400 border border-zinc-700/70">
            {backendName}
          </span>
        )}
        {savedLabel && (
          <span className="hidden lg:inline-flex items-center gap-1 text-[11px] text-zinc-500">
            {saveStatus === "saved" && (
              <Check className="w-3 h-3 text-emerald-500" />
            )}
            {savedLabel}
          </span>
        )}
      </div>

      <div className="flex items-center gap-2.5">
        {/* Undo / Redo */}
        <div className="flex items-center gap-0.5 bg-zinc-950 border border-zinc-800 rounded-lg px-1 py-1">
          <button
            type="button"
            title="Undo (Ctrl/Cmd+Z)"
            disabled={!canUndo}
            onClick={() => engineRef.current?.undo()}
            className="p-1 rounded hover:bg-zinc-800 disabled:opacity-30 text-zinc-300"
          >
            <Undo2 className="w-3.5 h-3.5" />
          </button>
          <button
            type="button"
            title="Redo (Ctrl/Cmd+Shift+Z)"
            disabled={!canRedo}
            onClick={() => engineRef.current?.redo()}
            className="p-1 rounded hover:bg-zinc-800 disabled:opacity-30 text-zinc-300"
          >
            <Redo2 className="w-3.5 h-3.5" />
          </button>
        </div>

        {/* Slide count control */}
        <div className="flex items-center gap-1 bg-zinc-950 border border-zinc-800 rounded-lg px-1.5 py-1">
          <button
            type="button"
            title="Remove slide"
            onClick={() => engineRef.current?.set_slide_count(slideCount - 1)}
            disabled={slideCount <= 1}
            className="p-1 rounded hover:bg-zinc-800 disabled:opacity-30 text-zinc-300"
          >
            <Minus className="w-3.5 h-3.5" />
          </button>
          <span className="text-xs font-medium text-zinc-200 px-1.5 min-w-[60px] text-center">
            {slideCount} {slideCount === 1 ? "Slide" : "Slides"}
          </span>
          <button
            type="button"
            title="Add slide"
            onClick={() => engineRef.current?.set_slide_count(slideCount + 1)}
            disabled={slideCount >= 20}
            className="p-1 rounded hover:bg-zinc-800 disabled:opacity-30 text-zinc-300"
          >
            <Plus className="w-3.5 h-3.5" />
          </button>
        </div>

        {/* Aspect ratio selector */}
        <div className="flex items-center bg-zinc-950 border border-zinc-800 rounded-lg p-0.5">
          {ASPECT_RATIOS.map((ar) => {
            const active = aspectRatio === ar.label;
            return (
              <button
                key={ar.label}
                type="button"
                title={ar.title}
                onClick={() => engineRef.current?.set_aspect_ratio(ar.label)}
                className={`px-2 py-1 text-xs rounded-md transition-colors ${
                  active
                    ? "bg-blue-600 text-white font-medium"
                    : "text-zinc-400 hover:text-zinc-200"
                }`}
              >
                {ar.label}
              </button>
            );
          })}
        </div>
      </div>

      {/* Zoom controls */}
      <div className="flex items-center gap-1 bg-zinc-950 border border-zinc-800 rounded-lg px-1.5 py-1">
        <button
          type="button"
          title="Zoom out"
          onClick={() => engineRef.current?.zoom_by(0.8)}
          className="p-1 rounded hover:bg-zinc-800 text-zinc-300"
        >
          <ZoomOut className="w-3.5 h-3.5" />
        </button>
        <span className="text-xs text-zinc-300 font-mono min-w-[42px] text-center">
          {zoomPercent}%
        </span>
        <button
          type="button"
          title="Zoom in"
          onClick={() => engineRef.current?.zoom_by(1.25)}
          className="p-1 rounded hover:bg-zinc-800 text-zinc-300"
        >
          <ZoomIn className="w-3.5 h-3.5" />
        </button>
        <button
          type="button"
          title="Fit all slides"
          onClick={() => engineRef.current?.fit_canvas()}
          className="p-1 rounded hover:bg-zinc-800 text-zinc-300 ml-0.5"
        >
          <Maximize2 className="w-3.5 h-3.5" />
        </button>
      </div>
    </header>
  );
}

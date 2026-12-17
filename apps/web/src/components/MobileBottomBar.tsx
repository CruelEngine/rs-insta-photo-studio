import {
  Layers,
  Maximize2,
  SlidersHorizontal,
  Trash2,
  Type,
  X,
} from "lucide-react";
import { useEngine } from "../engine/EngineProvider";
import { TEXT_PRESETS } from "../engine/fonts";
import { useEditorStore } from "../store/useEditorStore";
import { AssetDrawer } from "./AssetDrawer";
import { InspectorPanel } from "./InspectorPanel";

export function MobileBottomBar() {
  const { engineRef } = useEngine();
  const ready = useEditorStore((s) => s.ready);
  const hasSelection = useEditorStore((s) => s.hasSelection);
  const mobileSheet = useEditorStore((s) => s.mobileSheet);
  const setMobileSheet = useEditorStore((s) => s.setMobileSheet);

  const toggleSheet = (target: "assets" | "inspector") => {
    setMobileSheet(mobileSheet === target ? "none" : target);
  };

  return (
    <>
      {/* Bottom-Sheet Overlay Drawer on mobile (< md) */}
      {mobileSheet !== "none" && (
        <div className="md:hidden fixed inset-0 z-40 flex flex-col justify-end">
          <div
            className="absolute inset-0 bg-black/55 backdrop-blur-[1px]"
            onClick={() => setMobileSheet("none")}
          />

          <div className="relative z-10 max-h-[72dvh] rounded-t-2xl border-t border-zinc-700/80 bg-zinc-900 shadow-2xl flex flex-col pb-safe overflow-hidden">
            <div className="px-4 pt-2.5 pb-2 border-b border-zinc-800 flex items-center justify-between shrink-0">
              <div className="w-8" />
              <div className="flex flex-col items-center gap-1">
                <div className="w-10 h-1 rounded-full bg-zinc-700" />
                <span className="text-xs font-semibold text-zinc-200">
                  {mobileSheet === "assets"
                    ? "Media, Templates & Layers"
                    : "Inspector & Style"}
                </span>
              </div>
              <button
                type="button"
                aria-label="Close drawer"
                onClick={() => setMobileSheet("none")}
                className="p-1.5 rounded-lg bg-zinc-800 text-zinc-300"
              >
                <X className="w-4 h-4" />
              </button>
            </div>

            {mobileSheet === "assets" ? (
              <AssetDrawer variant="sheet" />
            ) : (
              <InspectorPanel variant="sheet" />
            )}
          </div>
        </div>
      )}

      {/* Persistent Mobile Dock (< md) */}
      <nav className="md:hidden shrink-0 border-t border-zinc-800 bg-zinc-900/95 pb-safe px-safe z-30">
        <div className="h-14 px-2 grid grid-cols-5 items-center gap-1">
          <button
            type="button"
            disabled={!ready}
            onClick={() => toggleSheet("assets")}
            className={`flex flex-col items-center justify-center gap-0.5 py-1.5 rounded-xl text-[10px] font-medium transition-colors ${
              mobileSheet === "assets"
                ? "bg-blue-600/20 text-blue-300"
                : "text-zinc-300 active:bg-zinc-800"
            }`}
          >
            <Layers className="w-4 h-4" />
            <span>Assets</span>
          </button>

          <button
            type="button"
            disabled={!ready}
            onClick={() => {
              engineRef.current?.add_text_layer(
                TEXT_PRESETS[0].content,
                TEXT_PRESETS[0].fontFamily,
                TEXT_PRESETS[0].fontSize,
                TEXT_PRESETS[0].color
              );
            }}
            className="flex flex-col items-center justify-center gap-0.5 py-1.5 rounded-xl text-[10px] font-medium text-zinc-300 active:bg-zinc-800 disabled:opacity-40"
          >
            <Type className="w-4 h-4" />
            <span>Text</span>
          </button>

          <button
            type="button"
            disabled={!ready}
            onClick={() => engineRef.current?.fit_canvas()}
            className="flex flex-col items-center justify-center gap-0.5 py-1.5 rounded-xl text-[10px] font-medium text-zinc-300 active:bg-zinc-800 disabled:opacity-40"
          >
            <Maximize2 className="w-4 h-4" />
            <span>Fit</span>
          </button>

          <button
            type="button"
            disabled={!ready}
            onClick={() => toggleSheet("inspector")}
            className={`relative flex flex-col items-center justify-center gap-0.5 py-1.5 rounded-xl text-[10px] font-medium transition-colors ${
              mobileSheet === "inspector"
                ? "bg-blue-600/20 text-blue-300"
                : "text-zinc-300 active:bg-zinc-800"
            }`}
          >
            <SlidersHorizontal className="w-4 h-4" />
            <span>Style</span>
            {hasSelection && (
              <span className="absolute top-1.5 right-3.5 w-1.5 h-1.5 rounded-full bg-blue-500" />
            )}
          </button>

          <button
            type="button"
            disabled={!ready || !hasSelection}
            onClick={() => engineRef.current?.delete_selected()}
            className="flex flex-col items-center justify-center gap-0.5 py-1.5 rounded-xl text-[10px] font-medium text-zinc-300 active:bg-red-900/40 disabled:opacity-30"
          >
            <Trash2 className="w-4 h-4" />
            <span>Delete</span>
          </button>
        </div>
      </nav>
    </>
  );
}

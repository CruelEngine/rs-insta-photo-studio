import { Palette, RotateCcw, SlidersHorizontal, Type } from "lucide-react";
import { useEngine } from "../engine/EngineProvider";
import { GOOGLE_FONTS } from "../engine/fonts";
import {
  PhotoAdjustments,
  TextLayerState,
  useEditorStore,
} from "../store/useEditorStore";

interface SliderSpec {
  key: keyof PhotoAdjustments;
  label: string;
  min: number;
  max: number;
  step: number;
  defaultValue: number;
  format: (value: number) => string;
}

const SLIDER_SPECS: SliderSpec[] = [
  {
    key: "exposure",
    label: "Exposure",
    min: -1,
    max: 1,
    step: 0.02,
    defaultValue: 0,
    format: (v) => `${v > 0 ? "+" : ""}${v.toFixed(2)} EV`,
  },
  {
    key: "contrast",
    label: "Contrast",
    min: -0.5,
    max: 0.5,
    step: 0.01,
    defaultValue: 0,
    format: (v) => `${v > 0 ? "+" : ""}${Math.round(v * 200)}%`,
  },
  {
    key: "saturation",
    label: "Saturation",
    min: -1,
    max: 1,
    step: 0.02,
    defaultValue: 0,
    format: (v) => `${v > 0 ? "+" : ""}${Math.round(v * 100)}%`,
  },
  {
    key: "warmth",
    label: "Warmth",
    min: -1,
    max: 1,
    step: 0.02,
    defaultValue: 0,
    format: (v) => `${v > 0 ? "+" : ""}${Math.round(v * 100)}%`,
  },
  {
    key: "vignette",
    label: "Vignette",
    min: 0,
    max: 1,
    step: 0.02,
    defaultValue: 0,
    format: (v) => `${Math.round(v * 100)}%`,
  },
  {
    key: "grain",
    label: "Film Grain",
    min: 0,
    max: 1,
    step: 0.02,
    defaultValue: 0,
    format: (v) => `${Math.round(v * 100)}%`,
  },
  {
    key: "borderRadius",
    label: "Corner Radius",
    min: 0,
    max: 240,
    step: 2,
    defaultValue: 0,
    format: (v) => `${Math.round(v)} px`,
  },
  {
    key: "opacity",
    label: "Opacity",
    min: 0,
    max: 1,
    step: 0.01,
    defaultValue: 1,
    format: (v) => `${Math.round(v * 100)}%`,
  },
];

const BACKGROUND_SWATCHES = [
  { name: "Warm Cream", hex: "#F5F1EB" },
  { name: "Pure White", hex: "#FFFFFF" },
  { name: "Soft Sand", hex: "#EAE2D6" },
  { name: "Sage Mist", hex: "#D9E2D5" },
  { name: "Slate Mist", hex: "#CBD5E1" },
  { name: "Terracotta", hex: "#D98A6C" },
  { name: "Charcoal", hex: "#18181B" },
  { name: "Pitch Black", hex: "#09090B" },
];

interface FilterPreset {
  name: string;
  values: Partial<PhotoAdjustments>;
}

const FILTER_PRESETS: FilterPreset[] = [
  {
    name: "Natural",
    values: {
      exposure: 0,
      contrast: 0,
      saturation: 0,
      warmth: 0,
      vignette: 0,
      grain: 0,
    },
  },
  {
    name: "Analog Film",
    values: {
      exposure: 0.06,
      contrast: 0.12,
      saturation: -0.1,
      warmth: 0.22,
      vignette: 0.28,
      grain: 0.35,
    },
  },
  {
    name: "B&W Crisp",
    values: {
      exposure: 0.05,
      contrast: 0.26,
      saturation: -1,
      warmth: 0,
      vignette: 0.3,
      grain: 0.25,
    },
  },
  {
    name: "Golden Hour",
    values: {
      exposure: 0.12,
      contrast: 0.08,
      saturation: 0.18,
      warmth: 0.45,
      vignette: 0.18,
      grain: 0.1,
    },
  },
];

export function InspectorPanel({
  variant = "sidebar",
}: {
  variant?: "sidebar" | "sheet";
} = {}) {
  const { engineRef } = useEngine();
  const ready = useEditorStore((s) => s.ready);
  const backgroundColor = useEditorStore((s) => s.backgroundColor);
  const selectedName = useEditorStore((s) => s.selectedName);
  const selectedAdjustments = useEditorStore((s) => s.selectedAdjustments);
  const selectedText = useEditorStore((s) => s.selectedText);

  const pushText = (next: TextLayerState, commit: boolean) => {
    engineRef.current?.set_text_properties(
      next.id,
      next.content,
      next.fontFamily,
      next.fontSize,
      next.color,
      commit
    );
  };

  const pushAdjustments = (next: PhotoAdjustments, commit: boolean) => {
    engineRef.current?.set_selected_adjustments(
      next.exposure,
      next.contrast,
      next.saturation,
      next.warmth,
      next.vignette,
      next.grain,
      next.borderRadius,
      next.opacity,
      commit
    );
  };

  const applyPreset = (preset: FilterPreset) => {
    if (!selectedAdjustments) return;
    pushAdjustments(
      {
        ...selectedAdjustments,
        ...preset.values,
      },
      true
    );
  };

  return (
    <aside
      className={
        variant === "sidebar"
          ? "hidden md:flex w-72 shrink-0 border-l border-zinc-800 bg-zinc-900/80 flex-col overflow-hidden"
          : "flex w-full flex-1 min-h-0 flex-col overflow-hidden"
      }
    >
      {/* Canvas Background Section */}
      <div className="p-3 border-b border-zinc-800 space-y-2.5">
        <div className="flex items-center justify-between">
          <span className="flex items-center gap-1.5 text-[11px] font-semibold uppercase tracking-wider text-zinc-400">
            <Palette className="w-3.5 h-3.5" />
            Canvas Background
          </span>
          <span className="text-[11px] font-mono text-zinc-400">
            {backgroundColor}
          </span>
        </div>

        <div className="flex items-center gap-2">
          <label
            title="Pick background color"
            className="relative w-8 h-8 rounded-lg border border-zinc-700 overflow-hidden cursor-pointer shrink-0"
            style={{ backgroundColor }}
          >
            <input
              type="color"
              disabled={!ready}
              value={backgroundColor}
              onChange={(e) =>
                engineRef.current?.set_background_color(e.target.value, false)
              }
              onBlur={() => engineRef.current?.commit_background_color()}
              className="absolute inset-0 opacity-0 w-full h-full cursor-pointer"
            />
          </label>

          <div className="grid grid-cols-4 gap-1.5 flex-1">
            {BACKGROUND_SWATCHES.map((swatch) => {
              const active =
                backgroundColor.toUpperCase() === swatch.hex.toUpperCase();
              return (
                <button
                  key={swatch.hex}
                  type="button"
                  disabled={!ready}
                  title={`${swatch.name} (${swatch.hex})`}
                  onClick={() =>
                    engineRef.current?.set_background_color(swatch.hex, true)
                  }
                  className={`h-6 rounded-md border transition-transform hover:scale-105 ${
                    active
                      ? "border-blue-500 ring-1 ring-blue-500"
                      : "border-zinc-700/80"
                  }`}
                  style={{ backgroundColor: swatch.hex }}
                />
              );
            })}
          </div>
        </div>
      </div>

      {/* Layer Adjustments Section */}
      <div className="flex-1 overflow-y-auto p-3 space-y-4">
        <div className="flex items-center justify-between gap-2">
          <div className="min-w-0">
            <div className="flex items-center gap-1.5 text-[11px] font-semibold uppercase tracking-wider text-zinc-400">
              <SlidersHorizontal className="w-3.5 h-3.5" />
              Adjustments
            </div>
            {selectedName && (
              <div className="text-xs text-zinc-200 truncate mt-0.5">
                {selectedName}
              </div>
            )}
          </div>

          {selectedAdjustments && (
            <button
              type="button"
              title="Reset all adjustments"
              onClick={() => engineRef.current?.reset_selected_adjustments()}
              className="flex items-center gap-1 px-2 py-1 rounded-md bg-zinc-800 hover:bg-zinc-700 text-[11px] text-zinc-300 transition-colors shrink-0"
            >
              <RotateCcw className="w-3 h-3" />
              Reset
            </button>
          )}
        </div>

        {!selectedAdjustments ? (
          <div className="rounded-xl border border-dashed border-zinc-800 p-5 text-center text-xs text-zinc-500 leading-relaxed">
            Select a photo, frame, or text layer on the canvas to edit its
            properties.
          </div>
        ) : (
          <>
            {selectedText && (
              <div className="space-y-3 pb-3 border-b border-zinc-800">
                <div className="flex items-center gap-1.5 text-[11px] font-semibold uppercase tracking-wider text-zinc-400">
                  <Type className="w-3.5 h-3.5" />
                  Typography
                </div>

                <textarea
                  rows={3}
                  value={selectedText.content}
                  onChange={(e) =>
                    pushText(
                      { ...selectedText, content: e.target.value },
                      false
                    )
                  }
                  onBlur={() => engineRef.current?.commit_text_edit()}
                  className="w-full rounded-lg bg-zinc-950 border border-zinc-800 focus:border-blue-500 outline-none p-2 text-xs text-zinc-100 resize-none"
                  placeholder="Enter text..."
                />

                <div className="space-y-1">
                  <label className="block text-[11px] text-zinc-400">
                    Font Family
                  </label>
                  <select
                    value={selectedText.fontFamily}
                    onChange={(e) =>
                      pushText(
                        { ...selectedText, fontFamily: e.target.value },
                        true
                      )
                    }
                    className="w-full rounded-lg bg-zinc-950 border border-zinc-800 px-2 py-1.5 text-xs text-zinc-200 outline-none focus:border-blue-500"
                  >
                    {GOOGLE_FONTS.map((f) => (
                      <option key={f.family} value={f.family}>
                        {f.family} ({f.category})
                      </option>
                    ))}
                  </select>
                </div>

                <div className="space-y-1">
                  <div className="flex items-center justify-between text-[11px]">
                    <span className="text-zinc-400">Font Size</span>
                    <span className="font-mono text-[10px] text-zinc-400">
                      {Math.round(selectedText.fontSize)} px
                    </span>
                  </div>
                  <input
                    type="range"
                    min={16}
                    max={180}
                    step={1}
                    value={selectedText.fontSize}
                    onChange={(e) =>
                      pushText(
                        {
                          ...selectedText,
                          fontSize: parseFloat(e.target.value),
                        },
                        false
                      )
                    }
                    onPointerUp={() => engineRef.current?.commit_text_edit()}
                    onKeyUp={() => engineRef.current?.commit_text_edit()}
                    onBlur={() => engineRef.current?.commit_text_edit()}
                    className="w-full h-1.5 rounded-lg appearance-none bg-zinc-800 accent-blue-500 cursor-pointer"
                  />
                </div>

                <div className="flex items-center justify-between gap-2">
                  <span className="text-[11px] text-zinc-400">Text Color</span>
                  <div className="flex items-center gap-2">
                    <span className="text-[11px] font-mono text-zinc-400">
                      {selectedText.color}
                    </span>
                    <label
                      className="relative w-7 h-7 rounded-md border border-zinc-700 overflow-hidden cursor-pointer"
                      style={{ backgroundColor: selectedText.color }}
                    >
                      <input
                        type="color"
                        value={selectedText.color}
                        onChange={(e) =>
                          pushText(
                            { ...selectedText, color: e.target.value },
                            false
                          )
                        }
                        onBlur={() => engineRef.current?.commit_text_edit()}
                        className="absolute inset-0 opacity-0 w-full h-full cursor-pointer"
                      />
                    </label>
                  </div>
                </div>
              </div>
            )}

            {/* Filter Presets (non-text layers) */}
            {!selectedText && (
              <div className="space-y-1.5">
                <div className="text-[11px] font-medium text-zinc-500">
                  Quick Presets
                </div>
                <div className="grid grid-cols-2 gap-1.5">
                  {FILTER_PRESETS.map((preset) => (
                    <button
                      key={preset.name}
                      type="button"
                      onClick={() => applyPreset(preset)}
                      className="px-2 py-1.5 rounded-lg bg-zinc-950/80 hover:bg-zinc-800 border border-zinc-800 text-[11px] text-zinc-300 text-left transition-colors"
                    >
                      {preset.name}
                    </button>
                  ))}
                </div>
              </div>
            )}

            {/* Adjustment Sliders */}
            <div className="space-y-3">
              {(selectedText
                ? SLIDER_SPECS.filter((s) => s.key === "opacity")
                : SLIDER_SPECS
              ).map((spec) => {
                const value = selectedAdjustments[spec.key];
                const isModified = Math.abs(value - spec.defaultValue) > 0.001;

                return (
                  <div key={spec.key} className="space-y-1">
                    <div className="flex items-center justify-between text-[11px]">
                      <button
                        type="button"
                        title="Double-click to reset"
                        onDoubleClick={() =>
                          pushAdjustments(
                            {
                              ...selectedAdjustments,
                              [spec.key]: spec.defaultValue,
                            },
                            true
                          )
                        }
                        className={`text-left transition-colors ${
                          isModified
                            ? "text-zinc-100 font-medium"
                            : "text-zinc-400"
                        }`}
                      >
                        {spec.label}
                      </button>
                      <span className="font-mono text-[10px] text-zinc-400">
                        {spec.format(value)}
                      </span>
                    </div>

                    <input
                      type="range"
                      min={spec.min}
                      max={spec.max}
                      step={spec.step}
                      value={value}
                      onChange={(e) =>
                        pushAdjustments(
                          {
                            ...selectedAdjustments,
                            [spec.key]: parseFloat(e.target.value),
                          },
                          false
                        )
                      }
                      onPointerUp={() =>
                        engineRef.current?.commit_selected_adjustments()
                      }
                      onKeyUp={() =>
                        engineRef.current?.commit_selected_adjustments()
                      }
                      onBlur={() =>
                        engineRef.current?.commit_selected_adjustments()
                      }
                      className="w-full h-1.5 rounded-lg appearance-none bg-zinc-800 accent-blue-500 cursor-pointer"
                    />
                  </div>
                );
              })}
            </div>
          </>
        )}
      </div>
    </aside>
  );
}

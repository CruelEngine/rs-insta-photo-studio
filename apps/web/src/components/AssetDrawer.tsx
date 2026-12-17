import { useRef, useState } from "react";
import {
  ArrowDown,
  ArrowUp,
  Eye,
  EyeOff,
  Frame,
  ImagePlus,
  LayoutTemplate,
  Lock,
  Trash2,
  Type,
  Unlock,
  Upload,
} from "lucide-react";
import { useEngine } from "../engine/EngineProvider";
import { TEXT_PRESETS } from "../engine/fonts";
import {
  originalBlobRegistry,
  uploadImageFileToEngine,
} from "../engine/imageLoader";
import { STARTER_TEMPLATES, StarterTemplate } from "../templates/starterTemplates";
import { useEditorStore } from "../store/useEditorStore";

export function AssetDrawer({
  variant = "sidebar",
}: {
  variant?: "sidebar" | "sheet";
} = {}) {
  const fileInputRef = useRef<HTMLInputElement | null>(null);
  const { engineRef } = useEngine();
  const ready = useEditorStore((s) => s.ready);
  const assets = useEditorStore((s) => s.assets);
  const layers = useEditorStore((s) => s.layers);
  const selectedId = useEditorStore((s) => s.selectedId);
  const registerAsset = useEditorStore((s) => s.registerAsset);
  const setMobileSheet = useEditorStore((s) => s.setMobileSheet);
  const [busy, setBusy] = useState(false);
  const [activeTab, setActiveTab] = useState<"media" | "templates">("media");

  const handleLoadTemplate = (template: StarterTemplate) => {
    const engine = engineRef.current;
    if (!engine) return;
    engine.load_template_json(JSON.stringify(template));
    if (variant === "sheet") setMobileSheet("none");
  };

  const handleFiles = async (files: FileList | null) => {
    const engine = engineRef.current;
    if (!engine || !files || files.length === 0) return;

    setBusy(true);
    try {
      for (const file of Array.from(files)) {
        if (!file.type.startsWith("image/")) continue;
        const asset = await uploadImageFileToEngine(engine, file);
        registerAsset(asset);
      }
    } finally {
      setBusy(false);
      if (fileInputRef.current) {
        fileInputRef.current.value = "";
      }
    }
  };

  const handleReuseAsset = async (hash: string, name: string) => {
    const engine = engineRef.current;
    const blob = originalBlobRegistry.get(hash);
    if (!engine || !blob) return;
    const file = new File([blob], name, { type: blob.type || "image/jpeg" });
    await uploadImageFileToEngine(engine, file);
  };

  return (
    <aside
      className={
        variant === "sidebar"
          ? "hidden md:flex w-64 shrink-0 border-r border-zinc-800 bg-zinc-900/80 flex-col overflow-hidden"
          : "flex w-full flex-1 min-h-0 flex-col overflow-hidden"
      }
    >
      <div className="p-2 border-b border-zinc-800 grid grid-cols-2 gap-1 bg-zinc-950/50">
        <button
          type="button"
          onClick={() => setActiveTab("media")}
          className={`flex items-center justify-center gap-1.5 rounded-md py-1.5 text-xs font-medium transition-colors ${
            activeTab === "media"
              ? "bg-zinc-800 text-zinc-100"
              : "text-zinc-400 hover:text-zinc-200"
          }`}
        >
          <ImagePlus className="w-3.5 h-3.5" />
          Media
        </button>
        <button
          type="button"
          onClick={() => setActiveTab("templates")}
          className={`flex items-center justify-center gap-1.5 rounded-md py-1.5 text-xs font-medium transition-colors ${
            activeTab === "templates"
              ? "bg-zinc-800 text-zinc-100"
              : "text-zinc-400 hover:text-zinc-200"
          }`}
        >
          <LayoutTemplate className="w-3.5 h-3.5" />
          Templates
        </button>
      </div>

      {activeTab === "templates" ? (
        <div className="flex-1 overflow-y-auto p-3 space-y-2.5 border-b border-zinc-800">
          <div className="text-[11px] font-semibold uppercase tracking-wider text-zinc-400">
            Starter Templates
          </div>

          {STARTER_TEMPLATES.map((tpl) => {
            const frameCount = tpl.layers.filter(
              (l) => l.type === "placeholder_frame"
            ).length;
            return (
              <button
                key={tpl.templateId}
                type="button"
                disabled={!ready}
                onClick={() => handleLoadTemplate(tpl)}
                className="w-full text-left rounded-xl border border-zinc-800 hover:border-blue-500/70 bg-zinc-950/70 hover:bg-zinc-900 p-2.5 space-y-2 transition-colors disabled:opacity-40"
              >
                <div className="flex items-center justify-between gap-2">
                  <span className="text-xs font-medium text-zinc-100 truncate">
                    {tpl.name}
                  </span>
                  <span
                    className="w-4 h-4 rounded border border-zinc-700 shrink-0"
                    style={{ backgroundColor: tpl.background.color }}
                  />
                </div>

                {/* Mini panoramic slide strip preview */}
                <div
                  className="h-10 rounded-md border border-zinc-800/90 p-1 flex gap-0.5 overflow-hidden"
                  style={{ backgroundColor: tpl.background.color }}
                >
                  {Array.from({ length: tpl.slideCount }).map((_, idx) => (
                    <div
                      key={idx}
                      className="flex-1 rounded-[2px] border border-dashed border-black/20 bg-black/5"
                    />
                  ))}
                </div>

                <p className="text-[11px] text-zinc-400 leading-snug">
                  {tpl.description}
                </p>

                <div className="flex items-center gap-1.5 text-[10px] text-zinc-500">
                  <span className="px-1.5 py-0.5 rounded bg-zinc-900 border border-zinc-800">
                    {tpl.slideCount} slides · {tpl.aspectRatio}
                  </span>
                  <span className="px-1.5 py-0.5 rounded bg-zinc-900 border border-zinc-800">
                    {frameCount} photo {frameCount === 1 ? "frame" : "frames"}
                  </span>
                </div>
              </button>
            );
          })}
        </div>
      ) : (
        <>
          <div className="p-3 border-b border-zinc-800 space-y-2">
            <div className="text-[11px] font-semibold uppercase tracking-wider text-zinc-400">
              Media &amp; Frames
            </div>

            <input
              ref={fileInputRef}
              type="file"
              accept="image/*"
              multiple
              className="hidden"
              onChange={(e) => handleFiles(e.target.files)}
            />

            <button
              type="button"
              disabled={!ready || busy}
              onClick={() => fileInputRef.current?.click()}
              className="w-full flex items-center justify-center gap-2 rounded-lg bg-blue-600 hover:bg-blue-500 disabled:opacity-40 text-white text-xs font-medium py-2 px-3 transition-colors"
            >
              <Upload className="w-3.5 h-3.5" />
              {busy ? "Processing..." : "Upload Photos"}
            </button>

            <button
              type="button"
              disabled={!ready}
              onClick={() => engineRef.current?.add_placeholder_frame()}
              className="w-full flex items-center justify-center gap-2 rounded-lg bg-zinc-800 hover:bg-zinc-700 disabled:opacity-40 text-zinc-200 text-xs font-medium py-2 px-3 transition-colors"
            >
              <Frame className="w-3.5 h-3.5" />
              Add Photo Frame
            </button>

            <div className="space-y-1.5 pt-1">
              <button
                type="button"
                disabled={!ready}
                onClick={() =>
                  engineRef.current?.add_text_layer(
                    TEXT_PRESETS[0].content,
                    TEXT_PRESETS[0].fontFamily,
                    TEXT_PRESETS[0].fontSize,
                    TEXT_PRESETS[0].color
                  )
                }
                className="w-full flex items-center justify-center gap-2 rounded-lg bg-zinc-800 hover:bg-zinc-700 disabled:opacity-40 text-zinc-200 text-xs font-medium py-2 px-3 transition-colors"
              >
                <Type className="w-3.5 h-3.5" />
                Add Text
              </button>

              <div className="grid grid-cols-3 gap-1">
                {TEXT_PRESETS.map((preset) => (
                  <button
                    key={preset.label}
                    type="button"
                    disabled={!ready}
                    onClick={() =>
                      engineRef.current?.add_text_layer(
                        preset.content,
                        preset.fontFamily,
                        preset.fontSize,
                        preset.color
                      )
                    }
                    className="rounded-md bg-zinc-950/80 hover:bg-zinc-800 border border-zinc-800 py-1 px-1.5 text-[10px] text-zinc-300 truncate disabled:opacity-40 transition-colors"
                  >
                    {preset.label}
                  </button>
                ))}
              </div>
            </div>
          </div>

          {/* Uploaded media thumbnails */}
          <div className="flex-1 overflow-y-auto p-3 min-h-[120px] border-b border-zinc-800">
            <div className="text-[11px] font-medium text-zinc-500 mb-2">
              Library ({assets.length})
            </div>

            {assets.length === 0 ? (
              <div className="rounded-xl border border-dashed border-zinc-800 p-4 text-center text-xs text-zinc-500 space-y-1.5">
                <ImagePlus className="w-5 h-5 mx-auto text-zinc-600" />
                <p>Upload photos or drag &amp; drop files onto any slide.</p>
              </div>
            ) : (
              <div className="grid grid-cols-2 gap-2">
                {assets.map((asset) => (
                  <button
                    key={asset.hash}
                    type="button"
                    title={`Place ${asset.name} (${asset.naturalWidth}×${asset.naturalHeight})`}
                    onClick={() => handleReuseAsset(asset.hash, asset.name)}
                    className="group relative aspect-square rounded-lg overflow-hidden border border-zinc-800 hover:border-blue-500 bg-zinc-950 transition-colors"
                  >
                    <img
                      src={asset.previewUrl}
                      alt={asset.name}
                      className="w-full h-full object-cover group-hover:scale-105 transition-transform"
                    />
                    <span className="absolute bottom-1 right-1 rounded bg-black/70 px-1 py-0.5 text-[9px] text-zinc-300">
                      {asset.naturalWidth}×{asset.naturalHeight}
                    </span>
                  </button>
                ))}
              </div>
            )}
          </div>
        </>
      )}

      {/* Z-Order Layers Panel */}
      <div className="h-56 shrink-0 flex flex-col overflow-hidden bg-zinc-950/40">
        <div className="px-3 py-2 border-b border-zinc-800/80 flex items-center justify-between">
          <span className="text-[11px] font-semibold uppercase tracking-wider text-zinc-400">
            Layers ({layers.length})
          </span>
        </div>

        <div className="flex-1 overflow-y-auto p-2 space-y-1">
          {layers.length === 0 ? (
            <p className="text-[11px] text-zinc-600 text-center py-4">
              No layers yet
            </p>
          ) : (
            layers.map((layer, idx) => {
              const isSelected = selectedId === layer.id;
              return (
                <div
                  key={layer.id}
                  onClick={() => engineRef.current?.select_layer(layer.id)}
                  className={`flex items-center gap-1.5 px-2 py-1.5 rounded-lg text-xs cursor-pointer transition-colors ${
                    isSelected
                      ? "bg-blue-600/20 border border-blue-500/50 text-zinc-100"
                      : "hover:bg-zinc-800/70 border border-transparent text-zinc-300"
                  }`}
                >
                  <span className="flex-1 truncate text-[11px]">
                    {layer.name}
                  </span>

                  <button
                    type="button"
                    title="Bring Forward"
                    disabled={idx === 0}
                    onClick={(e) => {
                      e.stopPropagation();
                      engineRef.current?.bring_forward(layer.id);
                    }}
                    className="p-0.5 rounded hover:bg-zinc-700 disabled:opacity-25 text-zinc-400"
                  >
                    <ArrowUp className="w-3 h-3" />
                  </button>
                  <button
                    type="button"
                    title="Send Backward"
                    disabled={idx === layers.length - 1}
                    onClick={(e) => {
                      e.stopPropagation();
                      engineRef.current?.send_backward(layer.id);
                    }}
                    className="p-0.5 rounded hover:bg-zinc-700 disabled:opacity-25 text-zinc-400"
                  >
                    <ArrowDown className="w-3 h-3" />
                  </button>
                  <button
                    type="button"
                    title={layer.visible ? "Hide layer" : "Show layer"}
                    onClick={(e) => {
                      e.stopPropagation();
                      engineRef.current?.toggle_layer_visible(layer.id);
                    }}
                    className="p-0.5 rounded hover:bg-zinc-700 text-zinc-400"
                  >
                    {layer.visible ? (
                      <Eye className="w-3 h-3" />
                    ) : (
                      <EyeOff className="w-3 h-3 text-zinc-600" />
                    )}
                  </button>
                  <button
                    type="button"
                    title={layer.locked ? "Unlock layer" : "Lock layer"}
                    onClick={(e) => {
                      e.stopPropagation();
                      engineRef.current?.toggle_layer_locked(layer.id);
                    }}
                    className="p-0.5 rounded hover:bg-zinc-700 text-zinc-400"
                  >
                    {layer.locked ? (
                      <Lock className="w-3 h-3 text-amber-400" />
                    ) : (
                      <Unlock className="w-3 h-3" />
                    )}
                  </button>
                  <button
                    type="button"
                    title="Delete layer"
                    onClick={(e) => {
                      e.stopPropagation();
                      engineRef.current?.delete_layer(layer.id);
                    }}
                    className="p-0.5 rounded hover:bg-red-900/60 text-zinc-500 hover:text-red-300"
                  >
                    <Trash2 className="w-3 h-3" />
                  </button>
                </div>
              );
            })
          )}
        </div>
      </div>
    </aside>
  );
}

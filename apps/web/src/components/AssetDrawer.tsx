import { useRef, useState } from "react";
import { Frame, ImagePlus, Upload } from "lucide-react";
import { useEngine } from "../engine/EngineProvider";
import {
  originalBlobRegistry,
  uploadImageFileToEngine,
} from "../engine/imageLoader";
import { useEditorStore } from "../store/useEditorStore";

export function AssetDrawer() {
  const fileInputRef = useRef<HTMLInputElement | null>(null);
  const { engineRef } = useEngine();
  const ready = useEditorStore((s) => s.ready);
  const assets = useEditorStore((s) => s.assets);
  const registerAsset = useEditorStore((s) => s.registerAsset);
  const [busy, setBusy] = useState(false);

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
    <aside className="w-60 shrink-0 border-r border-zinc-800 bg-zinc-900/80 flex flex-col overflow-hidden">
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
      </div>

      <div className="flex-1 overflow-y-auto p-3">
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
    </aside>
  );
}

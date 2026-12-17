import { useEffect, useRef, useState } from "react";
import {
  Check,
  Download,
  FileArchive,
  Maximize2,
  Minus,
  Plus,
  Redo2,
  Share2,
  Undo2,
  ZoomIn,
  ZoomOut,
} from "lucide-react";
import { useEngine } from "../engine/EngineProvider";
import {
  ExportProgress,
  exportSlidesAsZip,
  isWebShareFilesSupported,
  shareOrDownloadSlides,
  SlideExportFormat,
} from "../engine/exportSlides";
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
  const ready = useEditorStore((s) => s.ready);
  const textLayers = useEditorStore((s) => s.textLayers);
  const assets = useEditorStore((s) => s.assets);

  const [exportOpen, setExportOpen] = useState(false);
  const [exportFormat, setExportFormat] = useState<SlideExportFormat>("jpeg");
  const [exportScale, setExportScale] = useState<1 | 2>(1);
  const [exportBusy, setExportBusy] = useState(false);
  const [exportStatus, setExportStatus] = useState<string | null>(null);
  const popoverRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    if (!exportOpen) return;
    const onPointerDown = (e: PointerEvent) => {
      if (
        popoverRef.current &&
        !popoverRef.current.contains(e.target as Node)
      ) {
        setExportOpen(false);
      }
    };
    window.addEventListener("pointerdown", onPointerDown);
    return () => window.removeEventListener("pointerdown", onPointerDown);
  }, [exportOpen]);

  const formatProgress = (p: ExportProgress) => {
    switch (p.stage) {
      case "text":
        return "Rasterizing typography...";
      case "textures":
        return `Decoding original photo ${p.current}/${p.total}...`;
      case "rendering":
        return `Slicing slide ${p.current}/${p.total}...`;
      case "packing":
        return "Building .zip archive...";
    }
  };

  const handleZipExport = async () => {
    const engine = engineRef.current;
    if (!engine || exportBusy) return;
    setExportBusy(true);
    setExportStatus("Starting export...");
    try {
      await exportSlidesAsZip(
        engine,
        {
          format: exportFormat,
          scale: exportScale,
          quality: 92,
          slideCount,
          textLayers,
          assets,
        },
        (p) => setExportStatus(formatProgress(p))
      );
      setExportStatus("ZIP downloaded");
    } catch (err) {
      setExportStatus(err instanceof Error ? err.message : "Export failed");
    } finally {
      setExportBusy(false);
    }
  };

  const handleShareExport = async () => {
    const engine = engineRef.current;
    if (!engine || exportBusy) return;
    setExportBusy(true);
    setExportStatus("Preparing slides...");
    try {
      const outcome = await shareOrDownloadSlides(
        engine,
        {
          format: exportFormat,
          scale: exportScale,
          quality: 92,
          slideCount,
          textLayers,
          assets,
        },
        (p) => setExportStatus(formatProgress(p))
      );
      setExportStatus(
        outcome === "shared"
          ? "Shared!"
          : outcome === "downloaded"
          ? "Slides downloaded"
          : null
      );
    } catch (err) {
      setExportStatus(err instanceof Error ? err.message : "Share failed");
    } finally {
      setExportBusy(false);
    }
  };

  const webShareSupported = isWebShareFilesSupported();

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

      {/* Zoom & Export controls */}
      <div className="flex items-center gap-2">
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

        <div className="relative" ref={popoverRef}>
          <button
            type="button"
            disabled={!ready}
            onClick={() => {
              setExportStatus(null);
              setExportOpen((v) => !v);
            }}
            className="flex items-center gap-1.5 rounded-lg bg-blue-600 hover:bg-blue-500 disabled:opacity-40 text-white text-xs font-medium px-3 py-1.5 transition-colors"
          >
            <Download className="w-3.5 h-3.5" />
            Export
          </button>

          {exportOpen && (
            <div className="absolute right-0 mt-2 w-72 rounded-xl border border-zinc-800 bg-zinc-900 shadow-2xl p-3.5 space-y-3 z-50">
              <div className="flex items-center justify-between">
                <span className="text-xs font-semibold text-zinc-100">
                  Export Carousel ({slideCount}{" "}
                  {slideCount === 1 ? "slide" : "slides"})
                </span>
                <span className="text-[11px] text-zinc-500">{aspectRatio}</span>
              </div>

              {/* Format selector */}
              <div className="space-y-1">
                <div className="text-[11px] text-zinc-400">Image Format</div>
                <div className="grid grid-cols-2 gap-1 bg-zinc-950 border border-zinc-800 rounded-lg p-0.5">
                  <button
                    type="button"
                    disabled={exportBusy}
                    onClick={() => setExportFormat("jpeg")}
                    className={`py-1.5 text-xs rounded-md transition-colors ${
                      exportFormat === "jpeg"
                        ? "bg-blue-600 text-white font-medium"
                        : "text-zinc-400 hover:text-zinc-200"
                    }`}
                  >
                    JPEG (92%)
                  </button>
                  <button
                    type="button"
                    disabled={exportBusy}
                    onClick={() => setExportFormat("png")}
                    className={`py-1.5 text-xs rounded-md transition-colors ${
                      exportFormat === "png"
                        ? "bg-blue-600 text-white font-medium"
                        : "text-zinc-400 hover:text-zinc-200"
                    }`}
                  >
                    PNG (Lossless)
                  </button>
                </div>
              </div>

              {/* Resolution scale */}
              <div className="space-y-1">
                <div className="text-[11px] text-zinc-400">Resolution</div>
                <div className="grid grid-cols-2 gap-1 bg-zinc-950 border border-zinc-800 rounded-lg p-0.5">
                  <button
                    type="button"
                    disabled={exportBusy}
                    onClick={() => setExportScale(1)}
                    className={`py-1.5 text-xs rounded-md transition-colors ${
                      exportScale === 1
                        ? "bg-zinc-800 text-zinc-100 font-medium"
                        : "text-zinc-400 hover:text-zinc-200"
                    }`}
                  >
                    1× Standard
                  </button>
                  <button
                    type="button"
                    disabled={exportBusy}
                    onClick={() => setExportScale(2)}
                    className={`py-1.5 text-xs rounded-md transition-colors ${
                      exportScale === 2
                        ? "bg-zinc-800 text-zinc-100 font-medium"
                        : "text-zinc-400 hover:text-zinc-200"
                    }`}
                  >
                    2× Ultra HD
                  </button>
                </div>
              </div>

              {/* Export action buttons */}
              <div className="space-y-1.5 pt-1">
                <button
                  type="button"
                  disabled={exportBusy}
                  onClick={handleZipExport}
                  className="w-full flex items-center justify-center gap-2 rounded-lg bg-blue-600 hover:bg-blue-500 disabled:opacity-40 text-white text-xs font-medium py-2 px-3 transition-colors"
                >
                  <FileArchive className="w-3.5 h-3.5" />
                  {exportBusy ? "Exporting..." : "Download .ZIP Archive"}
                </button>

                <button
                  type="button"
                  disabled={exportBusy}
                  onClick={handleShareExport}
                  className="w-full flex items-center justify-center gap-2 rounded-lg bg-zinc-800 hover:bg-zinc-700 disabled:opacity-40 text-zinc-200 text-xs font-medium py-2 px-3 transition-colors"
                >
                  <Share2 className="w-3.5 h-3.5" />
                  {webShareSupported
                    ? "Share Slides (OS Share Sheet)"
                    : "Download Individual Frames"}
                </button>
              </div>

              {exportStatus && (
                <div className="text-[11px] text-center text-zinc-400 bg-zinc-950/80 border border-zinc-800 rounded-lg py-1.5 px-2">
                  {exportStatus}
                </div>
              )}
            </div>
          )}
        </div>
      </div>
    </header>
  );
}

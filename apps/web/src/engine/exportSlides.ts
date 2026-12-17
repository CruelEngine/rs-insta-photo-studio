import {
  CanvasEngine,
  EncodedSlideResult,
  ExportZipBuilder,
} from "../wasm-pkg/engine_wasm";
import type { TextLayerState } from "../store/useEditorStore";
import {
  decodeImageProxy,
  MAX_PROXY_EDGE,
  originalBlobRegistry,
  UploadedAssetInfo,
} from "./imageLoader";
import { rasterizeAllTextLayersForExport } from "./textRasterizer";

export type SlideExportFormat = "jpeg" | "png";

export interface SlideExportOptions {
  format: SlideExportFormat;
  scale: 1 | 2;
  quality?: number;
  slideCount: number;
  textLayers: TextLayerState[];
  assets: UploadedAssetInfo[];
}

export interface ExportProgress {
  stage: "text" | "textures" | "rendering" | "packing";
  current: number;
  total: number;
}

export function isWebShareFilesSupported(): boolean {
  if (typeof navigator === "undefined") return false;
  if (typeof navigator.share !== "function" || typeof navigator.canShare !== "function") {
    return false;
  }
  try {
    const probe = new File([new Uint8Array([0])], "probe.jpg", {
      type: "image/jpeg",
    });
    return navigator.canShare({ files: [probe] });
  } catch {
    return false;
  }
}

export function triggerBlobDownload(blob: Blob, filename: string): void {
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = filename;
  document.body.appendChild(a);
  a.click();
  a.remove();
  window.setTimeout(() => URL.revokeObjectURL(url), 1000);
}

export async function prepareHighResScene(
  engine: CanvasEngine,
  options: Pick<SlideExportOptions, "scale" | "textLayers" | "assets">,
  onProgress?: (p: ExportProgress) => void
): Promise<void> {
  if (options.textLayers.some((t) => t.visible)) {
    onProgress?.({ stage: "text", current: 0, total: 1 });
    await rasterizeAllTextLayersForExport(engine, options.textLayers, options.scale);
  }

  const refs = (engine.referenced_texture_hashes() as string[]) ?? [];
  const assetByHash = new Map(options.assets.map((a) => [a.hash, a]));
  const maxDim = Math.min(4096, Math.max(MAX_PROXY_EDGE, engine.max_texture_dimension()));

  const hiResHashes = refs.filter((hash) => {
    if (!originalBlobRegistry.has(hash)) return false;
    const info = assetByHash.get(hash);
    return !info || info.naturalWidth > MAX_PROXY_EDGE || info.naturalHeight > MAX_PROXY_EDGE;
  });

  for (let i = 0; i < hiResHashes.length; i++) {
    const hash = hiResHashes[i];
    const blob = originalBlobRegistry.get(hash);
    if (!blob) continue;
    onProgress?.({ stage: "textures", current: i + 1, total: hiResHashes.length });
    const decoded = await decodeImageProxy(blob, maxDim);
    if (decoded.proxyWidth > MAX_PROXY_EDGE || decoded.proxyHeight > MAX_PROXY_EDGE) {
      engine.upload_export_override_rgba(
        hash,
        decoded.rgba,
        decoded.proxyWidth,
        decoded.proxyHeight
      );
    }
  }
}

async function renderSlidesSequentially(
  engine: CanvasEngine,
  options: SlideExportOptions,
  onProgress?: (p: ExportProgress) => void
): Promise<EncodedSlideResult[]> {
  const quality = options.quality ?? 92;
  const results: EncodedSlideResult[] = [];
  for (let i = 0; i < options.slideCount; i++) {
    onProgress?.({
      stage: "rendering",
      current: i + 1,
      total: options.slideCount,
    });
    const handle = engine.render_slide_for_export(
      i,
      options.format,
      options.scale,
      quality
    );
    const encoded = await handle.finish();
    results.push(encoded);
  }
  return results;
}

/**
 * Renders every slide sequentially at full export resolution, packages them into
 * `01.jpg`, `02.jpg`, ... (or `.png`) inside a `.zip` archive, and downloads it.
 */
export async function exportSlidesAsZip(
  engine: CanvasEngine,
  options: SlideExportOptions,
  onProgress?: (p: ExportProgress) => void
): Promise<void> {
  const results: EncodedSlideResult[] = [];
  try {
    await prepareHighResScene(engine, options, onProgress);
    const rendered = await renderSlidesSequentially(engine, options, onProgress);
    results.push(...rendered);

    onProgress?.({ stage: "packing", current: 1, total: 1 });
    const zipBuilder = new ExportZipBuilder();
    for (const slide of results) {
      zipBuilder.add_slide(slide);
    }
    const zipBytes = zipBuilder.finish();
    const blob = new Blob([new Uint8Array(zipBytes)], {
      type: "application/zip",
    });
    const extLabel = options.format === "png" ? "png" : "jpg";
    triggerBlobDownload(
      blob,
      `scrl-carousel-${options.slideCount}slides-${options.scale}x-${extLabel}.zip`
    );
  } finally {
    for (const slide of results) {
      slide.free();
    }
    engine.clear_export_overrides();
  }
}

/**
 * Exports slides as individual `File` objects and invokes the OS/browser
 * Web Share sheet (`navigator.share`) when supported, or downloads each frame.
 */
export async function shareOrDownloadSlides(
  engine: CanvasEngine,
  options: SlideExportOptions,
  onProgress?: (p: ExportProgress) => void
): Promise<"shared" | "downloaded" | "cancelled"> {
  const results: EncodedSlideResult[] = [];
  try {
    await prepareHighResScene(engine, options, onProgress);
    const rendered = await renderSlidesSequentially(engine, options, onProgress);
    results.push(...rendered);

    const files = results.map(
      (slide) =>
        new File([new Uint8Array(slide.bytes())], slide.filename(), {
          type: slide.mime_type(),
        })
    );

    if (
      typeof navigator !== "undefined" &&
      typeof navigator.share === "function" &&
      typeof navigator.canShare === "function" &&
      navigator.canShare({ files })
    ) {
      try {
        await navigator.share({
          files,
          title: `SCRL Carousel (${files.length} slides)`,
        });
        return "shared";
      } catch (err) {
        if (err instanceof DOMException && err.name === "AbortError") {
          return "cancelled";
        }
        throw err;
      }
    }

    for (const file of files) {
      triggerBlobDownload(file, file.name);
    }
    return "downloaded";
  } finally {
    for (const slide of results) {
      slide.free();
    }
    engine.clear_export_overrides();
  }
}

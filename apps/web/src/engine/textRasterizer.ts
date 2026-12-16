import type { CanvasEngine } from "../wasm-pkg/engine_wasm";
import type { TextLayerState } from "../store/useEditorStore";
import { ensureFontsReady } from "./fonts";

export interface RasterizableTextLayer {
  content: string;
  fontFamily: string;
  fontSize: number;
  color: string;
  width: number;
  height: number;
}

export interface RasterizedTextResult {
  rgba: Uint8Array;
  width: number;
  height: number;
}

const TEXT_BOX_PADDING_PX = 8;
const TEXT_LINE_HEIGHT_RATIO = 1.2;

function createSurface(width: number, height: number): {
  ctx: OffscreenCanvasRenderingContext2D | CanvasRenderingContext2D;
} {
  if (typeof OffscreenCanvas !== "undefined") {
    const canvas = new OffscreenCanvas(width, height);
    const ctx = canvas.getContext("2d");
    if (ctx) return { ctx };
  }
  const fallback = document.createElement("canvas");
  fallback.width = width;
  fallback.height = height;
  const ctx = fallback.getContext("2d");
  if (!ctx) {
    throw new Error("2D canvas context unavailable for text rasterization");
  }
  return { ctx };
}

function wrapParagraph(
  ctx: OffscreenCanvasRenderingContext2D | CanvasRenderingContext2D,
  paragraph: string,
  maxWidth: number
): string[] {
  if (paragraph.length === 0) return [""];

  const words = paragraph.split(/\s+/);
  const lines: string[] = [];
  let current = "";

  for (const word of words) {
    const candidate = current ? `${current} ${word}` : word;
    if (ctx.measureText(candidate).width <= maxWidth || !current) {
      current = candidate;
    } else {
      lines.push(current);
      current = word;
    }
  }
  if (current) {
    lines.push(current);
  }
  return lines;
}

/**
 * Rasterizes a single DOM text layer to premultiplied/straight RGBA bytes
 * using OffscreenCanvas so WebGPU export renders match DOM typography.
 */
export async function rasterizeTextToRgba(
  layer: RasterizableTextLayer,
  scaleFactor = 1
): Promise<RasterizedTextResult> {
  const scale = Math.max(1, scaleFactor);
  const logicalW = Math.max(24, Math.ceil(layer.width));
  const logicalH = Math.max(24, Math.ceil(layer.height));
  const pixelW = Math.max(1, Math.round(logicalW * scale));
  const pixelH = Math.max(1, Math.round(logicalH * scale));

  await ensureFontsReady([{ family: layer.fontFamily, size: layer.fontSize }]);

  const { ctx } = createSurface(pixelW, pixelH);
  ctx.clearRect(0, 0, pixelW, pixelH);
  ctx.scale(scale, scale);

  const fontSpec = `${layer.fontSize}px "${layer.fontFamily}", sans-serif`;
  ctx.font = fontSpec;
  ctx.fillStyle = layer.color;
  ctx.textAlign = "center";
  ctx.textBaseline = "top";

  const maxLineW = Math.max(8, logicalW - TEXT_BOX_PADDING_PX * 2);
  const lines = layer.content
    .split("\n")
    .flatMap((para) => wrapParagraph(ctx, para, maxLineW));

  const lineHeight = layer.fontSize * TEXT_LINE_HEIGHT_RATIO;
  const totalTextH = lines.length * lineHeight;
  const startY = Math.max(
    TEXT_BOX_PADDING_PX,
    (logicalH - totalTextH) * 0.5
  );
  const centerX = logicalW * 0.5;

  for (let i = 0; i < lines.length; i++) {
    const y = startY + i * lineHeight;
    if (y > logicalH) break;
    ctx.fillText(lines[i], centerX, y);
  }

  const imageData = ctx.getImageData(0, 0, pixelW, pixelH);
  return {
    rgba: new Uint8Array(
      imageData.data.buffer,
      imageData.data.byteOffset,
      imageData.data.byteLength
    ),
    width: pixelW,
    height: pixelH,
  };
}

/**
 * Rasterizes all visible text layers in `textLayers` and uploads their textures
 * into `CanvasEngine` ahead of offscreen export.
 */
export async function rasterizeAllTextLayersForExport(
  engine: CanvasEngine,
  textLayers: TextLayerState[],
  scaleFactor = 1
): Promise<number> {
  const visible = textLayers.filter((l) => l.visible);
  if (visible.length === 0) return 0;

  await ensureFontsReady(
    visible.map((l) => ({ family: l.fontFamily, size: l.fontSize }))
  );

  let count = 0;
  for (const layer of visible) {
    const { rgba, width, height } = await rasterizeTextToRgba(layer, scaleFactor);
    engine.set_text_raster_rgba(layer.id, rgba, width, height);
    count += 1;
  }
  return count;
}

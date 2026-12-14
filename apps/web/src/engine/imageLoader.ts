import type { CanvasEngine } from "../wasm-pkg/engine_wasm";

export const MAX_PROXY_EDGE = 2048;

export interface DecodedProxy {
  rgba: Uint8Array;
  proxyWidth: number;
  proxyHeight: number;
  naturalWidth: number;
  naturalHeight: number;
}

/** Retains original compressed File/Blob references in memory for full-res export without bloating VRAM. */
export const originalBlobRegistry = new Map<string, Blob>();

/**
 * Decodes an image File/Blob natively via `createImageBitmap`, downsamples to at most
 * `maxEdge` pixels on the longest edge, extracts RGBA bytes, and immediately frees the bitmap.
 */
export async function decodeImageProxy(
  file: Blob,
  maxEdge = MAX_PROXY_EDGE
): Promise<DecodedProxy> {
  const bitmap = await createImageBitmap(file);
  try {
    const naturalWidth = bitmap.width;
    const naturalHeight = bitmap.height;
    const longest = Math.max(naturalWidth, naturalHeight);
    const scale = longest > maxEdge ? maxEdge / longest : 1;
    const proxyWidth = Math.max(1, Math.round(naturalWidth * scale));
    const proxyHeight = Math.max(1, Math.round(naturalHeight * scale));

    let imageData: ImageData;
    if (typeof OffscreenCanvas !== "undefined") {
      const canvas = new OffscreenCanvas(proxyWidth, proxyHeight);
      const ctx = canvas.getContext("2d");
      if (!ctx) throw new Error("Failed to acquire 2D OffscreenCanvas context");
      ctx.drawImage(bitmap, 0, 0, proxyWidth, proxyHeight);
      imageData = ctx.getImageData(0, 0, proxyWidth, proxyHeight);
    } else {
      const canvas = document.createElement("canvas");
      canvas.width = proxyWidth;
      canvas.height = proxyHeight;
      const ctx = canvas.getContext("2d");
      if (!ctx) throw new Error("Failed to acquire 2D canvas context");
      ctx.drawImage(bitmap, 0, 0, proxyWidth, proxyHeight);
      imageData = ctx.getImageData(0, 0, proxyWidth, proxyHeight);
    }

    return {
      rgba: new Uint8Array(
        imageData.data.buffer,
        imageData.data.byteOffset,
        imageData.data.byteLength
      ),
      proxyWidth,
      proxyHeight,
      naturalWidth,
      naturalHeight,
    };
  } finally {
    bitmap.close();
  }
}

export interface UploadedAssetInfo {
  hash: string;
  name: string;
  previewUrl: string;
  naturalWidth: number;
  naturalHeight: number;
}

export async function uploadImageFileToEngine(
  engine: CanvasEngine,
  file: File,
  dropScreenX?: number,
  dropScreenY?: number
): Promise<UploadedAssetInfo> {
  const proxy = await decodeImageProxy(file);
  const hash = engine.add_image_rgba(
    file.name,
    proxy.rgba,
    proxy.proxyWidth,
    proxy.proxyHeight,
    proxy.naturalWidth,
    proxy.naturalHeight,
    dropScreenX,
    dropScreenY
  );

  if (!originalBlobRegistry.has(hash)) {
    originalBlobRegistry.set(hash, file);
  }

  return {
    hash,
    name: file.name,
    previewUrl: URL.createObjectURL(file),
    naturalWidth: proxy.naturalWidth,
    naturalHeight: proxy.naturalHeight,
  };
}

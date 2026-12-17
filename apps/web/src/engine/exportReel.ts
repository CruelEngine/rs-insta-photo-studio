import { ArrayBufferTarget, Muxer } from "mp4-muxer";
import type { CanvasEngine, VideoExportSession } from "../wasm-pkg/engine_wasm";
import type { AspectRatioLabel, TextLayerState } from "../store/useEditorStore";
import type { UploadedAssetInfo } from "./imageLoader";
import { prepareHighResScene, triggerBlobDownload } from "./exportSlides";

export type ReelResolution = "720p" | "1080p";

export interface ReelExportOptions {
  aspectRatio: AspectRatioLabel;
  durationSecs: number;
  fps: 30 | 60;
  resolution: ReelResolution;
  textLayers: TextLayerState[];
  assets: UploadedAssetInfo[];
}

export interface ReelExportProgress {
  stage: "preparing" | "encoding" | "muxing";
  currentFrame: number;
  totalFrames: number;
}

const CODEC_CANDIDATES = [
  "avc1.64002a", // H.264 High Level 4.2 (supports up to 1080x1920 @ 60fps)
  "avc1.4d002a", // H.264 Main Level 4.2
  "avc1.42002a", // H.264 Baseline Level 4.2
  "avc1.42001f", // H.264 Baseline Level 3.1 fallback
];

export function isWebCodecsSupported(): boolean {
  return typeof VideoEncoder !== "undefined" && typeof VideoFrame !== "undefined";
}

export function computeReelDimensions(
  aspectRatio: AspectRatioLabel,
  resolution: ReelResolution
): { width: number; height: number } {
  const baseWidth = resolution === "720p" ? 720 : 1080;
  const ratioHeight =
    aspectRatio === "1:1"
      ? baseWidth
      : aspectRatio === "9:16"
      ? Math.round((baseWidth * 16) / 9)
      : Math.round((baseWidth * 5) / 4);
  return {
    width: baseWidth & ~1,
    height: ratioHeight & ~1,
  };
}

async function selectSupportedEncoderConfig(
  width: number,
  height: number,
  fps: number
): Promise<VideoEncoderConfig> {
  const bitrate = width >= 1080 ? 8_000_000 : 5_000_000;
  for (const codec of CODEC_CANDIDATES) {
    const config: VideoEncoderConfig = {
      codec,
      width,
      height,
      bitrate,
      framerate: fps,
      hardwareAcceleration: "no-preference",
    };
    const support = await VideoEncoder.isConfigSupported(config);
    if (support.supported && support.config) {
      return support.config;
    }
  }
  throw new Error(
    `No supported H.264 WebCodecs profile for ${width}x${height} @ ${fps}fps`
  );
}

function waitForEncoderDrain(encoder: VideoEncoder, maxQueue = 8): Promise<void> {
  if (encoder.encodeQueueSize <= maxQueue) {
    return Promise.resolve();
  }
  return new Promise((resolve) => {
    const check = () => {
      if (encoder.encodeQueueSize <= maxQueue || encoder.state === "closed") {
        resolve();
      } else {
        window.setTimeout(check, 4);
      }
    };
    check();
  });
}

/**
 * Renders a smooth cubic-eased panoramic camera pan across all slides into
 * WebCodecs `VideoEncoder` and muxes the H.264 stream into an `.mp4` file.
 */
export async function exportPanoramaMp4Reel(
  engine: CanvasEngine,
  options: ReelExportOptions,
  onProgress?: (progress: ReelExportProgress) => void,
  signal?: AbortSignal
): Promise<void> {
  if (!isWebCodecsSupported()) {
    throw new Error(
      "WebCodecs VideoEncoder is not available in this browser."
    );
  }

  const durationSecs = Math.min(15, Math.max(5, options.durationSecs));
  const totalFrames = Math.max(2, Math.round(durationSecs * options.fps));
  const { width: targetW, height: targetH } = computeReelDimensions(
    options.aspectRatio,
    options.resolution
  );

  let session: VideoExportSession | null = null;
  let encoder: VideoEncoder | null = null;

  try {
    onProgress?.({
      stage: "preparing",
      currentFrame: 0,
      totalFrames,
    });

    await prepareHighResScene(engine, {
      scale: 1,
      textLayers: options.textLayers,
      assets: options.assets,
    });

    if (signal?.aborted) {
      throw new DOMException("Export cancelled", "AbortError");
    }

    session = engine.create_video_export_session(targetW, targetH);
    const width = session.width();
    const height = session.height();
    const encoderConfig = await selectSupportedEncoderConfig(
      width,
      height,
      options.fps
    );

    const muxerTarget = new ArrayBufferTarget();
    const muxer = new Muxer({
      target: muxerTarget,
      video: {
        codec: "avc",
        width,
        height,
      },
      fastStart: "in-memory",
    });

    let encoderError: Error | null = null;
    encoder = new VideoEncoder({
      output: (chunk, meta) => {
        muxer.addVideoChunk(chunk, meta);
      },
      error: (err) => {
        encoderError = err instanceof Error ? err : new Error(String(err));
      },
    });
    encoder.configure(encoderConfig);

    const frameDurationUs = Math.round(1_000_000 / options.fps);
    const keyFrameInterval = options.fps * 2;

    for (let i = 0; i < totalFrames; i++) {
      if (signal?.aborted) {
        throw new DOMException("Export cancelled", "AbortError");
      }
      if (encoderError) {
        throw encoderError;
      }

      const progressT = totalFrames > 1 ? i / (totalFrames - 1) : 0;
      engine.render_video_pan_frame(session, progressT);
      const rgba = await session.read_rgba_frame();

      const timestampUs = Math.round((i * 1_000_000) / options.fps);
      const frame = new VideoFrame(rgba, {
        format: "RGBA",
        codedWidth: width,
        codedHeight: height,
        timestamp: timestampUs,
        duration: frameDurationUs,
      });

      try {
        encoder.encode(frame, { keyFrame: i % keyFrameInterval === 0 });
      } finally {
        frame.close();
      }

      onProgress?.({
        stage: "encoding",
        currentFrame: i + 1,
        totalFrames,
      });

      if (encoder.encodeQueueSize > 8) {
        await waitForEncoderDrain(encoder, 6);
      }
    }

    onProgress?.({
      stage: "muxing",
      currentFrame: totalFrames,
      totalFrames,
    });

    await encoder.flush();
    if (encoderError) {
      throw encoderError;
    }
    encoder.close();
    encoder = null;

    muxer.finalize();
    const mp4Blob = new Blob([muxerTarget.buffer], { type: "video/mp4" });
    triggerBlobDownload(
      mp4Blob,
      `scrl-panorama-reel-${durationSecs}s-${options.fps}fps.mp4`
    );
  } finally {
    if (encoder && encoder.state !== "closed") {
      try {
        encoder.close();
      } catch {
        // Ignore close errors during abort cleanup
      }
    }
    if (session) {
      session.free();
    }
    engine.clear_export_overrides();
  }
}

import { create } from "zustand";
import type { UploadedAssetInfo } from "../engine/imageLoader";

export type AspectRatioLabel = "4:5" | "1:1" | "9:16";

export interface UiSnapshot {
  slideCount: number;
  aspectRatio: AspectRatioLabel;
  zoomPercent: number;
  backendName: string;
  layerCount: number;
  hasSelection: boolean;
}

interface EditorState {
  ready: boolean;
  error: string | null;
  backendName: string;
  slideCount: number;
  aspectRatio: AspectRatioLabel;
  zoomPercent: number;
  layerCount: number;
  hasSelection: boolean;
  assets: UploadedAssetInfo[];
  setReady: (ready: boolean) => void;
  setError: (error: string | null) => void;
  applySnapshot: (snapshot: UiSnapshot) => void;
  registerAsset: (asset: UploadedAssetInfo) => void;
}

export const useEditorStore = create<EditorState>((set) => ({
  ready: false,
  error: null,
  backendName: "",
  slideCount: 3,
  aspectRatio: "4:5",
  zoomPercent: 35,
  layerCount: 0,
  hasSelection: false,
  assets: [],
  setReady: (ready) => set({ ready }),
  setError: (error) => set({ error }),
  applySnapshot: (snapshot) =>
    set({
      slideCount: snapshot.slideCount,
      aspectRatio: snapshot.aspectRatio,
      zoomPercent: snapshot.zoomPercent,
      backendName: snapshot.backendName,
      layerCount: snapshot.layerCount,
      hasSelection: snapshot.hasSelection,
    }),
  registerAsset: (asset) =>
    set((state) => {
      if (state.assets.some((a) => a.hash === asset.hash)) {
        URL.revokeObjectURL(asset.previewUrl);
        return state;
      }
      return { assets: [asset, ...state.assets] };
    }),
}));

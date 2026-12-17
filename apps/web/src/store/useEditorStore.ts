import { create } from "zustand";
import type { UploadedAssetInfo } from "../engine/imageLoader";

export type AspectRatioLabel = "4:5" | "1:1" | "9:16";

export interface LayerSummary {
  id: string;
  name: string;
  kind: "image" | "placeholder" | "shape" | "text";
  visible: boolean;
  locked: boolean;
}

export interface PhotoAdjustments {
  exposure: number;
  contrast: number;
  saturation: number;
  warmth: number;
  vignette: number;
  grain: number;
  borderRadius: number;
  opacity: number;
}

export interface TextLayerState {
  id: string;
  name: string;
  content: string;
  fontFamily: string;
  fontSize: number;
  color: string;
  opacity: number;
  visible: boolean;
  locked: boolean;
  x: number;
  y: number;
  width: number;
  height: number;
  rotationRad: number;
}

export interface UiSnapshot {
  slideCount: number;
  aspectRatio: AspectRatioLabel;
  zoomPercent: number;
  backendName: string;
  backgroundColor: string;
  layerCount: number;
  hasSelection: boolean;
  selectedId: string | null;
  selectedName?: string | null;
  selectedAdjustments?: PhotoAdjustments | null;
  selectedText?: TextLayerState | null;
  canUndo: boolean;
  canRedo: boolean;
  layers: LayerSummary[];
  textLayers: TextLayerState[];
}

export type MobileSheet = "none" | "assets" | "inspector";

interface EditorState {
  ready: boolean;
  error: string | null;
  backendName: string;
  backgroundColor: string;
  slideCount: number;
  aspectRatio: AspectRatioLabel;
  zoomPercent: number;
  layerCount: number;
  hasSelection: boolean;
  selectedId: string | null;
  selectedName: string | null;
  selectedAdjustments: PhotoAdjustments | null;
  selectedText: TextLayerState | null;
  editingTextId: string | null;
  mobileSheet: MobileSheet;
  canUndo: boolean;
  canRedo: boolean;
  layers: LayerSummary[];
  textLayers: TextLayerState[];
  assets: UploadedAssetInfo[];
  revision: number;
  saveStatus: "idle" | "saving" | "saved";
  lastSavedAt: number | null;
  setReady: (ready: boolean) => void;
  setError: (error: string | null) => void;
  setEditingTextId: (id: string | null) => void;
  setMobileSheet: (sheet: MobileSheet) => void;
  setSaveStatus: (status: "idle" | "saving" | "saved", lastSavedAt?: number | null) => void;
  applySnapshot: (snapshot: UiSnapshot) => void;
  registerAsset: (asset: UploadedAssetInfo) => void;
}

export const useEditorStore = create<EditorState>((set) => ({
  ready: false,
  error: null,
  backendName: "",
  backgroundColor: "#F5F1EB",
  slideCount: 3,
  aspectRatio: "4:5",
  zoomPercent: 35,
  layerCount: 0,
  hasSelection: false,
  selectedId: null,
  selectedName: null,
  selectedAdjustments: null,
  selectedText: null,
  editingTextId: null,
  mobileSheet: "none",
  canUndo: false,
  canRedo: false,
  layers: [],
  textLayers: [],
  assets: [],
  revision: 0,
  saveStatus: "idle",
  lastSavedAt: null,
  setReady: (ready) => set({ ready }),
  setError: (error) => set({ error }),
  setEditingTextId: (editingTextId) => set({ editingTextId }),
  setMobileSheet: (mobileSheet) => set({ mobileSheet }),
  setSaveStatus: (saveStatus, lastSavedAt) =>
    set((state) => ({
      saveStatus,
      lastSavedAt: lastSavedAt !== undefined ? lastSavedAt : state.lastSavedAt,
    })),
  applySnapshot: (snapshot) =>
    set((state) => ({
      slideCount: snapshot.slideCount,
      aspectRatio: snapshot.aspectRatio,
      zoomPercent: snapshot.zoomPercent,
      backendName: snapshot.backendName,
      backgroundColor: snapshot.backgroundColor,
      layerCount: snapshot.layerCount,
      hasSelection: snapshot.hasSelection,
      selectedId: snapshot.selectedId ?? null,
      selectedName: snapshot.selectedName ?? null,
      selectedAdjustments: snapshot.selectedAdjustments ?? null,
      selectedText: snapshot.selectedText ?? null,
      editingTextId:
        state.editingTextId && snapshot.selectedId === state.editingTextId
          ? state.editingTextId
          : null,
      canUndo: snapshot.canUndo,
      canRedo: snapshot.canRedo,
      layers: snapshot.layers,
      textLayers: snapshot.textLayers ?? [],
      revision: state.revision + 1,
    })),
  registerAsset: (asset) =>
    set((state) => {
      if (state.assets.some((a) => a.hash === asset.hash)) {
        URL.revokeObjectURL(asset.previewUrl);
        return state;
      }
      return { assets: [asset, ...state.assets] };
    }),
}));

import { create } from "zustand";

export type AspectRatioLabel = "4:5" | "1:1" | "9:16";

export interface UiSnapshot {
  slideCount: number;
  aspectRatio: AspectRatioLabel;
  zoomPercent: number;
  backendName: string;
}

interface EditorState {
  ready: boolean;
  error: string | null;
  backendName: string;
  slideCount: number;
  aspectRatio: AspectRatioLabel;
  zoomPercent: number;
  setReady: (ready: boolean) => void;
  setError: (error: string | null) => void;
  applySnapshot: (snapshot: UiSnapshot) => void;
}

export const useEditorStore = create<EditorState>((set) => ({
  ready: false,
  error: null,
  backendName: "",
  slideCount: 3,
  aspectRatio: "4:5",
  zoomPercent: 35,
  setReady: (ready) => set({ ready }),
  setError: (error) => set({ error }),
  applySnapshot: (snapshot) =>
    set({
      slideCount: snapshot.slideCount,
      aspectRatio: snapshot.aspectRatio,
      zoomPercent: snapshot.zoomPercent,
      backendName: snapshot.backendName,
    }),
}));

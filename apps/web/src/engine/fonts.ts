export interface FontOption {
  family: string;
  category: "Serif" | "Sans" | "Mono";
}

export const GOOGLE_FONTS: FontOption[] = [
  { family: "Playfair Display", category: "Serif" },
  { family: "DM Serif Display", category: "Serif" },
  { family: "Cormorant Garamond", category: "Serif" },
  { family: "Inter", category: "Sans" },
  { family: "Space Grotesk", category: "Sans" },
  { family: "JetBrains Mono", category: "Mono" },
];

export interface TextPreset {
  label: string;
  content: string;
  fontFamily: string;
  fontSize: number;
  color: string;
}

export const TEXT_PRESETS: TextPreset[] = [
  {
    label: "Headline",
    content: "SUMMER ARCHIVE '26",
    fontFamily: "Playfair Display",
    fontSize: 64,
    color: "#1A1A1A",
  },
  {
    label: "Subheading",
    content: "A visual study in light & motion",
    fontFamily: "Space Grotesk",
    fontSize: 34,
    color: "#1A1A1A",
  },
  {
    label: "Caption",
    content: "01 / SHOT ON 35MM",
    fontFamily: "JetBrains Mono",
    fontSize: 22,
    color: "#52525B",
  },
];

/**
 * Waits for CSS-linked Google Fonts to finish loading before measuring or
 * rasterizing text onto an OffscreenCanvas.
 */
export async function ensureFontsReady(
  requests: Array<{ family: string; size?: number }> = []
): Promise<void> {
  if (typeof document === "undefined" || !("fonts" in document)) return;

  await document.fonts.ready;

  const loads = requests.map(({ family, size = 48 }) =>
    document.fonts.load(`${size}px "${family}"`).catch(() => [])
  );
  if (loads.length > 0) {
    await Promise.allSettled(loads);
  }
}

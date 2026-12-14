# Product Vision, Technical Architecture & Development Plan: Panoramic Carousel & Grid Studio (Rust + WASM)

## 1. Product Vision & Strategic Roadmap

### 1.1 Core Concept
A web-first panoramic social media layout and carousel studio (inspired by SCRL) built on a **Rust + WebAssembly (WASM)** 2D graphics engine and a **React + TypeScript** UI shell. Users design continuous, multi-frame panoramic Instagram carousels (up to 20 slides wide) on an infinite freeform canvas and export either seamlessly sliced images or scrolling MP4 reels.

### 1.2 Multi-Phase Product Evolution
* **Phase 1 — Standalone Web Studio (Weeks 1–8):**
  * Full-featured browser app running at 60–120 FPS via WebGPU (with WebGL2 fallback).
  * Client-side high-resolution image slicing and `WebCodecs` MP4 video export with zero server rendering costs.
  * Targets both desktop creators and mobile web browsers.
* **Phase 2 — In-Browser Instagram Companion Extension (Weeks 9–12):**
  * Package the identical React + Rust/WASM core as a **Manifest V3 Chrome/Edge Browser Extension** running alongside `instagram.com` on desktop.
  * **Live Profile Grid Preview:** Reads the user's logged-in 3-column Instagram profile grid DOM and injects a live preview tile showing how the carousel's cover slide sits next to existing posts before publishing.
  * **One-Click Composer Handoff:** Slices the finished carousel in WASM and programmatically passes the `File` blobs directly into Instagram Web's native post upload input—eliminating AirDrop/cloud transfer friction for Social Media Managers (SMMs), agencies, and desktop creators.
* **Phase 3 — Native Expansion (Optional / Post-Traction):**
  * Because `engine-core` has zero browser dependencies, it can later be compiled natively for Windows (Tauri) or iOS/Android (via UniFFI / `flutter_rust_bridge`) without rewriting the scene graph, shader pipeline, or snapping math.

### 1.3 Commercial & Exit Strategy
* **Target Audience:** Desktop-first Social Media Managers, brand designers, agencies, and full-time creators who batch-produce content on laptops.
* **Monetization Model:** Freemium wedge (free Chrome extension + basic web templates) converting to a **$8–$15/month (₹499–₹999/month)** Pro subscription for cloud project sync, custom brand kits, MP4 reel exports, and premium template packs.
* **Realistic Exit Path ($300k–$600k+ USD):** Rather than targeting Meta directly, position the product for acquisition by social scheduling SaaS platforms (e.g., Buffer, Later, Metricool, Vista Social), template marketplaces, or micro-PE buyers (Acquire.com) at **$12k–$15k MRR** (3x–4x annual profit).

---

## 2. Monorepo & Workspace Architecture

The codebase is organized as a **Cargo Workspace + JS Monorepo** that strictly isolates platform-agnostic Rust engine logic (`engine-core`) from WebAssembly bindings (`engine-wasm`) and UI shells (`apps/web` and `apps/extension`).

```text
scrl-studio/
├── Cargo.toml                  # Root Cargo workspace definition
├── package.json                # Root JS workspace & unified dev scripts
├── justfile                    # Task runner (build-wasm, dev, test, clean)
│
├── crates/
│   ├── engine-core/            # 100% platform-agnostic Rust core (zero web dependencies)
│   │   ├── Cargo.toml
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── camera.rs       # 2D orthographic projection, pan/zoom math, inertia
│   │       ├── scene.rs        # Arena-allocated scene graph, z-order list, NodeId
│   │       ├── transform.rs    # Position, scale, rotation, OBB hit-testing
│   │       ├── snapping.rs     # Slide boundaries & object edge magnetic alignment
│   │       ├── history.rs      # Command-pattern Undo/Redo stack
│   │       ├── renderer/
│   │       │   ├── mod.rs      # wgpu device, surface, render pass orchestration
│   │       │   ├── pipeline.rs # Instanced quad render pipeline & bind groups
│   │       │   ├── texture.rs  # GPU texture cache, mipmaps, hash deduplication
│   │       │   └── shaders/
│   │       │       ├── quad.wgsl       # Main textured quad + photo adjustments
│   │       │       └── overlay.wgsl    # Crisp screen-space selection & snap guides
│   │       └── export/
│   │           ├── mod.rs
│   │           └── slicer.rs   # Offscreen render target & multi-slide frame slicing
│   │
│   └── engine-wasm/            # Thin WebAssembly & JS interop wrapper
│       ├── Cargo.toml          # Depends on engine-core, wasm-bindgen, web-sys
│       └── src/
│           ├── lib.rs          # #[wasm_bindgen] struct CanvasEngine public API
│           ├── input.rs        # Pointer, wheel, and multi-touch gesture normalization
│           ├── loader.rs       # Async image decoding & downsampling before GPU upload
│           └── bridge.rs       # Dirty-state flags & lightweight UI event queue
│
└── apps/
    ├── web/                    # Phase 1: Main Web Application (Vite + React + TS)
    │   ├── package.json
    │   ├── vite.config.ts      # Configured with vite-plugin-wasm & top-level-await
    │   └── src/
    │       ├── main.tsx
    │       ├── App.tsx
    │       ├── engine/
    │       │   ├── EngineProvider.tsx  # Initializes WASM module & owns CanvasEngine ref
    │       │   ├── useRenderLoop.ts    # requestAnimationFrame driver + dirty check
    │       │   └── textRasterizer.ts   # OffscreenCanvas text-to-texture helper for export
    │       ├── store/
    │       │   └── useEditorStore.ts   # Zustand store mirroring selection, slides, & layers
    │       └── components/
    │           ├── CanvasViewport.tsx  # Full-bleed <canvas> + DOM text overlay layer
    │           ├── Toolbar.tsx         # Top bar (slide count, aspect ratio, undo/redo, export)
    │           ├── InspectorPanel.tsx  # Right sidebar (filters, shadows, crop, opacity)
    │           └── AssetDrawer.tsx     # Left sidebar (photo uploads, templates, text presets)
    │
    └── extension/              # Phase 2: Manifest V3 Chrome Extension
        ├── manifest.json
        └── src/
            ├── content/
            │   ├── index.tsx           # Shadow DOM studio drawer injected on instagram.com
            │   ├── gridPreview.ts      # Reads top-9 profile grid DOM & injects live preview tile
            │   └── composerBridge.ts   # Injects sliced File blobs into IG's upload input
            └── background/
                └── serviceWorker.ts    # Extension lifecycle, auth state & template caching
```

---

## 3. Core Engine Design (Rust)

### 3.1 Tech Stack & Dependencies
* **Rust Core (`engine-core`):** `wgpu` (WebGPU primary with automatic WebGL2 fallback), `glam` (2D affine transforms/matrices), `slotmap` (safe arena handles for scene nodes), `image` (JPEG/PNG/WebP decoding & encoding), `serde` + `serde_json` (project & template serialization), `bytemuck` (zero-copy vertex/uniform casting).
* **WASM Adapter (`engine-wasm`):** `wasm-pack`, `wasm-bindgen`, `wasm-bindgen-futures` (async GPU init & export), `web-sys`, `js-sys`, `console_error_panic_hook`.
* **Frontend UI (`apps/web` & `apps/extension`):** React, TypeScript, Tailwind CSS, Zustand, `lucide-react`, `vite-plugin-wasm`, `vite-plugin-top-level-await`.

### 3.2 Workspace & Coordinate System
* **World Space:** Continuous 2D Cartesian plane measured in logical export pixels (e.g., a 5-slide Instagram portrait carousel at `1080 × 1350` per slide occupies `x: [0.0, 5400.0]`, `y: [0.0, 1350.0]`).
* **Slide Frames:** Virtual frame dividers placed at intervals of `slide_width` (`1080px`). Layers are **not** parented to individual slides; they live in World Space and freely span across slide boundaries.
* **Camera / Viewport:** A 2D orthographic projection matrix controlled by `pan (x, y)` and `zoom (scale)` with smooth damping/inertia and cursor-centered zoom.

### 3.3 Boundary & Communication Layer (JS ↔ WASM)
* **Initialization:** `EngineProvider` asynchronously boots the `.wasm` module, creates the `wgpu` surface scaled by `window.devicePixelRatio`, and stores the `CanvasEngine` handle in a React `ref` to prevent unnecessary re-renders.
* **High-Frequency Input (60–120Hz):** Pointer down/move/up, mouse wheel, and multi-touch pinch events pass primitive numeric coordinates (`f32`) directly to `engine.on_pointer_event(...)`, bypassing React completely during drag/pan/zoom.
* **Event-Driven UI Sync:** At the end of a frame, `engine.poll_ui_events()` returns a dirty-state bitmask or lightweight diff only when discrete changes occur (selection change, Undo/Redo stack update, active slide shift) so Zustand updates React panels only when required.

### 3.4 GPU Texture & Memory Management
Browser tabs (especially iOS Safari) enforce strict RAM ceilings (~1–1.5 GB) before terminating the page:
* **Dual-Resolution Pipeline:**
  * **Viewport Proxy Texture:** On upload, downscale high-res photos (e.g., 12MP `4000 × 3000`) to max `2048px` on the longest edge before uploading to `wgpu::Texture` with mipmaps enabled.
  * **Original Blob Reference:** Retain the compressed original `File`/`Blob` in browser memory/IndexedDB and decode full-resolution originals sequentially one by one only during export.
* **Texture Deduplication:** Reference-count GPU textures by content hash (`blake3` or `sha256`) so duplicating a photo across multiple slides consumes GPU memory once.

### 3.5 WGSL Shader & Hybrid Text Pipeline
* **Quad Instancing (`quad.wgsl`):** Batch render layers sharing the same blend mode using instanced quads. Single fragment shader pass handles exposure, contrast, saturation, warmth/tint, highlights/shadows, vignette, and procedural film grain.
* **Screen-Space Gizmos (`overlay.wgsl`):** Render crisp bounding boxes, 8-point scale/rotation handles, and magnetic alignment guides at a constant 1px screen-space thickness regardless of camera zoom.
* **Hybrid Text Rendering:** Render text layers as DOM nodes positioned via CSS `transform: matrix(...)` synced to the WASM camera matrix during editing (giving native font shaping, emoji, RTL support, and zero-latency typing), then rasterize via `OffscreenCanvas` into a temporary `wgpu::Texture` during export.

---

## 4. Export & Slicing Pipeline

### 4.1 Seamless Multi-Slide Image Slicing
1. Allocate an offscreen `wgpu::Texture` render target sized to a single slide (`1080 × 1350` or `2160 × 2700` for 2x export).
2. Iterate `i` from `0` to `slide_count - 1`:
   * Lock the orthographic camera strictly to `[i * slide_width, (i + 1) * slide_width]`.
   * Render all visible scene nodes intersecting that frame at full native resolution.
   * Read back the texture buffer (`map_async`) and encode to JPEG (quality 92) or PNG via the `image` crate.
3. Output numbered frames (`01.jpg`, `02.jpg`, ...) into:
   * **Phase 1 (Web):** A `.zip` archive (`zip` crate) or individual `File` objects passed to `navigator.share()` on mobile browsers.
   * **Phase 2 (Extension):** Direct injection as `File` objects into Instagram Web's native post upload `<input type="file" multiple>` element.

### 4.2 Scrolling Panorama Video (MP4 Reel)
1. Initialize a browser-native `WebCodecs` `VideoEncoder` (`avc1.42001f`, 60 FPS).
2. Pan the virtual camera smoothly from `x = 0` to `x = total_width - slide_width` along a cubic ease-in-out curve over 5–15 seconds.
3. Feed each rendered offscreen frame into `VideoFrame` and mux into an `.mp4` container (`mp4-muxer`).

---

## 5. Phased 12-Week Development Roadmap

### Phase 1A: Foundation & Rendering Core (Weeks 1–2)
* Monorepo setup (`crates/engine-core`, `crates/engine-wasm`, `apps/web`) with `wasm-pack` + Vite hot-reload.
* `wgpu` initialization on `<canvas>` (WebGPU + WebGL2 fallback) with Retina DPI resize handling.
* Orthographic 2D camera with cursor-centered wheel zoom, trackpad pinch, two-finger touch pan/zoom, and inertia.
* Virtual slide artboard rendering (3+ side-by-side `1080 × 1350` frames) and initial image upload/texture pipeline.

### Phase 1B: Manipulation, Snapping & History (Weeks 3–4)
* Oriented Bounding Box (OBB) hit-testing in Rust for rotated/scaled layers.
* Interactive transform gizmos (8-point scale handles, rotation handle, aspect-ratio lock, double-click crop mode).
* Magnetic snapping engine (slide edges, slide centers, vertical center, and adjacent object edges within a 6px screen threshold).
* Command-pattern Undo/Redo history stack and Layer Z-order management (bring forward, send backward, lock, hide).

### Phase 1C: Shaders, Hybrid Text & Templates (Weeks 5–6)
* WGSL photo adjustment & filter shader (presets + manual sliders), drop shadows, rounded corners, and borders.
* Hybrid DOM-to-`OffscreenCanvas` text engine with custom Google Fonts loading.
* JSON Template Schema & serializer supporting pre-built multi-slide templates with "Drop Photo Here" placeholder frames.
* Local project autosave via `IndexedDB`.

### Phase 1D: Export Engine, Mobile Polish & Web Launch (Weeks 7–8)
* Full-resolution offscreen multi-slide slicer + ZIP download + Mobile Web Share sheet integration.
* Scrolling panorama MP4 reel export via `WebCodecs`.
* Mobile browser UX polish (`touch-action: none`, bottom-sheet drawers, safe-area insets) and iOS Safari memory stress-testing.
* Production deployment of the standalone web studio (Cloudflare Pages / Vercel).

### Phase 2: In-Browser Instagram Companion Extension (Weeks 9–12)
* **Week 9 (Extension Shell):** Scaffold `apps/extension` (Manifest V3) mounting the existing React + Rust/WASM editor inside an isolated Shadow DOM side drawer on `instagram.com`.
* **Week 10 (Live Profile Grid Preview):** Build a resilient DOM observer on Instagram profile pages to mirror the user's top 9 existing posts and render a live cover-slide preview tile in context.
* **Week 11 (One-Click Composer Handoff):** Connect the WASM multi-slide slicer directly to Instagram Web's native post creation file input using synthetic `DataTransfer` events, with automatic clipboard/ZIP fallback if Instagram changes its DOM structure.
* **Week 12 (Accounts, Sync & Chrome Web Store Launch):** Wire shared cloud project storage between `apps/web` and `apps/extension`, add freemium paywall gating, and publish to the Chrome Web Store.

---

## 6. Template JSON Schema Specification

Templates are stored as lightweight JSON files hosted on a CDN (e.g., Cloudflare R2):

```json
{
  "templateId": "editorial-film-01",
  "name": "Analog Film Strip",
  "aspectRatio": "4:5",
  "slideWidth": 1080,
  "slideHeight": 1350,
  "slideCount": 4,
  "background": {
    "type": "solid",
    "color": "#F4F1EA"
  },
  "layers": [
    {
      "id": "layer-1",
      "type": "placeholder_frame",
      "x": 740,
      "y": 180,
      "width": 680,
      "height": 920,
      "rotationDeg": -3.5,
      "zIndex": 1,
      "borderRadius": 0,
      "shadow": { "blur": 24, "offsetY": 12, "color": "rgba(0,0,0,0.18)" }
    },
    {
      "id": "layer-2",
      "type": "text",
      "content": "SUMMER ARCHIVE '26",
      "fontFamily": "Playfair Display",
      "fontSize": 54,
      "color": "#1A1A1A",
      "x": 120,
      "y": 240,
      "rotationDeg": 0,
      "zIndex": 2
    }
  ]
}
```

---

## 7. Key Technical & Platform Risks & Mitigations

| Risk | Impact | Mitigation |
| :--- | :--- | :--- |
| **Instagram DOM Brittleness (Phase 2)** | High | Keep the WASM editor 100% isolated inside a Shadow DOM / iframe. Isolate all `instagram.com` DOM selectors inside two tiny adapter files (`gridPreview.ts`, `composerBridge.ts`) and always provide a 1-click ZIP/Clipboard fallback if Instagram updates its upload input markup. |
| **Extension CSP & WASM Loading (Phase 2)** | Medium | Configure Manifest V3 `content_security_policy` with `'wasm-unsafe-eval'` and bundle the `.wasm` binary via `chrome.runtime.getURL()` so Chrome allows WebAssembly instantiation on `instagram.com`. |
| **iOS Safari Tab Crash (OOM)** | High | Cap viewport textures at `2048px`, release decoded CPU image buffers immediately after GPU upload, and process high-res export slides sequentially rather than allocating a single `10800 × 1350` framebuffer. |
| **Font Mismatch on Export** | Medium | Preload fonts via `document.fonts.ready` before triggering `OffscreenCanvas` text rasterization so export typography matches the DOM overlay pixel-for-pixel. |
| **Touch Gesture Conflicts** | Medium | Apply `touch-action: none` on the `<canvas>` element and implement a custom multi-touch state machine in Rust to cleanly distinguish 1-finger layer drag from 2-finger canvas pan/pinch. |

---

## 8. Phase 1 Incremental Execution Plan (Web Only)

Each task below is independent, verifiable on its own, and committed separately upon completion.

### Mandatory Per-Task Workflow (Definition of Done)
1. **Implement only the current task** — do not bundle future tasks together.
2. **Verify locally** — provide exact commands for the user to run (`cargo check`, `cargo test`, `wasm-pack`, `npm run dev`, etc.).
3. **Plain-English Code Explanation (Mandatory)** — explain in plain words what every created/modified file, module, struct/function, and key block of code does.
4. **Commit** — stage and commit the completed task with a clear commit message before starting the next task.

### Phase 1A — Foundation & Rendering Core
- [x] **Task 0: Initialize Git Baseline**
  * Initialize `git` and create the baseline commit containing `plan.md`.
  * *Verify & Commit:* `git init && git add plan.md && git commit -m "docs: add project architecture and phase 1 task plan"`
- [x] **Task 1: Monorepo & Toolchain Scaffold**
  * Create `.gitignore`, root `Cargo.toml`, `package.json`, and `justfile`.
  * Scaffold minimal `crates/engine-core`, `crates/engine-wasm`, and `apps/web` (Vite + React + TS + Tailwind + `vite-plugin-wasm` + `vite-plugin-top-level-await`) with a WASM smoke check.
  * *Verify:* `cargo check --workspace` && `npm install` && `npm run build:wasm:dev` && `npm run dev`
- [x] **Task 2: 2D Orthographic Camera & OBB Transform Math (`engine-core`)**
  * Implement `camera.rs` (pan, cursor-centered zoom, `fit_bounds`, inertia, `view_proj_matrix`, `css_overlay_transform`) and `transform.rs` (`Transform2D`, `Aabb`, `HandleKind`, rotated OBB hit-testing) + unit tests.
  * *Verify:* `cargo test -p engine-core`
- [x] **Task 3: Scene Graph & Template Schema (`engine-core`)**
  * Implement `scene.rs` (`SlotMap<NodeId, SceneNode>`, Z-order, `AspectRatio`, `PhotoAdjustments`, `NodeContent`, `hit_test`, JSON template loader matching Section 6) + unit tests.
  * *Verify:* `cargo test -p engine-core`
- [x] **Task 4: `wgpu` Renderer, WGSL Shaders & Texture Cache (`engine-core`)**
  * Implement `renderer/` (`quad.wgsl`, `overlay.wgsl`, Blake3-deduplicated `TextureCache`, `Pipelines`, `Renderer`).
  * *Verify:* `cargo check --workspace`
- [x] **Task 5: WASM Bridge, Input/Gesture Machine & Canvas Viewport (`engine-wasm` + `apps/web`)**
  * Implement `CanvasEngine` (`wgpu` WebGPU/WebGL2 init, resize/DPR, mouse/wheel/multi-touch pan & pinch zoom) + `EngineProvider`, `useRenderLoop`, `CanvasViewport`, and basic `Toolbar` (slide count & aspect ratio).
  * *Verify:* `npm run build:wasm:dev && npm run dev`

### Phase 1B — Manipulation, Snapping & History
- [x] **Task 6: Dual-Resolution Image Loader & Photo Uploads**
  * Implement `loader.rs` (max `2048px` viewport proxy + original `Blob` retention) + drag-and-drop and `AssetDrawer` photo upload.
- [ ] **Task 7: Interactive Transform Gizmos & Magnetic Snapping**
  * Implement `snapping.rs` (6px screen-space threshold to slide seams/centers & sibling edges) + 8-point resize & rotate handle dragging.
- [ ] **Task 8: Undo/Redo History Stack & Layer Management**
  * Implement `history.rs` (command-pattern Undo/Redo), keyboard shortcuts, dirty-flag UI polling (`bridge.rs` + `useEditorStore`), and Z-order/lock/visibility controls.

### Phase 1C — Shaders, Hybrid Text, Templates & Autosave
- [ ] **Task 9: Photo Adjustments Inspector & Canvas Background**
  * Connect `InspectorPanel` sliders (exposure, contrast, saturation, warmth, vignette, grain, corner radius, opacity) + background color.
- [ ] **Task 10: Hybrid DOM Text Layer & `OffscreenCanvas` Rasterizer**
  * Add CSS-matrix-synced DOM text editing, Google Fonts loading (`document.fonts.ready`), and `textRasterizer.ts` for export.
- [ ] **Task 11: Multi-Slide Templates & `IndexedDB` Autosave**
  * Add starter JSON templates (with placeholder frames) + local project persistence via `IndexedDB`.

### Phase 1D — Export Engine & Mobile Polish
- [ ] **Task 12: Multi-Slide Offscreen Image Slicer & ZIP / Web Share Export**
  * Implement `export/slicer.rs` (sequential full-resolution render per slide, JPEG/PNG encoding, `.zip` download, `navigator.share()`).
- [ ] **Task 13: Scrolling Panorama MP4 Reel Export (`WebCodecs`)**
  * Pan virtual camera along cubic ease-in-out curve into `VideoEncoder` + `mp4-muxer`.
- [ ] **Task 14: Mobile Web UX Polish & Production Build**
  * Add responsive bottom-sheet drawers, safe-area insets, touch polish, and verify `npm run build`.

# SCRL Studio (Web) — Session Handoff & Progress Log

**Last Updated:** 2026-12-14  
**Scope:** Phase 1 — Standalone Web Studio (`crates/engine-core`, `crates/engine-wasm`, `apps/web`). Phase 2 Chrome Extension (`apps/extension`) is out of scope for now.  
**Next Task:** **Task 9 — Photo Adjustments Inspector & Canvas Background** (see [plan.md](plan.md#L279-L291)).

---

## 1. Mandatory Workflow Rules for Next Session
1. **One task at a time** — implement only the current task from Section 8 of `plan.md`; never bundle future tasks together.
2. **User runs commands manually** — do not run heavy build/install commands on behalf of the user unless diagnosing a quick local check; give exact commands (`cargo test --workspace`, `npm run build:wasm:dev`, `npm run dev`, `git add -A && git commit -m ...`) for the user to run.
3. **Mandatory Plain-English Code Explanation** — after implementing each task, explain in plain words what every created/modified file, struct, function, and shader piece does before asking the user to commit.
4. **Update `plan.md`** — check off (`[x]`) each completed task in Section 8 of `plan.md` as part of that task's changes.

---

## 2. Verified Environment & Dependency Versions
* **OS:** Linux
* **Rust / Cargo:** `rustc 1.97.1`, `cargo 1.97.1`
* **WASM:** `wasm-pack 0.13.1`
* **Node / npm:** `node v24.19.0`, `npm 11.17.0` (`pnpm` and `just` are not installed; use `npm` scripts)
* **Key Crate Versions:**
  * `wgpu = "25.0"` (`engine-core`: `features = ["wgsl"]`; `engine-wasm`: `features = ["wgsl", "webgl", "webgpu"]`)
  * `glam = { version = "0.34.3", features = ["serde"] }`
  * `serde = { version = "1.0.230", features = ["derive"] }`, `serde_json = "1.0"`, `serde-wasm-bindgen = "0.6"`
  * `slotmap = { version = "1.0", features = ["serde"] }`
  * `bytemuck = { version = "1.18", features = ["derive"] }`, `blake3 = "1.5"`, `thiserror = "1.0"`
  * `wasm-bindgen = "0.2"`, `wasm-bindgen-futures = "0.4"`, `web-sys = "0.3"`, `console_error_panic_hook = "0.1"`
* **Web Packages (`apps/web/package.json`):** React `18.3.1`, TypeScript `5.7.2`, Vite `6.0.5`, `vite-plugin-wasm`, `vite-plugin-top-level-await`, Tailwind CSS `3.4.17`, Zustand `5.0.2`, `lucide-react`.

---

## 3. Completed Tasks (Tasks 0–8)

* [x] **Task 0:** Git initialized (`docs: add project architecture and phase 1 task plan`).
* [x] **Task 1:** Monorepo scaffold (`Cargo.toml`, `package.json`, `justfile`, `.gitignore`, `crates/engine-core`, `crates/engine-wasm`, `apps/web`).
* [x] **Task 2:** `camera.rs` (`Camera2D` pan, cursor-centered `zoom_at`, `fit_bounds`, exponential inertia `tick`, `view_proj_matrix`, `css_overlay_transform`) & `transform.rs` (`Transform2D`, `Aabb`, `HandleKind`, rotated OBB `contains_point`, `hit_test_handle`) + unit tests.
* [x] **Task 3:** `scene.rs` (`SlotMap<NodeId, SceneNode>`, `z_order`, `AspectRatio` `4:5`/`1:1`/`9:16`, `PhotoAdjustments`, `NodeContent`, `hit_test`, `TemplateDocument` JSON loader) + unit tests.
* [x] **Task 4:** `renderer/` (`quad.wgsl`, `overlay.wgsl`, Blake3-deduplicated `TextureCache`, `Pipelines`, `Renderer`).
* [x] **Task 5:** `CanvasEngine` (`engine-wasm`: WebGPU primary + WebGL2 fallback, DPR resize, pointer/wheel/2-finger pinch pan & zoom) + `EngineProvider`, `useRenderLoop`, `CanvasViewport`, `Toolbar`.
* [x] **Task 6:** Dual-resolution image pipeline (`loader.rs` 2048px proxy cap + `compute_cover_uv` for placeholder frames; `imageLoader.ts` `createImageBitmap` + `OffscreenCanvas` decode + `originalBlobRegistry` preserving full-res `File`/`Blob`s) + drag-and-drop & `AssetDrawer` photo upload.
* [x] **Task 7:** `snapping.rs` (6px screen-space threshold snapping to slide seams, slide centers, canvas bounds, and sibling edges + pink guide lines) + rotated 8-point resize (aspect-locked on corners unless `Shift` held) + rotation handle (snaps near 90° or 15° steps with `Shift`) + dynamic CSS cursor feedback.
* [x] **Task 8:** `history.rs` (command-pattern `HistoryStack` with `SlotMap` `NodeId` remapping on undo/redo) + `bridge.rs` (`DirtyFlags`, `UiSnapshot`, `LayerSummary`) + Undo/Redo toolbar & keyboard shortcuts (`Ctrl/Cmd+Z`, `Ctrl/Cmd+Shift+Z`, `Ctrl+Y`, `Delete`/`Backspace`, `Escape`) + Z-order/visibility/lock/delete controls in `AssetDrawer`. *(Note: verify `git status` / commit status at start of next session in case Task 8 was committed right before handoff.)*

---

## 4. Current File Map

```text
├── Cargo.toml
├── package.json
├── justfile
├── plan.md
├── PROGRESS.md
├── crates/
│   ├── engine-core/
│   │   ├── Cargo.toml
│   │   └── src/
│   │       ├── lib.rs          # Public exports + engine_info()
│   │       ├── camera.rs       # Camera2D + tests
│   │       ├── transform.rs    # Transform2D, Aabb, HandleKind, OBB hit-testing + tests
│   │       ├── scene.rs        # Scene, SceneNode, PhotoAdjustments, TemplateDocument + tests
│   │       ├── snapping.rs     # SnapEngine, SnapGuide + tests
│   │       ├── history.rs      # Command, HistoryStack + tests
│   │       └── renderer/
│   │           ├── mod.rs      # Renderer, render_viewport, render_to_view
│   │           ├── pipeline.rs # QuadPipeline, OverlayPipeline, instance/vertex structs
│   │           ├── texture.rs  # Blake3-deduplicated TextureCache
│   │           └── shaders/
│   │               ├── quad.wgsl    # Rounded SDF + exposure/contrast/sat/warmth/vignette/grain
│   │               └── overlay.wgsl # Artboard, dashed slide seams, selection box, handles, guides
│   └── engine-wasm/
│       ├── Cargo.toml
│       └── src/
│           ├── lib.rs          # #[wasm_bindgen] CanvasEngine public API
│           ├── input.rs        # InputController (pan/pinch/drag/resize/rotate/snap)
│           ├── loader.rs       # 2048px proxy validation/downsampling & cover UV math + tests
│           └── bridge.rs       # DirtyFlags, UiSnapshot, LayerSummary, NodeId<->String helpers
└── apps/web/
    ├── package.json
    ├── vite.config.ts
    └── src/
        ├── App.tsx
        ├── store/useEditorStore.ts
        ├── engine/
        │   ├── EngineProvider.tsx
        │   ├── useRenderLoop.ts
        │   └── imageLoader.ts
        └── components/
            ├── Toolbar.tsx
            ├── AssetDrawer.tsx
            └── CanvasViewport.tsx
```

---

## 5. Critical Technical Gotchas Already Resolved
Do **not** regress these:
1. **`wgpu 25.0` WebGPU spec alignment:** `wgpu 22.1` crashed in modern Chrome because `adapter.limits.maxInterStageShaderComponents` was removed from the WebGPU spec (`_assertNum(undefined)`). Keep `wgpu = "25.0"` and its v25 signatures (`Instance::new(&desc)`, `request_adapter -> Result`, single-arg `request_device(&DeviceDescriptor { ..., trace: Trace::Off })`, `entry_point: Some(...)`, `TexelCopyTextureInfo`/`TexelCopyBufferLayout`, `*bg` in `set_bind_group`).
2. **WGSL reserved keyword `meta`:** `meta` is reserved in WGSL. `quad.wgsl` uses `quad_info` at `@location(10)`.
3. **WGSL uniform control flow for `fwidth`:** Both `quad.wgsl` and `overlay.wgsl` compute `fwidth(...)` at the top of `fs_main` *before* any `if` branches or `discard` statements.
4. **`glam 0.34.3`:** `Mat4::orthographic_rh` does not exist on `Mat4` in `glam 0.34.3`; `Camera2D::view_proj_matrix` constructs the matrix explicitly via `Mat4::from_cols(...)` (covered by `view_proj_maps_corners_to_ndc`).
5. **Host `cargo check --workspace`:** `wgpu::SurfaceTarget::Canvas` is `#[cfg(target_arch = "wasm32")]`-only, so `CanvasEngine::create`'s surface init is gated with `#[cfg(target_arch = "wasm32")]`.
6. **React 18 StrictMode double-mount:** `EngineProvider.tsx` serializes `CanvasEngine.create` via `inFlightRef` and checks `cancelled` before storing `engineRef.current`.

---

## 6. How to Pick Up at Task 9
Start the session by checking `git status` (if Task 8 isn't committed yet, ask user to run `cargo test --workspace && npm run build:wasm:dev` and commit). Then implement **Task 9: Photo Adjustments Inspector & Canvas Background**:

* **What already exists for Task 9:**
  * `PhotoAdjustments` struct (`exposure`, `contrast`, `saturation`, `warmth`, `vignette`, `grain`, `border_radius`, `opacity`) in `crates/engine-core/src/scene.rs`.
  * `quad.wgsl` already evaluates all 8 fields in real time on the GPU!
  * `Command::UpdateAdjustments` and `Command::SetBackgroundColor` already exist in `crates/engine-core/src/history.rs`.
* **What needs to be built in Task 9:**
  1. `crates/engine-wasm/src/bridge.rs`: Include the selected node's current `PhotoAdjustments` + `scene.background_color` (as hex string via `format_hex_color`) in `UiSnapshot`.
  2. `crates/engine-wasm/src/lib.rs`: Expose WASM APIs for live preview vs committed history (`set_node_adjustments` / `commit_node_adjustments` or `preview_adjustments` + `commit_adjustments` so dragging a slider updates smoothly at 60fps and releasing pushes a single `Command::UpdateAdjustments`, plus `set_background_color(hex, commit)` and `reset_adjustments()`, plus filter presets like `Editorial`, `Warm Film`, `B&W`, `Crisp`).
  3. `apps/web/src/store/useEditorStore.ts`: Mirror `selectedAdjustments` and `backgroundColor`.
  4. `apps/web/src/components/InspectorPanel.tsx`: Right sidebar showing:
     * Canvas Background color picker + curated presets (when nothing is selected, or always accessible at top).
     * Selected layer Photo Adjustments sliders (Exposure, Contrast, Saturation, Warmth, Vignette, Film Grain, Corner Radius, Opacity) + quick filter preset chips + Reset button.
  5. Wire `InspectorPanel` into `apps/web/src/App.tsx`.

* **Remaining Tasks After Task 9:**
  * **Task 10:** Hybrid DOM Text Layer & `OffscreenCanvas` Rasterizer (`textRasterizer.ts`, Google Fonts + `document.fonts.ready`, CSS-matrix-synced DOM text editing).
  * **Task 11:** Multi-Slide Templates & `IndexedDB` Autosave.
  * **Task 12:** Multi-Slide Offscreen Image Slicer & ZIP / Web Share Export (`crates/engine-core/src/export/`).
  * **Task 13:** Scrolling Panorama MP4 Reel Export (`WebCodecs` + `mp4-muxer`).
  * **Task 14:** Mobile Web UX Polish & Production Build (`npm run build`).

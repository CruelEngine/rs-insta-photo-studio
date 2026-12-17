import { EngineProvider } from "./engine/EngineProvider";
import { Toolbar } from "./components/Toolbar";
import { AssetDrawer } from "./components/AssetDrawer";
import { CanvasViewport } from "./components/CanvasViewport";
import { InspectorPanel } from "./components/InspectorPanel";
import { MobileBottomBar } from "./components/MobileBottomBar";

export default function App() {
  return (
    <EngineProvider>
      <div className="h-full w-full flex flex-col bg-zinc-950 text-zinc-100 overflow-hidden">
        <Toolbar />
        <div className="flex-1 flex min-h-0 overflow-hidden">
          <AssetDrawer />
          <CanvasViewport />
          <InspectorPanel />
        </div>
        <MobileBottomBar />
      </div>
    </EngineProvider>
  );
}

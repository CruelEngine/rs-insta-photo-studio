import { EngineProvider } from "./engine/EngineProvider";
import { Toolbar } from "./components/Toolbar";
import { AssetDrawer } from "./components/AssetDrawer";
import { CanvasViewport } from "./components/CanvasViewport";

export default function App() {
  return (
    <EngineProvider>
      <div className="h-full w-full flex flex-col bg-zinc-950 text-zinc-100">
        <Toolbar />
        <div className="flex-1 flex min-h-0 overflow-hidden">
          <AssetDrawer />
          <CanvasViewport />
        </div>
      </div>
    </EngineProvider>
  );
}

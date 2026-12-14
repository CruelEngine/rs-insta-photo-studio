import { EngineProvider } from "./engine/EngineProvider";
import { Toolbar } from "./components/Toolbar";
import { CanvasViewport } from "./components/CanvasViewport";

export default function App() {
  return (
    <EngineProvider>
      <div className="h-full w-full flex flex-col bg-zinc-950 text-zinc-100">
        <Toolbar />
        <CanvasViewport />
      </div>
    </EngineProvider>
  );
}

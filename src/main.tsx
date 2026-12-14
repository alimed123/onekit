import "@fontsource-variable/fraunces";
import "@fontsource-variable/outfit";
import "@fontsource/ibm-plex-mono/400.css";
import "@fontsource/ibm-plex-mono/500.css";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { Annotate } from "./surfaces/Annotate";
import { Capture } from "./surfaces/Capture";
import { Launcher } from "./surfaces/Launcher";
import { Picker } from "./surfaces/Picker";
import "./styles.css";

const surface = window.__ONEKIT_SURFACE__ ?? "main";
document.documentElement.dataset.surface = surface;

function Root() {
  if (surface === "launcher") return <Launcher />;
  if (surface === "clipboard") return <Picker />;
  if (surface === "capture") return <Capture />;
  if (surface === "annotate") return <Annotate />;
  return <App />;
}

const root = document.getElementById("root");
if (root) {
  createRoot(root).render(
    <StrictMode>
      <Root />
    </StrictMode>,
  );
}

// Entry point: loads the global styles and mounts the app into #app.
import { mount } from "svelte";
import App from "./App.svelte";
import "./styles/tokens.css";
import "./styles/fonts.css";
import "./styles/base.css";
import "./styles/controls.css";

const target = document.getElementById("app");
if (!target) {
  throw new Error("Pult: #app element is missing from index.html");
}

export default mount(App, { target });

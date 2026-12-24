import { mount } from "svelte";
import "./app.css";
import App from "./App.svelte";
import { ownFrame } from "./lib/api";

// Before the first paint, so no square window flashes up.
if (ownFrame) document.documentElement.dataset.frame = "own";

const app = mount(App, { target: document.getElementById("app")! });

export default app;

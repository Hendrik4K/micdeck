// The page of the right-click menu (Windows, tray_menu_win.rs).
// Empty while the menu is closed: nothing moves and nothing is drawn then.
import { emit, listen } from "@tauri-apps/api/event";
import { mount, unmount } from "svelte";
import { i18n } from "./lib/i18n.svelte";
import TrayMenu from "./lib/TrayMenu.svelte";
import { menu, type MenuState } from "./lib/menuState.svelte";

const box = document.getElementById("menu")!;
let shown: ReturnType<typeof mount> | null = null;

function take(state: MenuState & { lang: "de" | "en" }): void {
  i18n.lang = state.lang;
  document.documentElement.lang = state.lang;
  menu.state = { muted: state.muted, inputs: state.inputs };
}

function clear(): void {
  if (shown) void unmount(shown);
  shown = null;
}

document.addEventListener("contextmenu", (e) => e.preventDefault());

await Promise.all([
  listen<MenuState & { lang: "de" | "en" }>("micdeck:menu-open", (e) => {
    clear();
    take(e.payload);
    menu.leaving = false;
    shown = mount(TrayMenu, { target: box, props: { act: (what, name) => void emit("micdeck:menu-do", name === undefined ? { what } : { what, name }) } });
  }),
  listen<MenuState & { lang: "de" | "en" }>("micdeck:menu-state", (e) => take(e.payload)),
  listen("micdeck:menu-fade", () => (menu.leaving = true)),
  listen("micdeck:menu-close", clear),
]);
await emit("micdeck:menu-ready");

// The page of the level card over the taskbar icon (Windows, level_card_win.rs).
// Empty while the card is closed: nothing moves and nothing is drawn then.
import { emit, listen } from "@tauri-apps/api/event";
import { mount, unmount } from "svelte";
import HoverCard from "./lib/HoverCard.svelte";
import { i18n } from "./lib/i18n.svelte";
import type { CardReading } from "./lib/levelCard";

type State = Omit<CardReading, "peak"> & { lang: "de" | "en" };
type Backdrop = { url: string; left: number; top: number; width: number; height: number };

const box = document.getElementById("card")!;
let reading: CardReading = { connected: false, muted: false, silent: false, peak: null, clipped: false };
let card: ReturnType<typeof mount> | null = null;
let opening = 0;

function take({ lang, ...state }: State): void {
  i18n.lang = lang;
  reading = { ...reading, ...state };
}

/** In with an ease-out over 420 ms, out in 250 ms and visible from its first
 *  frame; from wherever it is, so it never jumps. */
function fade(shown: boolean): void {
  box.style.transition = shown ? "opacity 420ms cubic-bezier(0.215, 0.61, 0.355, 1)" : "opacity 250ms cubic-bezier(0.25, 0.46, 0.45, 0.94)";
  box.style.opacity = shown ? "1" : "0";
}

function clear(): void {
  opening++;
  if (card) void unmount(card);
  card = null;
  box.style.transition = "none";
  box.style.opacity = "0";
}

async function open({ state, backdrop }: { state: State; backdrop: Backdrop | null }): Promise<void> {
  clear();
  const mine = opening;
  reading = { connected: false, muted: false, silent: false, peak: null, clipped: false };
  take(state);
  if (backdrop) {
    // Ready before the card appears, so the glass doesn't fill in late.
    const picture = new Image();
    picture.src = backdrop.url;
    await picture.decode().catch(() => undefined);
    if (mine !== opening) return;
  }
  card = mount(HoverCard, { target: box, props: { read: () => reading, backdrop } });
  box.getBoundingClientRect();
  fade(true);
}

document.addEventListener("contextmenu", (e) => e.preventDefault());

await Promise.all([
  listen<{ state: State; backdrop: Backdrop | null }>("micdeck:card-open", (e) => void open(e.payload)),
  listen<State>("micdeck:card-state", (e) => take(e.payload)),
  listen<number>("micdeck:card-level", (e) => (reading = { ...reading, peak: e.payload })),
  listen<boolean>("micdeck:card-show", (e) => fade(e.payload)),
  listen("micdeck:card-close", clear),
]);
await emit("micdeck:card-ready");

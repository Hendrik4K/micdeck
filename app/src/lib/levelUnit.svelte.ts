// How a level is written: in decibels, or as a number from 0 to 100 (how far
// the bar reaches, for everybody who doesn't think in decibels). One choice for
// the audio monitor and for the card over the taskbar icon, which is a window
// of its own and hears about a change through the storage they share.

/** Left end of the bars in the audio monitor, in dBFS. */
export const MIN_DB = -60;
const KEY = "micdeck.levelUnit";
/** One letter turns this long, and the next one starts this much later. */
export const TURN_MS = 420;
export const LETTER_MS = 45;

function stored(): boolean {
  try {
    return localStorage.getItem(KEY) === "percent";
  } catch {
    return false;
  }
}

let percent = $state(stored());
/** The letters are turning over right now. */
let turning = $state(false);
let timer = 0;

function show(next: boolean) {
  if (next === percent) return;
  percent = next;
  turning = true;
  window.clearTimeout(timer);
  timer = window.setTimeout(() => (turning = false), TURN_MS + 14 * LETTER_MS);
}

window.addEventListener("storage", (e) => {
  if (e.key === KEY) show(stored());
});

export const unit = {
  get percent() {
    return percent;
  },
  get turning() {
    return turning;
  },
};

export function switchUnit() {
  show(!percent);
  try {
    localStorage.setItem(KEY, percent ? "percent" : "dbfs");
  } catch {
    // Not remembered then; the click still works.
  }
}

export const fraction = (db: number) => Math.min(1, Math.max(0, (db - MIN_DB) / -MIN_DB));

/** "Normale Sprechlautstärke" (or its English counterpart) becomes "Normal". */
export const shortLoudness = (label: string) => (/^normal/i.test(label) ? "Normal" : label);

// RX and TX is what DJI and everybody in the trade calls the two devices. A
// click on one of them writes all of them out as receiver and microphone, the
// next click goes back. MicDeck remembers the choice.
import { LETTER_MS, TURN_MS } from "./levelUnit.svelte";

const KEY = "micdeck.deviceNames";

function stored(): boolean {
  try {
    return localStorage.getItem(KEY) === "long";
  } catch {
    return false;
  }
}

let long = $state(stored());
/** The letters are turning over right now. */
let turning = $state(false);
let timer = 0;

export const names = {
  get long() {
    return long;
  },
  get turning() {
    return turning;
  },
};

export function switchDeviceNames() {
  long = !long;
  turning = true;
  window.clearTimeout(timer);
  timer = window.setTimeout(() => (turning = false), TURN_MS + 12 * LETTER_MS);
  try {
    localStorage.setItem(KEY, long ? "long" : "short");
  } catch {
    // Not remembered then; the click still works.
  }
}

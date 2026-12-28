// The hover card over the taskbar icon (Windows): what it shows and how it
// moves. Look and motion follow the card of "Kopfhörerpegel"; that one shows
// sound pressure at the ear (dB), this one the peak level of the microphone
// (dBFS, 0 is the most the recording can hold).

/** The bar: 18 segments of 3 dB. */
export const SEGMENTS = 18;
export const STEP_DB = 3;
export const SCALE_MIN = -54;
/** Peaks from here on are loud; the taller segment marks it. */
export const LOUD_FROM = -12;
/** Speech below this is hard to use: too quiet. */
export const GOOD_FROM = -30;
/** Below this only the room is heard. */
export const SOUND_FROM = -48;
/** Without sound for this long, the last peak is old: its mark and its number
 *  fade out (level card and audio monitor alike). Longer than the pauses
 *  between words and sentences, so they don't flicker. */
export const QUIET_AFTER_S = 2;
export const MARK_INDEX = (LOUD_FROM - SCALE_MIN) / STEP_DB;

import type { BatteryView, LoudnessClass } from "./types";

export type CardStatus = "off" | "muted" | "silent" | "calm" | "quiet" | "good" | "loud" | "clipped";

export interface CardReading {
  connected: boolean;
  muted: boolean;
  /** Only zeros arrive: no transmitter, or it is switched off. */
  silent: boolean;
  /** Peak of the louder channel in the last measured window. */
  peak: number | null;
  /** Full scale was reached in the last seconds. */
  clipped: boolean;
  /** How loud the voice is, in the words of the audio monitor. */
  loudness?: string | null;
  loudnessClass?: LoudnessClass | null;
  battery?: BatteryView | null;
}

export const playing = (s: CardStatus) => s === "quiet" || s === "good" || s === "loud" || s === "clipped";

export function statusOf(r: CardReading, held: number): CardStatus {
  if (!r.connected) return "off";
  if (r.muted) return "muted";
  if (r.silent) return "silent";
  if (r.peak === null || held < SOUND_FROM) return "calm";
  if (r.clipped) return "clipped";
  if (held >= LOUD_FROM) return "loud";
  return held >= GOOD_FROM ? "good" : "quiet";
}

/** The audio monitor's word, as a status: normal speech is good. */
const HEARD: Record<LoudnessClass, CardStatus> = { silence: "calm", veryQuiet: "quiet", quiet: "quiet", speech: "good", loud: "loud", veryLoud: "loud" };

type Rgb = [number, number, number];
const GREEN: Rgb = [0x30, 0xd1, 0x58];
const YELLOW: Rgb = [0xff, 0xd6, 0x0a];
const RED: Rgb = [0xff, 0x45, 0x3a];
const GREY: Rgb = [0x9e, 0x9e, 0x9e];
const WHITE: Rgb = [255, 255, 255];

export function colourOf(s: CardStatus): Rgb {
  // Muted is red, as everywhere in MicDeck.
  if (s === "clipped" || s === "muted") return RED;
  if (s === "loud" || s === "quiet") return YELLOW;
  return s === "good" ? GREEN : GREY;
}

const mix = (a: number, b: number, t: number) => a + (b - a) * t;
const blend = (a: Rgb, b: Rgb, t: number): Rgb => [mix(a[0], b[0], t), mix(a[1], b[1], t), mix(a[2], b[2], t)];
const css = (c: Rgb, alpha = 1) => `rgba(${c.map(Math.round).join(",")},${alpha.toFixed(3)})`;
const smooth = (t: number) => {
  t = Math.max(0, Math.min(1, t));
  return t * t * (3 - 2 * t);
};
const stepped = (v: number, levels: number) => Math.round(v * (levels - 1)) / (levels - 1);

/** Lower = less saturated and a little darker. */
function saturate(c: Rgb, intensity: number): Rgb {
  const lum = (0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2]) * 0.6;
  return blend([lum, lum, lum], c, intensity);
}

// Two strokes each (four points), so the marks morph into each other.
type Mark = [number, number][];
const CHECK: Mark = [[6.4, 11.4], [9.6, 14.4], [9.6, 14.4], [15.6, 7.8]];
const BANG: Mark = [[11, 5.8], [11, 9], [11, 9], [11, 12.2]];
const DASH: Mark = [[7, 11], [11, 11], [11, 11], [15, 11]];

/** Motion runs in fixed steps, like the original. */
export const FPS = 30;
/** Seconds without sound until the status says "Ruhig". */
const CALM_AFTER = 5;
/** The value waits at a peak, then sinks: as in MicDeck's window. */
const HOLD_S = 1.2;
const HOLD_FALL = 9;
const FALL = 24;
/** The battery stays this long before the scale's first number takes its place. */
const BATTERY_HOLD = 1.5;
/** The name takes a moment to write itself in, so it stays longer. */
const TITLE_HOLD = 4;

export interface CardLook {
  status: CardStatus;
  /** Shown in place of the status, if there is one. */
  word: string | null;
  textOpacity: number;
  dot: string;
  mark: string;
  bang: number;
  value: string;
  number: number;
  /** The same level, unrounded. */
  db: number;
  fold: number;
  line: number;
  segments: string[];
  titleReveal: number;
  title: number;
  battery: number;
  min: number;
}

export class LevelCard {
  private clock = 0;
  private level = SCALE_MIN - 10;
  private held = SCALE_MIN - 10;
  private heldAt = 0;
  private lastSound = -100;
  private lastPlay: CardStatus = "good";
  private shownLevel = SCALE_MIN - 10;
  private front = -1;
  private beat = 0.5;
  private on = new Array<number>(SEGMENTS).fill(0);
  private markNow: Mark = DASH.map((p) => [...p]);
  private bang = 0;
  private dot = GREY;
  private value = WHITE;
  private number = SCALE_MIN;
  private numberTarget = SCALE_MIN;
  private fold = 1;
  private frame = 0;
  private text: CardStatus = "off";
  private word: string | null = null;
  private textLevel = 1;
  private intro = 99;

  /** The card opens: the name writes itself in, everything else is in place. */
  open(r: CardReading): CardLook {
    this.intro = 0;
    return this.step(r, true);
  }

  /** One step (1/30 s). `instant`: straight to the goal, without motion. */
  step(r: CardReading, instant = false): CardLook {
    const dt = 1 / FPS;
    this.clock += dt;
    const measured = r.connected && !r.muted && !r.silent && r.peak !== null;
    const peak = measured ? r.peak! : SCALE_MIN - 10;
    this.level = Math.max(peak, this.level - FALL * dt);
    if (peak >= this.held) {
      this.held = peak;
      this.heldAt = this.clock;
    } else if (this.clock - this.heldAt > HOLD_S) this.held = Math.max(peak, this.held - HOLD_FALL * dt);
    if (!measured) this.held = this.level = peak;
    if (peak >= SOUND_FROM) this.lastSound = this.clock;

    // Two seconds without sound: what is still held no longer counts.
    const sounding = measured && this.clock - this.lastSound < QUIET_AFTER_S;
    const now = statusOf(r, sounding ? Math.max(this.held, SOUND_FROM) : SCALE_MIN - 10);
    const live = playing(now);
    if (live) this.lastPlay = now;
    // A pause between sentences keeps the status for a few seconds.
    const quiet = this.clock - this.lastSound;
    let shown = now === "calm" && quiet < CALM_AFTER ? this.lastPlay : now;
    // How loud the voice is says the audio monitor, in the same words.
    let word: string | null = null;
    if (r.loudness && r.loudnessClass && (now === "calm" || (live && now !== "clipped"))) {
      word = r.loudness;
      shown = HEARD[r.loudnessClass];
    }
    const k = instant ? 1 : 0.2;

    if (instant) {
      this.text = shown;
      this.word = word;
      this.textLevel = 1;
    } else if (this.word !== word || (!word && this.text !== shown)) {
      this.textLevel = Math.max(0, this.textLevel - 1 / (0.2 * FPS));
      if (this.textLevel <= 0) {
        this.text = shown;
        this.word = word;
      }
    } else this.textLevel = Math.min(1, this.textLevel + 1 / (0.26 * FPS));

    const goal = shown === "good" ? CHECK : playing(shown) ? BANG : DASH;
    this.markNow = this.markNow.map((p, i) => [mix(p[0], goal[i][0], k), mix(p[1], goal[i][1], k)]);
    this.bang = mix(this.bang, goal === BANG ? 1 : 0, k);
    this.dot = blend(this.dot, colourOf(shown), instant ? 1 : 0.16);

    // Four new numbers a second while there is sound; then the last one folds
    // into a line. Sound after that starts with its own number.
    const unfolds = live && this.fold === 1;
    if (live && (instant || unfolds || this.frame++ % 8 === 0)) this.numberTarget = Math.max(SCALE_MIN, Math.min(0, this.held));
    this.number = instant || unfolds || Math.abs(this.numberTarget - this.number) < 1.5 ? this.numberTarget : mix(this.number, this.numberTarget, 0.18);
    const foldGoal = live ? 0 : 1;
    this.fold = instant ? foldGoal : this.fold + Math.sign(foldGoal - this.fold) * Math.min(Math.abs(foldGoal - this.fold), 1 / (0.45 * FPS));
    this.value = blend(this.value, live && now !== "good" ? colourOf(now) : WHITE, k);

    const target = live ? this.level : SCALE_MIN - 10;
    this.shownLevel = instant ? target : mix(this.shownLevel, target, target > this.shownLevel ? 0.25 : 0.1);
    if (!live && this.shownLevel < SCALE_MIN) this.front = -1;
    else {
      // A little give, so it doesn't flip between two segments.
      this.front = Math.max(this.front, 0);
      while (this.front < SEGMENTS - 1 && this.shownLevel > SCALE_MIN + (this.front + 1) * STEP_DB + 0.6) this.front++;
      while (this.front > 0 && this.shownLevel < SCALE_MIN + this.front * STEP_DB - 0.6) this.front--;
    }
    const beatGoal = Math.max(0, Math.min(1, 0.5 + (live ? peak - this.level + 3 : -4) / 8));
    this.beat = mix(this.beat, beatGoal, beatGoal > this.beat ? 0.9 : 0.45);
    const bar = colourOf(live ? now : "good");
    const segments = this.on.map((_, i) => {
      this.on[i] = mix(this.on[i], i <= this.front ? 1 : 0, instant ? 1 : 0.3);
      const intensity = i === this.front ? 0.3 + 0.7 * stepped(this.beat, 4) : i === this.front - 1 ? 0.72 + 0.28 * stepped(this.beat, 5) : 1;
      return css(blend(WHITE, saturate(bar, intensity), this.on[i]), mix(0x24 / 255, 1, this.on[i]));
    });

    this.intro = Math.min(99, this.intro + dt);
    const m = this.markNow.map((p) => p.map((v) => v.toFixed(2)).join(" "));
    return {
      status: this.text,
      word: this.word,
      textOpacity: smooth(this.textLevel),
      dot: css(this.dot),
      mark: `M${m[0]}L${m[1]}M${m[2]}L${m[3]}`,
      bang: smooth(this.bang),
      value: css(this.value),
      number: Math.round(this.number),
      db: this.number,
      fold: Math.max(0.001, 1 - smooth(this.fold / 0.8)),
      line: smooth((this.fold - 0.5) / 0.5),
      segments,
      titleReveal: smooth((this.intro - 0.3) / 0.9) * 1.2 - 0.2,
      title: 1 - smooth((this.intro - TITLE_HOLD) / 0.4),
      battery: 1 - smooth((this.intro - BATTERY_HOLD) / 0.4),
      min: smooth((this.intro - BATTERY_HOLD - 0.25) / 0.45),
    };
  }
}

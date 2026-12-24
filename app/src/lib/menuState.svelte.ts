// What the right-click menu shows, and the look for a newer version.
export type MenuState = {
  /** `null`: no input to mute. */
  muted: boolean | null;
  inputs: { name: string; label: string; current: boolean }[];
};

export type MenuAction = "open" | "mute" | "input" | "download" | "quit" | "close";

export const menu = $state<{ state: MenuState; leaving: boolean }>({ state: { muted: null, inputs: [] }, leaving: false });

/** Is version `a` newer than `b`? "v0.1.52" and "0.1.52" mean the same. */
export function newer(a: string, b: string): boolean {
  const parts = (v: string) => v.replace(/^v/, "").split(".").map((n) => Number.parseInt(n, 10) || 0);
  const [x, y] = [parts(a), parts(b)];
  for (let i = 0; i < Math.max(x.length, y.length); i++) {
    const d = (x[i] ?? 0) - (y[i] ?? 0);
    if (d !== 0) return d > 0;
  }
  return false;
}

const LATEST = "https://api.github.com/repos/Hendrik4K/micdeck/releases/latest";

/** The newest released version. GitHub is only asked when someone clicks the
 *  version line, and learns nothing but that. */
export async function latestVersion(): Promise<string | "offline" | "failed"> {
  let answer: Response;
  try {
    answer = await fetch(LATEST, { headers: { Accept: "application/vnd.github+json" }, signal: AbortSignal.timeout(8000), cache: "no-store", referrerPolicy: "no-referrer" });
  } catch {
    return "offline";
  }
  try {
    const { tag_name } = await answer.json();
    if (answer.ok && typeof tag_name === "string" && /^v?\d+(\.\d+)+$/.test(tag_name)) return tag_name.replace(/^v/, "");
  } catch {
    /* not what GitHub answers normally */
  }
  return "failed";
}

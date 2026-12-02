// Transposing what plays, by semitones (-12 to +12). MIDI notes are moved themselves; audio
// (a reference render, a project's samples) goes through Signalsmith Stretch (MIT,
// https://signalsmith-audio.co.uk/code/stretch/, 1.3.2 in public/signalsmith-stretch.mjs): a
// real pitch shifter (clean lows, sharp attacks, the voice's timbre kept on demand), loaded the
// first time something is transposed. Its sound comes out LAT seconds after it goes in: what
// is played through it is started that much earlier (or its clock read that much later).
// Should it not load, the old two-head worklet (public/pitch-worklet.js) does the job.

export const SMIN = -12;
export const SMAX = 12;
export const clampSemis = (n: number) => Math.max(SMIN, Math.min(SMAX, Math.round(Number.isFinite(n) ? n : 0)));

/** A player whose key can be moved (its control in the player bar). `timbre`: the voice's
 *  timbre kept when transposed (formants), for players that offer it. */
export interface Pitch {
  semis: number;
  setSemis(n: number): void;
  timbre?: boolean;
  setTimbre?(on: boolean): void;
}

/** The shifter's delay, in seconds (its block: 120 ms, the default, best for low notes). */
export const LAT = 0.12;

/** A transposing node: `set(semis, opts)` moves it. `opts.resampled`: semitones the sound
 *  already went up (or down) by being played faster (or slower), taken back here so the speed
 *  changes and the key does not; `opts.timbre`: the voice's timbre kept. `lat`: its delay. */
export interface Shift {
  node: AudioNode;
  lat: number;
  /** "stretch": Signalsmith; "old": the fallback worklet (too rough to undo a speed change). */
  kind: "stretch" | "old";
  set(semis: number, opts?: { resampled?: number; timbre?: boolean }): void;
}

type StretchNode = AudioWorkletNode & { schedule(o: Record<string, unknown>): Promise<unknown>; start(when?: number): Promise<unknown> };
type StretchLib = ((ctx: BaseAudioContext, o?: AudioWorkletNodeOptions) => Promise<StretchNode>) & { moduleUrl?: string };
let lib: Promise<StretchLib | null> | null = null;
function stretchLib(): Promise<StretchLib | null> {
  // from the app's own files (the library's default, a blob: module, is refused by the CSP)
  // a variable: the bundler leaves it to be loaded at run time, as it is in public/
  const url = "/signalsmith-stretch.mjs";
  return (lib ??= import(/* @vite-ignore */ url)
    .then((m) => {
      const S = m.default as StretchLib;
      S.moduleUrl = url;
      return S;
    })
    .catch(() => null));
}

const loaded = new WeakMap<BaseAudioContext, Promise<boolean>>();
/** The old worklet, ready in this context (the fallback). */
function oldReady(ctx: BaseAudioContext): Promise<boolean> {
  let p = loaded.get(ctx);
  if (!p) {
    p = ctx.audioWorklet
      .addModule("/pitch-worklet.js")
      .then(() => true)
      .catch(() => false);
    loaded.set(ctx, p);
  }
  return p;
}
/** Loaded ahead (nothing heard yet), so the first change is quick. */
export function pitchReady(_ctx?: BaseAudioContext) {
  return stretchLib().then((S) => !!S);
}

/** A transposing node, or null when neither shifter could load (the sound goes on as is). */
export async function pitchNode(ctx: AudioContext, semis: number, opts: { resampled?: number; timbre?: boolean } = {}): Promise<Shift | null> {
  const S = await stretchLib();
  if (S) {
    try {
      const n = await S(ctx, { numberOfInputs: 1, numberOfOutputs: 1, outputChannelCount: [2] });
      const set = (s: number, o: { resampled?: number; timbre?: boolean } = {}) => {
        const r = o.resampled ?? 0;
        // without compensation the formants follow the shift: with what the speed already moved,
        // they end where the key is asked (a tape's way); kept, the speed's move is taken back
        // heard when the sound that asks for it comes out (the speed's change goes in now)
        void n.schedule({ output: ctx.currentTime + LAT, semitones: s - r, formantCompensation: !!o.timbre, formantSemitones: o.timbre ? -r : 0, formantBaseHz: 0 });
      };
      set(semis, opts);
      await n.start();
      return { node: n, lat: LAT, kind: "stretch", set };
    } catch {
      /* the old one below */
    }
  }
  if (!(await oldReady(ctx))) return null;
  const n = new AudioWorkletNode(ctx, "pitch-shift", { numberOfInputs: 1, numberOfOutputs: 1, outputChannelCount: [2] });
  const set = (s: number, o: { resampled?: number } = {}) => n.parameters.get("semis")?.setValueAtTime(s - (o.resampled ?? 0), ctx.currentTime);
  set(semis, opts);
  return { node: n, lat: 0.03, kind: "old", set };
}

const SHARP = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
const FLAT = ["C", "Db", "D", "Eb", "E", "F", "Gb", "G", "Ab", "A", "Bb", "B"];
const PC: Record<string, number> = { C: 0, D: 2, E: 4, F: 5, G: 7, A: 9, B: 11 };
/** A key as written in the catalogue ("Fm", "C#m", "Eb", "G minor") moved by semitones, in
 *  the same spelling (flats stay flats), or null when it cannot be read. */
export function transposeKey(key: string, semis: number): string | null {
  const m = /^\s*([A-Ga-g])(#|b|♯|♭)?(.*)$/.exec(key);
  if (!m) return null;
  const acc = m[2] === "#" || m[2] === "♯" ? 1 : m[2] === "b" || m[2] === "♭" ? -1 : 0;
  const pc = (((PC[m[1].toUpperCase()] + acc + semis) % 12) + 12) % 12;
  // the rest as written: "m", " minor", " dorien", nothing
  return (acc < 0 ? FLAT : SHARP)[pc] + m[3];
}

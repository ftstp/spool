// What the screens say about a release: its songs, how far it is, what is left to do.
import type { Release, SongItem } from "./api";
import { t, fmtDate } from "./i18n/index.svelte";

export const KIND_KEYS = ["single", "ep", "lp", "compil"];
/** The kinds with their names in the user's language (built when called: follows a change of language). */
export const kinds = (): [string, string][] => KIND_KEYS.map((k) => [k, t(`releases.kind.${k}`)]);
export const kindLabel = (k: string) => (KIND_KEYS.includes(k) ? t(`releases.kind.${k}`) : k);

// how far a stage is from a finished song
const WEIGHT: Record<string, number> = { draft: 0.15, arrangement: 0.4, mix: 0.7, master: 0.9, done: 1 };
const READY = ["master", "done"];

export function tracks(r: Release, songs: SongItem[]): (SongItem | null)[] {
  const by = new Map(songs.map((s) => [s.id, s]));
  return r.songs.map((id) => (id == null ? null : (by.get(id) ?? null)));
}

export function summary(r: Release, songs: SongItem[]) {
  const list = tracks(r, songs);
  const present = list.filter((s): s is SongItem => !!s);
  const ready = present.filter((s) => READY.includes(s.stage ?? "")).length;
  const progress = present.length ? present.reduce((a, s) => a + (WEIGHT[s.stage ?? ""] ?? 0), 0) / present.length : 0;
  const seconds = present.reduce((a, s) => a + (Number(s.len) || 0), 0);
  const blocked = present.filter((s) => s.sev >= 3).length;
  const noAudio = present.filter((s) => !s.temoin).length;
  const cover =
    r.cover ||
    (r.cover_song != null && songs.find((s) => s.id === r.cover_song)?.cover) || present.find((s) => s.cover)?.cover || null;
  // what is left, the most urgent first
  const todo: string[] = [];
  if (blocked) todo.push(t("releases.todo.blocked", { n: blocked }));
  const late = present.filter((s) => !READY.includes(s.stage ?? ""));
  if (late.length)
    todo.push(
      late.length === 1
        ? t("releases.todo.finishOne", { a: late[0].title })
        : late.length === 2
          ? t("releases.todo.finishTwo", { a: late[0].title, b: late[1].title })
          : t("releases.todo.toFinish", { n: late.length }),
    );
  if (noAudio) todo.push(t("releases.todo.noAudio", { n: noAudio }));
  if (list.length > present.length) todo.push(t("releases.todo.missing", { n: list.length - present.length }));
  return { tracks: list, present, ready, progress, seconds, blocked, cover, todo, count: list.length };
}

/** Days from today to `date` (local days), null without a date. */
export function daysUntil(date: string | null): number | null {
  if (!date) return null;
  const d = new Date(date + "T00:00:00");
  const today = new Date();
  today.setHours(0, 0, 0, 0);
  return Math.round((d.getTime() - today.getTime()) / 86400000);
}

/** "in 12 days", "out today", "released 3 days ago" (dates are local days). */
export function countdown(date: string | null): string {
  const n = daysUntil(date);
  if (n === null) return "";
  if (n === 0) return t("releases.countdown.today");
  if (n === 1) return t("releases.countdown.tomorrow");
  if (n > 0) return t("releases.countdown.in", { n });
  return t("releases.countdown.ago", { n: -n });
}

export const longDate = (date: string | null) =>
  date ? fmtDate(new Date(date + "T00:00:00"), { day: "numeric", month: "long", year: "numeric" }) : "";

export const minutes = (s: number) =>
  s >= 3600
    ? t("releases.hours", { h: Math.floor(s / 3600), m: String(Math.round((s % 3600) / 60)).padStart(2, "0") })
    : t("releases.minutes", { n: Math.round(s / 60) });

/** Titles in natural order ("2 - x" before "10 - y"). */
export const natural = (a: string, b: string) => a.localeCompare(b, "fr", { numeric: true, sensitivity: "base" });

// ---- the production chain of a release: in production, package, ready, delivered, out
export const PHASES = ["prod", "pack", "ready", "delivered", "out"] as const;
export type Phase = (typeof PHASES)[number];

/** "FRAB12600001" from whatever was typed; "" when it is not a whole ISRC. */
export const isrcNorm = (s: string) => s.replace(/[^a-z0-9]/gi, "").toUpperCase();
export const isrcOk = (s: string) => /^[A-Z]{2}[A-Z0-9]{3}\d{7}$/.test(isrcNorm(s));
/** "FR-AB1-26-00001" (as typed when it is not a whole ISRC). */
export function isrcShow(s: string) {
  const n = isrcNorm(s);
  return n.length === 12 ? `${n.slice(0, 2)}-${n.slice(2, 5)}-${n.slice(5, 7)}-${n.slice(7)}` : s;
}

/** What a distributor asks of each track, the first ones read from the song itself (the ISRC
 *  is optional: the distributor gives it on delivery). */
export const PACK_KEYS = ["master", "genre", "bpm", "key", "sacem", "instru"] as const;
export type PackKey = (typeof PACK_KEYS)[number];

export type TrackPackView = { song: SongItem; isrc: string; sacem: boolean; vocals: boolean; missing: PackKey[] };

/**
 * Each present track's package and what it lacks. `instru`: the songs with vocals for which an
 * instrumental render was found (a song with no vocals is its own instrumental).
 */
export function pack(r: Release, songs: SongItem[], instru: Set<number> = new Set()): TrackPackView[] {
  const items = new Map((r.pack ?? []).map((p) => [p.song, p]));
  return tracks(r, songs)
    .filter((s): s is SongItem => !!s)
    .map((song) => {
      const p = items.get(song.id);
      const v = { song, isrc: p?.isrc ?? "", sacem: p?.sacem ?? false, vocals: p?.vocals ?? false };
      const missing: PackKey[] = [];
      if (!READY.includes(song.stage ?? "") && !/master/i.test(song.temoin_rel ?? "")) missing.push("master");
      if (!song.style) missing.push("genre");
      if (!song.tempo) missing.push("bpm");
      if (!song.key) missing.push("key");
      if (!v.sacem) missing.push("sacem");
      if (v.vocals && !instru.has(song.id)) missing.push("instru");
      return { ...v, missing };
    });
}

/** What the release itself lacks for its package (its barcode is optional: often the distributor's). */
export function packMissing(r: Release, s: ReturnType<typeof summary>): string[] {
  const out: string[] = [];
  if (!s.cover) out.push("cover");
  if (!r.date) out.push("date");
  if (!r.artist.trim()) out.push("artist");
  if (!s.count) out.push("tracks");
  return out;
}

/**
 * Where the release is in the chain: out once its date is passed, delivered once marked so,
 * ready when every track is finished and its package complete, package when every track is
 * finished, in production before.
 */
export function phase(r: Release, songs: SongItem[], instru?: Set<number>): Phase {
  const days = daysUntil(r.date);
  if (days !== null && days <= 0) return "out";
  if (r.delivered) return "delivered";
  const s = summary(r, songs);
  if (!s.count || s.ready < s.present.length || s.present.length < s.count) return "prod";
  const p = pack(r, songs, instru);
  return p.every((x) => x.missing.length === 0) && !packMissing(r, s).length ? "ready" : "pack";
}

/** The package as text, one track a line, to paste in a distributor's form or a mail. */
export function packText(r: Release, p: TrackPackView[]): string {
  const head = [r.artist, r.title, kindLabel(r.kind), r.date ?? "", r.upc ? `UPC ${r.upc}` : ""].filter(Boolean).join(" - ");
  const lines = p.map((x, i) =>
    [
      `${i + 1}. ${x.song.title ?? ""}${x.song.ft ? ` (ft. ${x.song.ft})` : ""}`,
      x.isrc ? `ISRC ${isrcShow(x.isrc)}` : "",
      x.song.style ?? "",
      x.song.tempo ? `${Math.round(x.song.tempo)} BPM` : "",
      x.song.key ?? "",
      x.vocals ? "" : t("releases.pack.instrumental"),
    ]
      .filter(Boolean)
      .join(" | "),
  );
  return [head, ...lines].join("\n");
}

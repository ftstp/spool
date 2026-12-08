<script lang="ts">
  // A release's production chain and its package: where it is (in production, package,
  // ready, delivered, out), and per track what a distributor asks (ISRC, SACEM, genre, BPM,
  // key, master, an instrumental for a track with vocals). Most of it is read from the songs;
  // the rest is typed here (the ISRCs come from the distributor). Shown when the setting
  // "production_chain" is on. Every change is saved at once and undone by Ctrl+Z.
  // (Later: a discreet "Send to Fatstep" for those who use Fatstep for Artists would sit by
  // "Copy the package". Nothing of it is shown, and nothing leaves the computer.)
  import * as api from "../api";
  import type { Release } from "../api";
  import type { PackItem } from "../api/bindings/PackItem";
  import { app } from "../state.svelte";
  import { PHASES, isrcNorm, isrcOk, isrcShow, longDate, pack, packMissing, packText, phase, summary } from "../releases";
  import { t } from "../i18n/index.svelte";

  let { r, save }: { r: Release; save: (patch: Partial<Release>) => Promise<void> } = $props();

  // the tracks with vocals: an instrumental render is looked for among their renders
  let instru = $state(new Set<number>());
  const vocalIds = $derived((r.pack ?? []).filter((p) => p.vocals).map((p) => p.song).join(","));
  $effect(() => {
    void app.version;
    const ids = vocalIds ? vocalIds.split(",").map(Number) : [];
    if (!ids.length) return void (instru = new Set());
    Promise.all(
      ids.map((id) =>
        api
          .song(id)
          .then((d) => (d && [...d.temoins, ...d.other_audio].some((c) => /instru/i.test(c.rel.split("/").pop() ?? "")) ? id : null))
          .catch(() => null),
      ),
    ).then((found) => (instru = new Set(found.filter((x): x is number => x !== null))));
  });

  const s = $derived(summary(r, app.songs));
  const rows = $derived(pack(r, app.songs, instru));
  const relMissing = $derived(packMissing(r, s));
  const ph = $derived(phase(r, app.songs, instru));
  const todo = $derived(rows.reduce((a, x) => a + x.missing.length, 0) + relMissing.length);

  // one track's fields changed: the whole package saved (the tracks with nothing are left out)
  function setTrack(song: number, patch: Partial<PackItem>) {
    const items: PackItem[] = rows.map((x) => ({ song: x.song.id, isrc: x.isrc, sacem: x.sacem, vocals: x.vocals }));
    const i = items.findIndex((x) => x.song === song);
    if (i < 0) return;
    items[i] = { ...items[i], ...patch };
    save({ pack: items });
  }
  function setIsrc(song: number, v: string) {
    const n = isrcNorm(v);
    if (n && !isrcOk(n)) app.say(t("releases.pack.isrcBad", { isrc: v.trim() }), { error: true });
    setTrack(song, { isrc: n });
  }
  const allSacem = $derived(rows.length > 0 && rows.every((x) => x.sacem));
  function setAllSacem() {
    const v = !allSacem;
    save({ pack: rows.map((x) => ({ song: x.song.id, isrc: x.isrc, sacem: v, vocals: x.vocals })) });
  }

  // delivered: the day it is marked; out: the release's date (nothing to mark)
  const today = () => {
    const d = new Date();
    return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
  };
  const markDelivered = () => save({ delivered: r.delivered ? null : today() });

  async function copy() {
    try {
      await navigator.clipboard.writeText(packText(r, rows));
      app.say(t("releases.pack.copied"));
    } catch (e) {
      app.say(String(e), { error: true });
    }
  }
</script>

<section class="pack" aria-label={t("releases.pack.title")}>
  <ol class="chain" aria-label={t("releases.pack.chain")}>
    {#each PHASES as p, i}
      <li class:done={PHASES.indexOf(ph) > i} class:now={ph === p} title={t(`releases.phase.${p}Tip`)}>{t(`releases.phase.${p}`)}</li>
    {/each}
  </ol>

  <div class="head">
    <h2>{t("releases.pack.title")}</h2>
    <span class="small" class:muted={!todo} class:warn={todo > 0}>{todo ? t("releases.pack.todo", { n: todo }) : t("releases.pack.complete")}</span>
  </div>
  {#if relMissing.length}
    <p class="small warn">{t("releases.pack.relMissing", { list: relMissing.map((k) => t(`releases.pack.rel.${k}`)).join(", ") })}</p>
  {/if}

  <div class="rel small">
    <label>{t("releases.pack.upc")} <input class="mono" value={r.upc ?? ""} placeholder={t("releases.pack.upcPh")} onchange={(e) => save({ upc: e.currentTarget.value })} /></label>
  </div>

  {#if rows.length}
    <div class="row th small faint" aria-hidden="true">
      <span>{t("releases.page.col.title")}</span><span>{t("releases.pack.isrcCol")}</span>
      <span><button class="link small" title={t("releases.pack.sacemAll")} onclick={setAllSacem}>{t("releases.pack.sacemCol")}</button></span>
      <span>{t("releases.pack.vocals")}</span><span>{t("releases.pack.left")}</span>
    </div>
    {#each rows as x (x.song.id)}
      <div class="row">
        <span class="tt ell" title={x.song.title ?? ""}>{x.song.title}</span>
        <input class="mono" class:bad={!!x.isrc && !isrcOk(x.isrc)} value={x.isrc ? isrcShow(x.isrc) : ""} placeholder={t("releases.pack.isrcPh")}
          aria-label={t("releases.pack.isrcOf", { title: x.song.title ?? "" })} onchange={(e) => setIsrc(x.song.id, e.currentTarget.value)} />
        <input type="checkbox" checked={x.sacem} title={t("releases.pack.sacemTip")} aria-label={t("releases.pack.sacemOf", { title: x.song.title ?? "" })}
          onchange={(e) => setTrack(x.song.id, { sacem: e.currentTarget.checked })} />
        <input type="checkbox" checked={x.vocals} title={t("releases.pack.vocalsTip")} aria-label={t("releases.pack.vocalsOf", { title: x.song.title ?? "" })}
          onchange={(e) => setTrack(x.song.id, { vocals: e.currentTarget.checked })} />
        <span class="small miss">
          {#if x.missing.length}
            {#each x.missing as k}<span class="pill" title={t(`releases.pack.miss.${k}Tip`)}>{t(`releases.pack.miss.${k}`)}</span>{/each}
          {:else}<span class="ok">{t("releases.pack.trackOk")}</span>{/if}
        </span>
      </div>
    {/each}
  {/if}

  <div class="acts">
    <button class="btn sm" disabled={!rows.length} onclick={copy} title={t("releases.pack.copyTip")}>{t("releases.pack.copy")}</button>
    <button class="btn sm" class:on={!!r.delivered} onclick={markDelivered} title={r.delivered ? t("releases.pack.undeliverTip") : t("releases.pack.deliverTip")}>
      {r.delivered ? t("releases.pack.deliveredOn", { date: longDate(r.delivered) }) : t("releases.pack.deliver")}
    </button>
  </div>
</section>

<style>
  .pack { margin-top: 26px; display: flex; flex-direction: column; gap: 8px; }
  .chain { display: flex; gap: 4px; list-style: none; padding: 0; margin: 0 0 6px; flex-wrap: wrap; }
  .chain li { font-size: 12px; padding: 3px 10px; border-radius: 999px; color: var(--faint); background: color-mix(in srgb, var(--line) 50%, transparent); }
  .chain li.done { color: var(--muted); }
  .chain li.now { color: var(--on-accent); background: var(--accent); font-weight: 600; }
  .head { display: flex; align-items: baseline; gap: 12px; }
  h2 { font-size: 15px; margin: 0; }
  p { margin: 0; }
  .warn { color: var(--lost); }
  .rel { display: flex; gap: 16px; align-items: center; flex-wrap: wrap; }
  .rel label { display: inline-flex; gap: 8px; align-items: center; color: var(--muted); }
  .mono { font-family: ui-monospace, monospace; font-size: 12px; }
  .row { display: grid; grid-template-columns: minmax(140px, 1fr) 150px 56px 56px minmax(0, 2fr); gap: 10px; align-items: center; padding: 5px 8px; border-bottom: 1px solid var(--line); }
  .row.th { border-bottom: 0; padding-top: 2px; padding-bottom: 2px; }
  .row input[type="checkbox"] { justify-self: start; }
  .row input.bad { border-color: var(--bad); }
  .tt { font-weight: 600; }
  .ell { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .miss { display: flex; gap: 4px; flex-wrap: wrap; }
  .pill { padding: 1px 7px; border-radius: 4px; background: color-mix(in srgb, var(--lost) 18%, transparent); }
  .ok { color: var(--ok); }
  .acts { display: flex; gap: 8px; margin-top: 6px; flex-wrap: wrap; }
  .btn.on { border-color: var(--accent); background: var(--accent-bg); }
  .link { border: 0; background: none; color: var(--accent); cursor: pointer; padding: 0; }
</style>

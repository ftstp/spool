<script lang="ts">
  // The sidebar's status: one dot, quiet on purpose (the app works in the background, it
  // does not need to be watched).
  //   green          nothing to do, everything is up to date
  //   orange, fading the app is reading projects or listening to sounds
  //   orange, still  work waits (the computer is busy, projects changed with the automatic
  //                  analysis off)
  //   grey           the listening is paused by the user
  //   red            something needs the user (an error): the only state that asks for a look
  // Hover: one sentence. Click: the details (steps, counts, stop). Right-click: the actions.
  import * as api from "../api";
  import { app } from "../state.svelte";
  import { t, fmtNum } from "../i18n/index.svelte";
  import { ago, aboutTime } from "../format";
  import { openMenu, type MenuItem } from "../menu.svelte";

  type Level = "ok" | "work" | "wait" | "paused" | "bad";

  const s = $derived(app.scan);
  const a = $derived(s?.audio);
  // what the listening still has to do (renders, then samples), whether it runs right now or not
  const left = $derived(a && a.enabled && a.ready ? Math.max(0, Number(a.renders) - Number(a.analysed)) + Number(a.samples_todo) + Number(a.samples_rest) : 0);
  const audioErr = $derived(a?.enabled && a.error ? a.error : "");
  const listening = $derived(!!a && (a.downloading || (left > 0 && a.running)));
  const raw = $derived<Level>(
    s?.error || audioErr
      ? "bad"
      : s?.running || app.busy || listening
        ? "work"
        : s?.pending || (left > 0 && !a?.paused)
          ? "wait"
          : left > 0 && a?.paused
            ? "paused"
            : "ok",
  );

  // A quick check lasts a blink and comes often: the dot turns orange only for work that
  // lasts, and stays orange a moment between two steps (no flicker).
  let level = $state<Level>("ok");
  $effect(() => {
    const r = raw;
    if (r === level) return;
    const wait = r === "work" ? 1200 : level === "work" ? 800 : 0;
    if (!wait) {
      level = r;
      return;
    }
    const timer = setTimeout(() => (level = r), wait);
    return () => clearTimeout(timer);
  });

  // the one sentence of the hover: what is going on, in the user's words
  const scanText = $derived(
    !s?.running
      ? ""
      : s.full
        ? s.total
          ? `${t("app.activity.long")} : ${fmtNum(s.done)} / ${fmtNum(s.total)}`
          : t("app.activity.long")
        : t("app.activity.checking"),
  );
  const audioText = $derived.by(() => {
    if (!a || !a.enabled) return "";
    if (audioErr) return t("app.dot.audioError", { error: audioErr });
    if (a.downloading) return t("app.dot.downloading", { pct: a.dl_total ? Math.round((Number(a.dl_done) / Number(a.dl_total)) * 100) : 0 });
    if (!left) return "";
    const state = a.paused ? "paused" : a.running ? (a.live ? "live" : "running") : a.busy_wait ? "busy" : "waiting";
    const eta = a.running && a.eta_s ? ` · ${aboutTime(Number(a.eta_s))}` : "";
    return `${t(`app.activity.audio.${state}`)} : ${t("app.activity.left", { n: fmtNum(left) })}${eta}`;
  });
  const tip = $derived(
    [
      s?.error ? t("app.status.error", { error: s.error }) : "",
      scanText,
      app.busy && !s?.running ? t("app.status.busy") : "",
      s?.pending && !s?.running ? t("app.analyse.pendingTip") : "",
      audioText,
    ]
      .filter(Boolean)
      .join(" · ") || (s?.last ? t("app.status.upToDate", { ago: ago(s.last) }) : t("app.dot.ok")),
  );

  const open = () => (app.audioDetails = !app.audioDetails);
  const act = (p: Promise<unknown>) => p.catch((e) => app.say(String(e), { error: true }));
  function menu(e: MouseEvent) {
    const items: MenuItem[] = [{ label: t("app.dot.details"), run: () => (app.audioDetails = true) }, { sep: true }];
    if (s?.running) items.push({ label: t("app.dot.stop"), run: () => act(api.cancelScan()) });
    else items.push({ label: t("app.dot.analyse"), hint: s?.pending ? t("app.analyse.pending") : undefined, run: () => act(api.analyseNow()) });
    if (a?.enabled && a.ready) items.push({ label: a.paused ? t("app.dot.resume") : t("app.dot.pause"), run: () => act(api.audioPause(!a.paused)) });
    openMenu(e, items, t("app.activity.title"));
  }
</script>

<button class="dotb" aria-expanded={app.audioDetails} aria-label={tip} title={tip} onclick={open} oncontextmenu={menu}>
  <i class="dot {level}"></i>
</button>

<style>
  .dotb { flex: none; width: 28px; height: 28px; display: grid; place-items: center; border: 0; border-radius: var(--r); background: none; padding: 0; cursor: pointer; }
  .dotb:hover { background: color-mix(in srgb, var(--line) 45%, transparent); }
  .dotb:focus-visible { outline: 2px solid var(--ink); outline-offset: 1px; }
  .dot { width: 8px; height: 8px; border-radius: 50%; display: block; transition: background-color .6s ease; }
  .dot.ok { background: color-mix(in srgb, var(--ok) 80%, var(--faint)); }
  .dot.work, .dot.wait { background: var(--s-draft, #c98500); }
  .dot.work { animation: fade 3s ease-in-out infinite; }
  .dot.paused { background: var(--faint); }
  .dot.bad { background: var(--bad); }
  @keyframes fade { 50% { opacity: .3; } }
  @media (prefers-reduced-motion: reduce) { .dot.work { animation: none; } }
</style>

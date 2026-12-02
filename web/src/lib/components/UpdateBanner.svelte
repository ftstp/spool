<script lang="ts">
  // A newer Spool, offered as a small pill at the foot of the sidebar, beside the status dot:
  // hover for the first line of its notes, click for the card (install, Spool restarts; or
  // later). Shown only once the first seconds are over, so the start stays quiet.
  import { updates } from "../update.svelte";
  import { app } from "../state.svelte";
  import { t } from "../i18n/index.svelte";

  let { mini = false }: { mini?: boolean } = $props();
  const u = $derived(updates.info);
  let open = $state(false);
  const tip = $derived(u ? (u.notes ? t("app.update.whatsNew", { notes: u.notes.split("\n")[0] }) : t("app.update.available", { version: u.version })) : "");
</script>

{#if u && !updates.later && !app.quiet}
  <button class="pill" class:mini class:on={open} aria-expanded={open} aria-label={t("app.update.available", { version: u.version })} title={tip} onclick={() => (open = !open)}>
    <svg viewBox="0 0 24 24" width="11" height="11" fill="none" stroke="currentColor" stroke-width="2.6" aria-hidden="true"><path d="M12 19V5M6 11l6-6 6 6" /></svg>{#if !mini}<span>{u.version}</span>{/if}
  </button>
  {#if open}
    <div class="upcard" role="dialog" aria-label={t("app.update.available", { version: u.version })}>
      <button class="x" onclick={() => (open = false)} aria-label={t("common.close")}>✕</button>
      <div class="t"><b>Spool {u.version}</b> {t("app.update.isAvailable")}</div>
      {#if u.notes}<div class="n small">{u.notes.split("\n")[0]}</div>{/if}
      <div class="a">
        <button class="btn sm primary" disabled={updates.installing} onclick={() => updates.install()}>{updates.installing ? t("app.update.downloading") : t("app.update.installRestart")}</button>
        {#if !updates.installing}<button class="link small" onclick={() => { updates.later = true; open = false; }}>{t("app.update.later")}</button>{/if}
      </div>
    </div>
  {/if}
{/if}

<style>
  .pill { flex: none; height: 22px; display: inline-flex; align-items: center; gap: 4px; padding: 0 8px; border: 1px solid var(--line); border-radius: var(--radius); background: none; color: var(--muted); font: inherit; font-size: 11px; font-family: var(--mono); cursor: pointer; }
  .pill.mini { width: 22px; padding: 0; justify-content: center; }
  .pill:hover, .pill.on { color: var(--ink); border-color: var(--faint); }
  .pill:focus-visible { outline: 2px solid var(--ink); outline-offset: 1px; }
  .upcard { position: fixed; left: calc(var(--side) + 10px); bottom: 14px; z-index: 70; width: 300px; max-width: calc(100vw - var(--side) - 24px); padding: 14px 16px; border-radius: var(--radius); border: 1px solid var(--line); background: var(--panel); box-shadow: 0 8px 28px rgba(0, 0, 0, .18); display: flex; flex-direction: column; gap: 8px; font-size: 12.5px; }
  .t { padding-right: 18px; }
  .t b { font-family: var(--mono); }
  .n { color: var(--muted); }
  .a { display: flex; align-items: center; gap: 10px; }
  .link { border: 0; background: none; color: var(--muted); cursor: pointer; padding: 0; text-decoration: underline; }
  .x { position: absolute; top: 8px; right: 8px; border: 0; background: none; color: var(--faint); cursor: pointer; padding: 4px 6px; border-radius: 6px; }
  .x:hover { color: var(--ink); }
  .btn:disabled { opacity: .6; cursor: default; }
</style>

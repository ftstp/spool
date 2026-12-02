<script lang="ts">
  import { songDrag } from "../releaseSuggest.svelte";
  import { dragSource } from "../pdrag.svelte";
  import type { SongItem } from "../api";
  import LiveButton from "./LiveButton.svelte";
  import { ago, bpm } from "../format";
  import Art from "./Art.svelte";
  import Stage from "./Stage.svelte";
  import PlayBtn from "./PlayBtn.svelte";
  import { t } from "../i18n/index.svelte";
  let { song, queue }: { song: SongItem; queue?: import("../player.svelte").SongQueue } = $props();
  const meta = $derived([song.artist, bpm(song.tempo), song.key].filter(Boolean).join(" · "));
</script>

<div class="rcard">
  <div class="art"><Art title={song.title} cover={song.cover} size={44} />{#if song.temoin || song.rel}<span class="pb"><PlayBtn sid={song.id} title={song.title ?? ""} size={30} {queue} project={song.temoin ? "" : song.rel} /></span>{/if}</div>
  <div class="body">
    <a class="t" href="#/song/{song.id}" use:dragSource={songDrag(song.id, song.title)} title={song.title}>{song.title}</a>
    <div class="m">{meta || " "}</div>
    <div class="f"><Stage stage={song.stage} /><span class="faint">{ago(song.mtime)}</span></div>
  </div>
  <span class="live"><LiveButton rel={song.rel} /></span>
</div>

<style>
  .rcard { position: relative; display: flex; gap: 12px; align-items: center; padding: 8px; margin: 0 -8px; border-radius: var(--radius); transition: background-color .15s; min-width: 0; }
  .rcard:hover { background: color-mix(in srgb, var(--ink) 4%, transparent); }
  .art { width: 44px; height: 44px; flex: none; display: grid; }
  .body { min-width: 0; flex: 1; }
  .art { position: relative; }
  .pb { position: absolute; inset: 0; display: grid; place-items: center; z-index: 1; opacity: 0; transition: opacity .15s; border-radius: 6px; background: rgba(0, 0, 0, .35); }
  .rcard:hover .pb, .pb:focus-within, .pb:has(:global(.play.on)) { opacity: 1; }
  .t::after { content: ""; position: absolute; inset: 0; border-radius: inherit; }
  .t { display: block; color: inherit; font-weight: 500; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .m { font-size: 12px; color: var(--muted); font-variant-numeric: tabular-nums; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .f { display: flex; gap: 8px; align-items: center; font-size: 11.5px; margin-top: 3px; }
  .live { z-index: 1; position: absolute; top: 8px; right: 8px; opacity: 0; transition: opacity .15s; }
  .rcard:hover .live, .live:focus-within { opacity: 1; }
</style>

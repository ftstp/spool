<script lang="ts">
  // A song's picture: its cover when it has one, else a small waveform drawn from its title
  // (always the same for a title), on a quiet tint of its own: something to recognise it by,
  // without a coloured letter.
  import { mediaUrl, thumbUrl } from "../api";
  import { hue } from "../format";
  let { title, cover, size = 52, radius = 6 }: { title: string | null; cover?: string | null; size?: number | string; radius?: number } = $props();
  // one corner size across the app: a cover is never rounder than 6 px
  const r = $derived(Math.min(radius, 6));
  // a thumbnail the size it is shown (a cover of 3000 px held 36 MB of memory to fill 52 px),
  // in a few sizes so few are made; the picture itself if no thumbnail can be made of it
  const px = $derived(typeof size === "number" ? size * (typeof devicePixelRatio === "number" ? devicePixelRatio : 1) : 600);
  const bucket = $derived(px <= 128 ? 128 : px <= 256 ? 256 : 512);
  let full = $state(false);
  const url = $derived(cover ? (full || /\.gif$/i.test(cover) ? mediaUrl(cover) : thumbUrl(cover, bucket)) : "");
  let broken = $state(false);
  // a new picture gets its chance again
  $effect(() => {
    void cover;
    broken = false;
    full = false;
  });
  const failed = () => (full ? (broken = true) : (full = true));

  // the bars: heights from the title, under an envelope that rises then falls like a track
  const N = 9;
  const bars = $derived.by(() => {
    let s = [...String(title ?? "")].reduce((a, c) => (a * 33 + c.charCodeAt(0)) >>> 0, 5381) || 1;
    const out: number[] = [];
    for (let i = 0; i < N; i++) {
      s = (s * 1103515245 + 12345) >>> 0;
      const env = 0.45 + 0.55 * Math.sin((Math.PI * (i + 0.5)) / N);
      out.push(Math.max(0.14, env * (0.35 + ((s >>> 8) % 1000) / 1540)));
    }
    return out;
  });
</script>

<div class="art" style:width={typeof size === "number" ? size + "px" : size} style:border-radius="{r}px" style="--h:{hue(title ?? '')}">
  {#if url && !broken}<img src={url} alt="" loading="lazy" decoding="async" onerror={failed} />
  {:else}
    <svg viewBox="0 0 24 24" aria-hidden="true">
      {#each bars as b, i (i)}<rect x={3.1 + i * 2.1} y={12 - b * 7.5} width="1.15" height={b * 15} rx=".55" />{/each}
    </svg>
  {/if}
</div>

<style>
  .art { aspect-ratio: 1; flex: none; overflow: hidden; display: grid; place-items: center;
    background: color-mix(in srgb, hsl(var(--h) 32% 50%) 16%, var(--panel2)); }
  img { width: 100%; height: 100%; object-fit: cover; display: block; }
  svg { width: 100%; height: 100%; display: block; }
  rect { fill: color-mix(in srgb, hsl(var(--h) 38% 62%) 65%, var(--muted)); }
</style>

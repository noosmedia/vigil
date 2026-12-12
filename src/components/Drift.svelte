<script lang="ts">
  // Zwei Tiefenebenen mit versetzten Wellen. Nur die Ebenen bewegen sich.
  import { seeded } from './scene'
  const rnd = seeded(396)
  const dust = Array.from({ length: 136 }, () => ({ x: rnd()*1200, y: rnd()*480, r: rnd()*1.5 }))
  function curve(n: number) {
    return `M-50 ${380+n*100} C210 ${242+n*390} 298 ${568-n*72} 526 ${311+n*158}
      S790 ${414-n*13} 982 ${304+n*80} S1150 ${88+n*218} 1280 ${121+n*274}`
  }
</script>

<svg viewBox="0 0 1200 480" preserveAspectRatio="none" fill="none" aria-hidden="true">
  {#each dust as d}
    <circle cx={d.x} cy={d.y} r={d.r} opacity={d.r*.38} fill="currentColor"/>
  {/each}
  <g stroke="currentColor" stroke-linecap="round" class="back">
    {#each Array(26) as _, i}
      <path d={curve(i/25)} opacity={.055 + .19 * (1-i/25)} stroke-width=".8"/>
    {/each}
  </g>
  <g stroke="currentColor" stroke-linecap="round" class="front">
    {#each Array(43) as _, i}
      <path d={curve(i/42)} stroke-dasharray=".1 {5 + i*.12}" opacity={.72-i*.014} stroke-width={1.4+i*.017}/>
    {/each}
  </g>
</svg>

<style>
  svg { position: absolute; inset: 0; width: 100%; height: 100%; }
  .back { color: rgb(var(--haze)); transform: translateY(-30px); animation: shift 14s ease-in-out infinite alternate; }
  .front { animation: shift 11s ease-in-out infinite alternate-reverse; }
  @keyframes shift { to { transform: translate(-22px, 20px); } }
</style>

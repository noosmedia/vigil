<script lang="ts">
  import type { Look } from '../lib/types'
  import type { Status } from '../lib/store.svelte'
  import { seeded, shieldPath } from './scene'

  let { look, status = 'safe', pulse = 0 }: { look: Look; status?: Status; pulse?: number } = $props()
  const id = $props.id()
  const rand = seeded(520)
  const stars = Array.from({ length: 90 }, () => ({ x: rand() * 440, y: rand() * 440, r: rand() * 1.4 }))
  const warning = $derived(status === 'threat' || status === 'warn')
</script>

<svg viewBox="0 0 440 440" aria-hidden="true" fill="none" stroke="currentColor">
  <defs>
    <linearGradient id="{id}-edge" x1="0" x2=".8" y1="0" y2="1">
      <stop stop-color="white" />
      <stop offset=".21" stop-color="currentColor" />
      <stop offset=".4" stop-color="white" />
      <stop offset=".58" stop-color="currentColor" stop-opacity=".45" />
      <stop offset=".86" stop-color="currentColor" />
      <stop offset="1" stop-color="white" />
    </linearGradient>
    <linearGradient id="{id}-pane" x1=".15" y1="0" x2=".74" y2="1">
      <stop stop-color="currentColor" stop-opacity=".72" />
      <stop offset=".33" stop-color="currentColor" stop-opacity=".36" />
      <stop offset=".72" class="haze" stop-color="currentColor" stop-opacity=".36" />
      <stop offset="1" stop-color="currentColor" stop-opacity=".6" />
    </linearGradient>
    <radialGradient id="{id}-light">
      <stop stop-color="currentColor" stop-opacity=".32" />
      <stop offset="1" stop-color="currentColor" stop-opacity="0" />
    </radialGradient>
    <path id="{id}-shield" d={shieldPath} />
    <path id="{id}-layer" d="M209 128 Q220 122 231 128 L375 211 Q390 220 375 229 L231 312 Q220 318 209 312 L65 229 Q50 220 65 211Z" />
  </defs>

  <circle cx="220" cy="220" r="220" fill="url(#{id}-light)" stroke="none" />
  {#each stars as star}
    <circle cx={star.x} cy={star.y} r={star.r} fill="currentColor" opacity={star.r * .46} stroke="none" />
  {/each}
  {#if pulse}
    {#key pulse}<circle cx="220" cy="220" r="200" class="ping" />{/key}
  {/if}

  {#snippet symbol()}
    <g class="symbol" stroke-linecap="round" stroke-linejoin="round" stroke-width="15">
      {#if warning}
        <path d="M220 166V222 M220 256v1"/>
      {:else if status === 'safe'}
        <path class="check" pathLength="1" d="M174 216 207 248 270 182" />
      {:else}
        <circle cx="220" cy="220" r="31" stroke-dasharray="138 57" class="turn" />
      {/if}
    </g>
  {/snippet}

  {#if look === 'feld'}
    <circle cx="220" cy="220" r="184" opacity=".23"/>
    <circle cx="220" cy="220" r="166" opacity=".45" stroke-dasharray="1 9" stroke-width="3"/>
    <g class="turn">
      <circle cx="220" cy="220" r="184" stroke-dasharray="80 295 165 616" opacity=".8"/>
      <circle cx="404" cy="220" r="4" fill="currentColor" class="shine"/>
      <circle cx="136" cy="56.3" r="3" fill="currentColor" class="shine"/>
    </g>
    <g class="float">
      <use href="#{id}-shield" class="shine" fill="var(--bg)" stroke-width="5"/>
      <use href="#{id}-shield" fill="url(#{id}-pane)" stroke="url(#{id}-edge)" stroke-width="5"/>
      <use href="#{id}-shield" transform="translate(22 22) scale(.9)" fill="url(#{id}-pane)" stroke-width="1.4"/>
      <path d="M220 110 220 330 Q135 283 127 216 V146 Q181 135 220 110" fill="currentColor" opacity=".13"/>
      <path d="M127 146 Q177 136 220 110 Q266 137 313 146 L220 218Z" fill="white" opacity=".08"/>
      <path d="M127 146 220 218 313 146 M220 110V330" opacity=".23"/>
      <path d="M121 190V149Q121 141 130 140L159 134 M317 219Q310 281 237 326" stroke="white" stroke-width="2" opacity=".7"/>
      {@render symbol()}
    </g>
  {:else if look === 'orbit'}
    {#each [65, 98, 134, 174, 193] as r, i}
      <circle cx="220" cy="220" {r} opacity={i === 4 ? .8 : .35} stroke-width={i === 4 ? 6 : 1} stroke-dasharray={i === 4 ? '1 8.47' : 'none'}/>
    {/each}
    <path d="M22 220H418M220 22V418M81 81 359 359M81 359 359 81" opacity=".22"/>
    <g class="turn sweep">
      {#each Array(60) as _, i}
        <path d="M220 220 218 46H222Z" transform="rotate({-i * 1.25} 220 220)" fill="currentColor" stroke="none" opacity={.55 * (1-i/60)**2}/>
      {/each}
      <path d="M220 220V45" class="shine" stroke-width="2"/>
    </g>
    {#each [[100,160],[288,290],[285,90],[141,345]] as [x,y]}
      <circle cx={x} cy={y} r="5" class="shine" fill="currentColor"/>
      <circle cx={x} cy={y} r="10" opacity=".55"/>
    {/each}
    <circle cx="220" cy="220" r="65" fill="var(--bg)" />
    <g transform="translate(66 66) scale(.7)">{@render symbol()}</g>
  {:else if look === 'terminal'}
    {#each Array(11) as _, i}
      <path d="M28 {90+i*26}H412" stroke-dasharray="2 5" opacity=".22"/>
    {/each}
    <path d="M25 117V87H55 M385 87H415V117 M25 323V353H55 M385 353H415V323" stroke-width="2"/>
    {#each Array(65) as _, i}
      {@const h = (16 + 86 * Math.exp(-(((i-32)/16)**2))) * (.32 + .68 * Math.cos(i*.28)**2)}
      <path d="M{28+i*6} {220-h}v{2*h}" class="signal" style="animation-delay: {-i*.12}s" stroke="currentColor" stroke-width="3.7" stroke-linecap="round"/>
    {/each}
    <path d="M25 220H415" opacity=".8" class="shine"/>
  {:else}
    <path d="M60 106V320 M380 106V320 M220 35V409 M20 220H420" stroke-dasharray="3 7" opacity=".5"/>
    {#each [86,43,0,-43,-86] as dy, i}
      <g transform="translate(0 {dy})">
        <g class="layer" style="animation-delay: {-i*.4}s">
          <use href="#{id}-layer" transform="translate(0 10)" fill="var(--bg)" opacity=".8"/>
          <use href="#{id}-layer" fill="var(--bg)"/>
          <use href="#{id}-layer" fill="url(#{id}-pane)" stroke="url(#{id}-edge)" stroke-width="2.5"/>
          {#each [0,1,2] as j}
            <circle cx={344-j*10} cy={251+j*5.7} r="2" fill="currentColor" class="shine"/>
          {/each}
          {#if i === 4}
            <g transform="translate(0 80) scale(1 .64)">{@render symbol()}</g>
          {/if}
        </g>
      </g>
    {/each}
  {/if}
</svg>

<style>
  svg { display: block; width: 100%; height: 100%; overflow: visible; }
  .haze { stop-color: rgba(var(--haze, var(--glow-rgb, var(--safe-rgb))), .5); }
  .shine { filter: drop-shadow(0 0 5px currentColor) drop-shadow(0 0 11px currentColor); }
  :global([data-theme='light']) .shine { filter: drop-shadow(0 3px 6px rgba(0,0,0,.12)); }
  .symbol { stroke: white; filter: drop-shadow(0 2px 6px rgba(0,0,0,.24)) drop-shadow(0 0 10px currentColor); }
  :global([data-theme='light']) .symbol { stroke: var(--text); filter: none; }
  .check { stroke-dasharray: 1; animation: draw .65s .2s var(--ease-out) backwards; }
  .float { animation: hover 6s ease-in-out infinite; }
  .turn { transform-origin: 220px 220px; animation: spin 34s linear infinite; }
  .sweep { animation-duration: 7s; }
  .symbol .turn { animation-duration: 2s; }
  .layer { animation: hover 4s ease-in-out infinite; }
  .signal { transform-origin: 220px 220px; animation: wave 3s ease-in-out infinite; }
  .ping { opacity: 0; transform-origin: center; animation: echo 1.4s ease-out; }
  @keyframes echo { from { opacity: 1; transform: scale(.3); } }
  @keyframes draw { from { stroke-dashoffset: 1; } }
  @keyframes hover { 50% { transform: translateY(-7px); } }
  @keyframes spin { to { transform: rotate(360deg); } }
  @keyframes wave { 50% { transform: scaleY(.35); opacity: .48; } }
</style>


<script lang="ts">
  import { app } from '../lib/store.svelte'

  const id = $props.id()
  const status = $derived(app.status)
  const job = $derived(app.job)
  const running = $derived(status === 'scanning' || status === 'counting' || status === 'busy')
  const progress = $derived(status === 'scanning' && job && job.total > 0
    ? Math.min(1, job.scanned / job.total) : null)
</script>

<svg class="mark {status}" class:running viewBox="0 0 128 128" aria-hidden="true">
  <defs>
    <linearGradient id="{id}-case" x1="0" y1="0" x2=".28" y2="1">
      <stop stop-color="#20373f"/>
      <stop offset=".48" stop-color="#0e1c26"/>
      <stop offset="1" stop-color="#050c13"/>
    </linearGradient>
    <radialGradient id="{id}-halo">
      <stop stop-color="currentColor" stop-opacity=".55"/>
      <stop offset="1" stop-color="currentColor" stop-opacity="0"/>
    </radialGradient>
    <linearGradient id="{id}-arc" x1="0" y1=".9" x2=".86" y2=".1">
      <stop stop-color="currentColor" stop-opacity=".75"/>
      <stop offset=".44" stop-color="currentColor"/>
      <stop offset="1" stop-color="#fff"/>
    </linearGradient>
    <radialGradient id="{id}-iris" cx=".35" cy=".24" r=".78">
      <stop stop-color="white"/>
      <stop offset=".6" stop-color="currentColor"/>
      <stop offset="1" stop-color="currentColor" stop-opacity=".8"/>
    </radialGradient>
  </defs>

  <rect x="4" y="4" width="120" height="120" rx="29" fill="url(#{id}-case)" stroke="#425866" stroke-width="2"/>
  <circle cx="64" cy="64" r="52" fill="url(#{id}-halo)"/>
  <g fill="none" stroke-width="10" stroke-linecap="round">
    {#if progress !== null}
      <circle cx="64" cy="64" r="39" stroke="#51636e"/>
      <circle class="progress" cx="64" cy="64" r="39" stroke="url(#{id}-arc)" transform="rotate(-90 64 64)"
        pathLength="100" stroke-dasharray="{100 * progress} 101" opacity={progress ? 1 : 0}/>
    {:else}
      <g class="ring">
        <circle cx="64" cy="64" r="39" transform="rotate(-51 64 64)" pathLength="100"
          stroke="url(#{id}-arc)" stroke-dasharray="78 22"/>
        <circle class="glint" cx="64" cy="64" r="39" transform="rotate(-51 64 64)" pathLength="100"
          stroke="white" stroke-dasharray="5 100" opacity="0"/>
      </g>
    {/if}
  </g>
  {#if status === 'paused'}
    <path d="M55 51v26 M73 51v26" stroke="currentColor" stroke-width="9" stroke-linecap="round"/>
  {:else}
    <circle class="iris" cx="64" cy="64" r="15" fill="url(#{id}-iris)"/>
  {/if}
</svg>

<style>
  .mark {
    display: block;
    width: 40px;
    height: 40px;
    color: var(--safe);
    transition: color .35s;
  }
  /* Das Gehäuse ist auch im hellen Modus dunkel. */
  :global([data-theme='light']) .mark { color: #57f7cb; }
  .mark.warn, .mark.paused { color: #ffca54; }
  .mark.threat { color: #ff625d; }
  .mark.setup, .mark.loading { color: #a5b8c5; }
  .ring, .iris { transform-origin: 64px 64px; }
  .iris { animation: pulse 5s ease-in-out infinite; }
  .glint { animation: glint 6s ease-in-out infinite; filter: drop-shadow(0 0 6px currentColor); }
  .mark:hover .ring { animation: turn .9s var(--ease-out); }
  .running .ring { animation: turn 2.4s linear infinite; }
  .running .iris { animation-duration: 2.4s; }
  .progress { transition: stroke-dasharray .45s var(--ease-out); }
  .threat .iris { animation-duration: 1.8s; }
  .paused .glint, .running .glint { animation: none; }
  @keyframes turn { to { transform: rotate(360deg); } }
  @keyframes pulse {
    0%, 60%, 100% { transform: scale(1); }
    80% { transform: scale(1.23); }
  }
  @keyframes glint {
    0%, 58% { opacity: 0; stroke-dashoffset: 0; }
    69% { opacity: .8; }
    86%, 100% { opacity: 0; stroke-dashoffset: -73; }
  }
</style>

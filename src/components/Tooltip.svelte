<script lang="ts">
  import { onMount } from 'svelte'

  const id = $props.id()
  let tip: HTMLDivElement

  // Ein Hinweis für die ganze App, auch über geöffneten Menüs.
  onMount(() => {
    let owner: HTMLElement | null = null
    let timer: number
    const changes = new MutationObserver(() => {
      if (!owner?.isConnected || !owner.dataset.tip) hide()
      else if (owner.dataset.tip !== tip.textContent) show()
    })

    function hide() {
      clearTimeout(timer)
      changes.disconnect()
      if (tip.matches(':popover-open')) tip.hidePopover()
      if (owner?.getAttribute('aria-describedby') === id) owner.removeAttribute('aria-describedby')
      owner = null
    }

    function show() {
      if (!owner?.isConnected || !owner.dataset.tip || !owner.getClientRects().length) return hide()
      const box = owner.getBoundingClientRect()
      tip.textContent = owner.dataset.tip
      if (!tip.matches(':popover-open')) tip.showPopover()
      const x = box.left + box.width / 2
      const left = Math.max(10, Math.min(x - tip.offsetWidth / 2, innerWidth - tip.offsetWidth - 10))
      const below = box.top < tip.offsetHeight + 20
      const top = below ? box.bottom + 10 : box.top - tip.offsetHeight - 10
      tip.style.left = left + 'px'
      tip.style.top = Math.max(8, Math.min(top, innerHeight - tip.offsetHeight - 8)) + 'px'
      tip.style.setProperty('--tip-x', Math.max(12, Math.min(x - left, tip.offsetWidth - 12)) + 'px')
      tip.classList.toggle('below', below)
      if (!owner.hasAttribute('aria-describedby') && owner.ariaLabel !== owner.dataset.tip) {
        owner.setAttribute('aria-describedby', id)
      }
      changes.observe(owner, { attributes: true, attributeFilter: ['data-tip'] })
      changes.observe(document.body, { childList: true, subtree: true })
    }

    function enter(event: PointerEvent | FocusEvent) {
      if (!(event.target instanceof Element)) return
      if (event instanceof PointerEvent && event.pointerType === 'touch') return
      if (event.type === 'focusin' && !event.target.matches(':focus-visible')) return
      const next = event.target.closest<HTMLElement>('[data-tip]')
      if (next === owner) return
      hide()
      if (!next?.dataset.tip) return
      owner = next
      timer = window.setTimeout(show, event.type === 'focusin' ? 100 : 350)
    }

    function leave(event: PointerEvent | FocusEvent) {
      if (event.relatedTarget instanceof Node && owner?.contains(event.relatedTarget)) return
      hide()
    }

    const events = new AbortController()
    const options = { signal: events.signal, capture: true }
    document.addEventListener('pointerover', enter, options)
    document.addEventListener('pointerout', leave, options)
    document.addEventListener('focusin', enter, options)
    document.addEventListener('focusout', leave, options)
    document.addEventListener('keydown', e => { if (e.key === 'Escape') hide() }, options)
    document.addEventListener('pointerdown', hide, options)
    document.addEventListener('scroll', hide, options)
    window.addEventListener('blur', hide, options)
    window.addEventListener('resize', hide, options)
    return () => { hide(); events.abort() }
  })
</script>

<div bind:this={tip} {id} popover="manual" role="tooltip"></div>

<style>
  [role='tooltip'] {
    position: fixed;
    inset: auto;
    margin: 0;
    overflow: visible;
    pointer-events: none;
    max-width: min(360px, calc(100vw - 20px));
    white-space: pre-line;
    text-align: center;
    overflow-wrap: anywhere;
    padding: 8px 12px;
    background: var(--bg-raised);
    color: var(--text);
    border: 1px solid rgba(var(--safe-rgb), .42);
    border-radius: 10px;
    box-shadow: var(--shadow);
    font: 550 13px/1.4 var(--font-body);
  }
  [role='tooltip']:popover-open { animation: hint .14s var(--ease-out); }
  [role='tooltip']::before {
    content: '';
    position: absolute;
    left: var(--tip-x);
    bottom: -5px;
    width: 8px;
    height: 8px;
    background: inherit;
    border-right: inherit;
    border-bottom: inherit;
    transform: translateX(-50%) rotate(45deg);
  }
  [role='tooltip']:global(.below)::before { top: -5px; bottom: auto; transform: translateX(-50%) rotate(225deg); }
  @keyframes hint { from { opacity: 0; transform: translateY(3px); } }
</style>

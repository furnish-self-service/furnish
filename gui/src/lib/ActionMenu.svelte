<script lang="ts">
  // The ⋯ button of an app's or kit's page, with its less common actions as plain buttons.
  import type { Snippet } from 'svelte';
  import { t } from './i18n.svelte';

  let { children }: { children: Snippet } = $props();
  const id = $props.id();
  let open = $state(false);
  let toggle: HTMLButtonElement;

  // Any click closes it: outside, or on an action, whose own handler ran before.
  function closeOnClick(event: MouseEvent) {
    if (!toggle.contains(event.target as Node)) open = false;
  }
  function closeOnEscape(event: KeyboardEvent) {
    if (!open || event.key !== 'Escape') return;
    open = false;
    toggle.focus();
  }
</script>

<svelte:window onclick={closeOnClick} onkeydown={closeOnEscape} />

<div class="menu">
  <button class="toggle" bind:this={toggle} aria-label={t('common.moreActions')} title={t('common.moreActions')}
    aria-expanded={open} aria-controls={id} onclick={() => (open = !open)}>
    <svg viewBox="0 0 20 20" aria-hidden="true"><circle cx="4" cy="10" r="1.7" /><circle cx="10" cy="10" r="1.7" /><circle cx="16" cy="10" r="1.7" /></svg>
  </button>
  {#if open}<div class="items" {id}>{@render children()}</div>{/if}
</div>

<style>
  .menu { position: relative; }
  .toggle {
    display: grid;
    place-items: center;
    width: 2.75rem;
    height: 2.75rem;
    padding: 0;
    border: 0;
    border-radius: 10px;
    background: none;
    color: var(--ink);
    cursor: pointer;
  }
  .toggle:hover, .toggle[aria-expanded='true'] { background: var(--hover); }
  svg { width: 1.25rem; fill: currentColor; }
  .items {
    position: absolute;
    z-index: 2;
    top: calc(100% + .35rem);
    right: 0;
    display: grid;
    width: max-content;
    min-width: 12rem;
    max-width: 18rem;
    padding: .35rem;
    border: 1px solid var(--line-strong);
    border-radius: 12px;
    background: var(--surface);
    box-shadow: var(--shadow-raised);
  }
  .items :global(button) {
    min-height: 2.5rem;
    padding: .4rem .75rem;
    border: 0;
    border-radius: 8px;
    background: none;
    color: var(--ink);
    font: 500 .9rem var(--font-body);
    text-align: start;
    cursor: pointer;
  }
  .items :global(button:hover:not(:disabled)) { background: var(--hover); }
  .items :global(button.remove) { color: var(--danger); }
  .items :global(button:disabled) { cursor: default; }
  .items :global(p) {
    margin: 0;
    padding: 0 .75rem .5rem;
    color: var(--muted);
    font-size: .82rem;
    line-height: 1.4;
  }
</style>

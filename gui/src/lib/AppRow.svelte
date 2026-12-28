<script lang="ts">
  // One app in a list on a page: a dependency, or an app of a kit. A checkbox only shows where
  // there is something to choose; otherwise `state` says why there isn't.
  import type { Snippet } from 'svelte';
  import type { AppInfo } from './api';
  import AppIcon from './AppIcon.svelte';

  let { app, name, state = '', checked = false, locked = false, muted = false, onchange, description, action }: {
    app?: AppInfo;
    name: string;
    state?: string;
    checked?: boolean;
    locked?: boolean;
    muted?: boolean;
    onchange: (on: boolean) => void;
    description: Snippet;
    action?: Snippet;
  } = $props();
</script>

<li class:muted>
  <svelte:element this={locked ? 'div' : 'label'} class="app">
    {#if app}<AppIcon {app} size={32} />{/if}
    <span class="text">
      <span class="name">{name}</span>
      <span class="desc">{@render description()}</span>
    </span>
    {#if state}<span class="state">{state}</span>{/if}
    {#if !locked}<input type="checkbox" {checked} onchange={(e) => onchange(e.currentTarget.checked)} />{/if}
  </svelte:element>
  {@render action?.()}
</li>

<style>
  li { display: flex; align-items: center; gap: 1rem; padding: .75rem 1.25rem; }
  li.muted { opacity: .55; }
  .app { flex: 1; min-width: 0; display: flex; align-items: center; gap: .85rem; }
  label { cursor: pointer; }
  .text { flex: 1; display: grid; min-width: 0; overflow-wrap: anywhere; }
  .name { font-weight: 600; }
  .desc { color: var(--muted); font-size: var(--help-size); line-height: 1.45; }
  .state { flex: none; max-width: 40%; color: var(--ink-soft); font-size: var(--help-size); text-align: end; }
  input { flex: none; width: 1.125rem; height: 1.125rem; margin: 0; accent-color: var(--accent); }
</style>

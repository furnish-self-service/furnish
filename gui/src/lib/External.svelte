<script lang="ts">
  // An app installed outside furnish: furnish leaves it to what installed it, so instead of
  // Uninstall it shows the package to remove from the NixOS or Home Manager configuration, or
  // where the program is.
  import type { External } from './api';
  import { externalNote } from './state.svelte';
  import { t } from './i18n.svelte';

  let { external }: { external: External } = $props();
  const snippet = $derived(external.options?.length ? external.options.join('\n') : external.by === 'other' ? (external.path ?? external.package) : `pkgs.${external.package}`);
  let copied = $state(false);

  async function copy() {
    await navigator.clipboard.writeText(snippet);
    copied = true;
    setTimeout(() => (copied = false), 1500);
  }
</script>

<div class="external">
  <p>{externalNote(external)}</p>
  <div class="snippet">
    <code>{snippet}</code>
    <button class="secondary" onclick={copy}>{copied ? t('common.copied') : t('common.copy')}</button>
  </div>
</div>

<style>
  .external {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 0.75rem;
    margin-bottom: 1.5rem;
    padding: 1rem 1.15rem;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--surface);
    font-size: 0.92rem;
    line-height: 1.5;
    color: var(--ink-soft);
  }
  p {
    margin: 0;
  }
  .snippet {
    display: flex;
    flex-wrap: wrap;
    gap: 0.65rem;
    align-items: center;
  }
  code {
    white-space: pre-wrap;
    max-width: 100%;
    overflow-wrap: anywhere;
    padding: 0.4rem 0.65rem;
    border-radius: 6px;
    background: var(--hover);
    font: 0.85rem/1.5 var(--font-mono);
    color: var(--ink);
  }
  button {
    flex: none;
    padding: 0.4rem 0.75rem;
    font-size: 0.85rem;
  }
</style>

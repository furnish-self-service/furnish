<script lang="ts">
  // The one place on an app's or kit's page for its state and what to do about it. Everything
  // else to know or set about that state goes below as `rows`, one element each.
  import type { Snippet } from 'svelte';

  let { tone, title, note, progress, actions, rows }: {
    tone: 'ok' | 'attention' | 'danger' | 'busy' | 'idle';
    title: string;
    note?: string;
    /** The step an operation is at. */
    progress?: { n: number; total: number };
    actions?: Snippet;
    rows?: Snippet;
  } = $props();
</script>

<div class="status-card">
  <div class="main">
    <div class="state">
      <span class="dot" data-tone={tone} aria-hidden="true"></span>
      <div class="text" role="status">
        <p class="status">{title}</p>
        {#if note}<p class="note">{note}</p>{/if}
      </div>
    </div>
    <div class="actions">{@render actions?.()}</div>
  </div>
  {#if progress?.total}
    <!-- Halfway into the current step: how far it really is isn't known. -->
    <progress max={progress.total} value={progress.n - 0.5} aria-label={title}></progress>
  {/if}
  <div class="rows">{@render rows?.()}</div>
</div>

<style>
  .status-card {
    margin-top: 1.75rem;
    border: 1px solid var(--line-strong);
    border-radius: var(--radius);
    background: var(--surface);
    box-shadow: var(--shadow);
  }
  .main { display: flex; flex-wrap: wrap; align-items: center; gap: .85rem 1.25rem; padding: 1.1rem 1.25rem; }
  .state { flex: 1 1 15rem; display: flex; gap: .75rem; min-width: 0; }
  .dot { flex: none; width: .625rem; height: .625rem; margin-top: .45rem; border-radius: 50%; background: var(--muted); }
  .dot[data-tone='ok'] { background: var(--ok); }
  .dot[data-tone='busy'] { background: var(--accent); }
  .dot[data-tone='attention'] { background: var(--highlight); }
  .dot[data-tone='danger'] { background: var(--danger); }
  .text { min-width: 0; overflow-wrap: anywhere; }
  .text p { margin: 0; line-height: 1.45; }
  .status { font-weight: 600; }
  .note { color: var(--muted); font-size: var(--help-size); }
  .note::first-letter { text-transform: uppercase; }
  .actions { display: flex; flex-wrap: wrap; gap: .6rem; }
  .actions:empty { display: none; }
  .actions :global(button) { min-height: 2.75rem; }
  progress {
    display: block;
    width: calc(100% - 2.5rem);
    height: .375rem;
    margin: 0 1.25rem 1.1rem;
    border: 0;
    border-radius: 99px;
    overflow: hidden;
    background: var(--line);
    appearance: none;
  }
  progress::-webkit-progress-bar { background: var(--line); }
  progress::-webkit-progress-value { background: var(--accent); }
  .rows > :global(*) {
    margin: 0;
    padding: .85rem 1.25rem;
    border-top: 1px solid var(--line);
    color: var(--ink-soft);
    font-size: .92rem;
    line-height: 1.45;
    overflow-wrap: anywhere;
  }
  /* A row's text with its button. */
  .rows :global(.offer) { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: .75rem 1.25rem; }
  .rows :global(.offer > span) { flex: 1 1 14rem; }
</style>

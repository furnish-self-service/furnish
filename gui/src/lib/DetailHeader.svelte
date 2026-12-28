<script lang="ts">
  // The top of an app's or kit's page: back, the ⋯ menu (`menu`: its actions), then what it is.
  import type { Snippet } from 'svelte';
  import type { AppInfo } from './api';
  import ActionMenu from './ActionMenu.svelte';
  import AppIcon from './AppIcon.svelte';
  import CollectionAvatar from './CollectionAvatar.svelte';
  import Description from './Description.svelte';
  import { categoryName } from './state.svelte';
  import { t } from './i18n.svelte';

  let { item, name, kind, description, onback, menu }: {
    item: Pick<AppInfo, 'id' | 'name' | 'collection' | 'icon' | 'iconDark' | 'categories'>;
    name: string;
    /** Shown before the categories, e.g. "Kit · 3 apps". */
    kind?: string;
    description: string;
    onback: () => void;
    menu: Snippet;
  } = $props();
  const facts = $derived([...(kind ? [kind] : []), ...item.categories.map((c) => categoryName(c, item.collection))]);
</script>

<div class="toolbar">
  <button class="back" onclick={onback}>{t('common.back')}</button>
  <ActionMenu>{@render menu()}</ActionMenu>
</div>
<header>
  <AppIcon app={item} {name} size={72} />
  <div class="heading">
    <h1>{name}</h1>
    <p>{facts.join(' · ')}{facts.length ? t('common.metaSeparator') : ''}{t('common.from')} <CollectionAvatar name={item.collection} size={18} /> {item.collection}</p>
  </div>
</header>
{#if description}<div class="description"><Description text={description} collection={item.collection} /></div>{/if}

<style>
  .toolbar { display: flex; align-items: center; justify-content: space-between; margin-bottom: 1.25rem; }
  .back {
    min-height: 2.75rem;
    padding: 0;
    border: 0;
    background: none;
    color: var(--accent-ink);
    font: 600 .9rem var(--font-body);
    cursor: pointer;
  }
  header { display: flex; align-items: center; gap: 1.15rem; }
  .heading { min-width: 0; overflow-wrap: anywhere; }
  h1 { margin: 0; font: var(--page-heading); letter-spacing: -.02em; }
  p { margin: .3rem 0 0; color: var(--muted); }
  .description { max-width: 68ch; margin-top: 1.15rem; line-height: 1.6; color: var(--ink-soft); }
</style>

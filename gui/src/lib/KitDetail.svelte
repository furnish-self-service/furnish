<script lang="ts">
  // A kit: choose which of its apps to install (required ones can't be deselected), or which
  // installed ones to uninstall (preselected: those no other installed kit needs).
  import type { AppInfo, KitInfo } from './api';
  import {
    appStatus,
    store,
    appByKey,
    isInstalled,
    isPending,
    pendingUninstall,
    installKit,
    uninstallKit,
    defaultUninstall,
    otherKitsWith,
    appName,
    appDescription,
    kitName,
    kitStatus,
    kitDescription,
    externalStatus, packageUpdateLabel,
    requiredUpdate,
  } from './state.svelte';
  import AppRow from './AppRow.svelte';
  import Description from './Description.svelte';
  import DetailHeader from './DetailHeader.svelte';
  import RemovalImpact from './RemovalImpact.svelte';
  import ShareDialog from './ShareDialog.svelte';
  import StatusCard from './StatusCard.svelte';
  import { t } from './i18n.svelte';

  let { kit, onback, onopen }: { kit: KitInfo; onback: () => void; onopen: (key: string) => void } = $props();

  // Install choices for optional items the user changed; everything else follows the kit's defaults.
  let picked = $state<Record<string, boolean>>({});
  let share: ShareDialog;
  let removing = $state(false);
  let removalReady = $state(false);
  let removePicked = $state<Record<string, boolean>>({});

  const status = $derived(kitStatus(kit));
  const unavailable = (key: string) => appStatus(key) === 'unavailable';
  /** Items the install checklist can't change: required, installed, running/queued or not for this OS. */
  const locked = (item: KitInfo['items'][number]) =>
    item.required || isInstalled(item.key) || isPending(item.key) || unavailable(item.key);
  const checked = (item: KitInfo['items'][number]) =>
    unavailable(item.key) || (!item.required && pendingUninstall(item.key)) ? false : locked(item) ? true : (picked[item.key] ?? item.selected);

  const toInstall = $derived(
    kit.items.filter((i) => checked(i) && !isInstalled(i.key) && !isPending(i.key) && !unavailable(i.key)).map((i) => i.key),
  );
  const conflict = $derived(kit.items.find(i => i.required && !unavailable(i.key) && pendingUninstall(i.key)));
  const installedItems = $derived(kit.items.filter((i) => isInstalled(i.key)));
  const defaults = $derived(defaultUninstall(kit));
  const toRemove = $derived(
    installedItems.filter((i) => store.checks[i.key]?.removable !== false && (removePicked[i.key] ?? defaults.includes(i.key))).map((i) => i.key),
  );

  function itemState(item: KitInfo['items'][number]) {
    const key = item.key;
    if (store.busy[key]) return store.busy[key] === 'uninstall' ? t('common.uninstalling') : t('common.installing');
    if (store.queue.some((q) => q.key === key)) return t('common.queued');
    if (unavailable(key)) return t('common.notForThisSystem');
    if (requiredUpdate(key)) return t('common.securityUpdate');
    if (appStatus(key) === 'needsUpdate') return t('common.updateAvailable');
    if (isInstalled(key)) return packageUpdateLabel(key) ?? t('common.installed');
    return item.required ? t('common.required') : t('common.optional');
  }

  function install() {
    const selected = kit.items.filter(checked);
    installKit(kit, selected.map(item => item.key));
    picked = {};
  }
  function uninstall() {
    const queued = uninstallKit(kit, toRemove);
    removing = false;
    removePicked = {};
    return queued;
  }
</script>

{#snippet about(app: AppInfo)}<Description text={appDescription(app)} collection={app.collection} compact />{/snippet}

<section class="detail">
  <DetailHeader item={kit} name={kitName(kit)} kind={t('kit.eyebrow', { apps: t('common.apps', { n: kit.items.length }) })} description={kitDescription(kit)} {onback}>
    {#snippet menu()}
      <button aria-haspopup="dialog" onclick={() => share.open()}>{t('share.open')}</button>
      {#if installedItems.length && !removing}
        <button class="remove" onclick={() => (removing = true)}>{t('kit.uninstallApps')}</button>
      {/if}
    {/snippet}
  </DetailHeader>
  <ShareDialog bind:this={share} kind="kit" collection={kit.collection} id={kit.id} name={kitName(kit)} />

  <StatusCard
    tone={status.applicable && status.installed === status.applicable ? 'ok' : 'idle'}
    title={t('kit.partlyInstalled', { n: status.installed, total: status.applicable })}
    note={status.unavailable ? t('kit.otherSystems', { n: status.unavailable }) : undefined}
  >
    {#snippet actions()}
      {#if removing}
        <button class="secondary" onclick={() => ((removing = false), (removePicked = {}))}>{t('common.cancel')}</button>
        <button class="danger" disabled={!toRemove.length || !removalReady} onclick={uninstall}>
          {toRemove.length ? t('kit.uninstall', { n: toRemove.length }) : t('kit.nothingSelected')}
        </button>
      {:else}
        <button class="primary" disabled={!toInstall.length || !!conflict} onclick={install}>
          {toInstall.length ? t('kit.install', { n: toInstall.length }) : t('kit.nothingToInstall')}
        </button>
      {/if}
    {/snippet}
    {#snippet rows()}
      {#if removing}
        <div class="impact-row"><RemovalImpact bind:ready={removalReady} keys={toRemove} removingKit={kit.key} /></div>
      {:else if conflict}
        {@const app = appByKey(conflict.key)}
        <p role="status">{t('queue.uninstalling', { detail: app ? appName(app) : conflict.key })}</p>
      {/if}
    {/snippet}
  </StatusCard>

  {#if !removing}
    <h2>{t('kit.chooseInstall')}</h2>
    <p class="lead">{t('kit.hint')}</p>
    <ul class="items card-list">
      {#each kit.items as item (item.key)}
        {@const app = appByKey(item.key)}
        {#if app}
          <AppRow {app} name={appName(app)} state={itemState(item)} checked={checked(item)} locked={locked(item)}
            muted={unavailable(item.key)} onchange={(on) => (picked[item.key] = on)}>
            {#snippet description()}{@render about(app)}{/snippet}
            {#snippet action()}
              <button class="link" onclick={() => onopen(item.key)} aria-label={t('kit.detailsOf', { app: appName(app) })}>{t('common.details')}</button>
            {/snippet}
          </AppRow>
        {/if}
      {/each}
    </ul>
  {:else}
    <h2>{t('kit.chooseUninstall')}</h2>
    <ul class="items card-list">
      {#each installedItems as item (item.key)}
        {@const check = store.checks[item.key]}
        {@const app = appByKey(item.key)}
        {@const others = otherKitsWith(item.key, kit)}
        {#if app}
          <AppRow {app} name={appName(app)} state={packageUpdateLabel(item.key)} checked={toRemove.includes(item.key)}
            locked={isPending(item.key) || check?.removable === false} onchange={(on) => (removePicked[item.key] = on)}>
            {#snippet description()}
              {#if check?.external}{externalStatus(check.external)}
              {:else if check?.removable === false}{t('kit.cantUninstall')}
              {:else if others.length}{t('kit.alsoIn', { kits: others.map(kitName).join(', ') })}
              {:else}{@render about(app)}{/if}
            {/snippet}
          </AppRow>
        {/if}
      {/each}
    </ul>
  {/if}
</section>

<style>
  /* Nothing to say about the removal: no empty row. */
  .impact-row:not(:has(> *)) { display: none; }
  .link {
    flex: none;
    min-height: 2.5rem;
    padding: 0;
    border: 0;
    background: none;
    color: var(--accent-ink);
    font: 600 .875rem var(--font-body);
    cursor: pointer;
  }
</style>

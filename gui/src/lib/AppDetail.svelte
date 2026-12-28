<script lang="ts">
  import { tick } from 'svelte';
  import type { AppInfo } from './api';
  import { appStatus, store, appName, appDescription, uninstall, install, reinstall, defaultDependencies, setAutoUpdate, setAutoRepair, isLocked, isPending, installPrevious, installCurrent, externalStatus, packageUpdateLabel, requiredUpdate } from './state.svelte';
  import { stepProgress } from './activity-history';
  import { describeNeeds, describeRequired, unmet } from './required';
  import DetailHeader from './DetailHeader.svelte';
  import StatusCard from './StatusCard.svelte';
  import ShareDialog from './ShareDialog.svelte';
  import Options from './Options.svelte';
  import OptionChanges from './OptionChanges.svelte';
  import DependencyList from './DependencyList.svelte';
  import ActionButton from './ActionButton.svelte';
  import CheckStatusButton from './CheckStatusButton.svelte';
  import RemovalImpact from './RemovalImpact.svelte';
  import External from './External.svelte';
  import { highlightYaml } from './highlight';
  import RunLog from './RunLog.svelte';
  import Plan from './Plan.svelte';
  import Versions from './Versions.svelte';
  import { t, formatDate, lang, terror } from './i18n.svelte';

  let { app, onback }: { app: AppInfo; onback: () => void } = $props();
  let share: ShareDialog;
  let confirming = $state(false);
  let removalReady = $state(false);
  let planOpen = $state(false);
  let planPanel: HTMLDetailsElement;
  let plan = $state<ReturnType<typeof Plan>>();
  /** What the preview counted, for the status it was made for. */
  let counted = $state<{ status: typeof status; n: number | null }>();
  async function openPreview() {
    planOpen = true;
    await tick();
    plan?.showInstallPreview();
    planPanel.querySelector('summary')?.focus({ preventScroll: true });
    planPanel.scrollIntoView({ block: 'start' });
  }
  let versionsOpen = $state(false);
  // People may choose a version of the collection's apps (setting chooseVersion).
  const canChoose = $derived(store.collections.find((c) => c.name === app.collection)?.settings.settings.chooseVersion ?? false);
  // Dependencies to install along with the app; the list below lets users change optional ones.
  let chosen = $state<string[]>([]);
  $effect.pre(() => {
    chosen = defaultDependencies(app);
  });
  const autoUpdate = $derived(!store.settings?.noAutoUpdate.includes(app.key));
  const autoRepair = $derived(!store.settings?.noAutoRepair.includes(app.key));

  const name = $derived(appName(app));
  const check = $derived(store.checks[app.key]);
  const status = $derived(appStatus(app.key));
  const run = $derived(store.runs[app.key]);
  const checkError = $derived(store.statusErrors[app.key]);
  const busy = $derived(!!store.busy[app.key]);
  const pending = $derived(isPending(app.key));
  const installed = $derived(status === 'installed' || status === 'needsUpdate');
  const required = $derived(check?.required);
  // A security update the collection requires: installs right away, automatic updates or not.
  const securityUpdate = $derived(requiredUpdate(app.key));
  // No acceptable version is offered: what the collection needs and what there is.
  const needs = $derived(unmet(required) ? describeRequired(lang(), required) : null);
  const failed = $derived(!pending && run?.result === 'failed' ? store.failed[app.key] : undefined);
  const removable = $derived(installed && !check?.external && !pending && checkError === undefined);
  const statusText = $derived.by(() => {
    const what = check?.reason ?? t('common.missingTool');
    switch (status) {
      case 'installed':
        if (check?.external) return externalStatus(check?.external);
        if (needs && required?.installed) return t('app.status.unacceptable', { installed: required.installed, needs });
        return packageUpdateLabel(app.key) ?? t('app.status.installed');
      case 'needsUpdate': return securityUpdate ? t('common.securityUpdate') : t('common.updateAvailable');
      case 'notInstalled': return t('app.status.notInstalled');
      case 'unavailable': return t('app.status.unavailable');
      case 'blocked':
        if (needs) return needs;
        return app.dependencies.length ? t('app.status.blockedDeps', { what, app: name }) : t('app.status.blocked', { what });
      case 'error': return t('app.status.error');
      default: return t('app.status.checking');
    }
  });

  const progress = $derived(busy && run ? stepProgress(run.steps) : undefined);
  const card = $derived.by((): { tone: 'ok' | 'attention' | 'danger' | 'busy' | 'idle'; title: string; note?: string } => {
    if (busy && run) return {
      tone: 'busy',
      title: t(`plan.running.${run.kind}`, { app: name }),
      note: run.stopping
        ? t(run.stopping === 'force' ? 'plan.interrupting' : 'plan.stoppingAfter')
        : progress?.total ? t('run.stepOf', { n: progress.n, total: progress.total }) : undefined,
    };
    const checkedAt = check?.checkedAt && t('status.checkedAt', { time: new Date(check.checkedAt).toLocaleString(lang(), { dateStyle: 'medium', timeStyle: 'short' }) });
    const note = store.checkingStatus[app.key] ? t('catalog.checking') : checkedAt || undefined;
    if (pending) return { tone: 'idle', title: t('common.queued'), note: statusText };
    if (failed && run) return { tone: 'danger', title: t(`plan.failed.${run.kind}`, { app: name }), note };
    if (checkError !== undefined) return {
      tone: 'danger',
      title: status === 'error' ? statusText : t('status.lastKnown', { state: statusText }),
      note,
    };
    if (securityUpdate) return { tone: 'danger', title: statusText, note };
    if (needs || status === 'needsUpdate' || status === 'blocked') return { tone: 'attention', title: statusText, note };
    return { tone: status === 'installed' ? 'ok' : 'idle', title: statusText, note };
  });

  // Show the steps as they run; people may close them again.
  $effect(() => {
    if (busy) planOpen = true;
  });
</script>

{#snippet offer(text: string, label: string, action: () => void, waiting = t('common.installing'))}
  <div class="offer" role="status">
    <span>{text}</span>
    <button class="secondary" disabled={pending} onclick={action}>{pending ? waiting : label}</button>
  </div>
{/snippet}

<section class="detail">
  <DetailHeader item={app} {name} description={appDescription(app) || t('common.noDescription')} {onback}>
    {#snippet menu()}
      {#if checkError === undefined}<CheckStatusButton appKey={app.key} />{/if}
      <button aria-haspopup="dialog" onclick={() => share.open()}>{t('share.open')}</button>
      {#if removable}
        <button class="remove" disabled={check?.removable === false} onclick={() => (confirming = true)}>{t('common.uninstall')}</button>
        <!-- A resource can't remove what it set up, and the collection gives no removal steps. -->
        {#if check?.removable === false}<p>{t('app.cantUninstall', { collection: app.collection })}</p>{/if}
      {/if}
    {/snippet}
  </DetailHeader>
  <ShareDialog bind:this={share} kind="app" collection={app.collection} id={app.id} {name} />

  <StatusCard {...card} {progress}>
    {#snippet actions()}
      {#if pending}
        <ActionButton {app} large />
      {:else if checkError !== undefined}
        <CheckStatusButton appKey={app.key} />
      {:else}
        {#if status === 'needsUpdate'}
          <button class="secondary" onclick={openPreview}>{t('app.previewChanges')}</button>
        {/if}
        {#if status !== 'installed'}<ActionButton {app} large oninstall={() => install(app, chosen)} />{/if}
      {/if}
    {/snippet}
    {#snippet rows()}
      {#if removable && confirming}
        <div class="confirm">
          <p>{t('app.confirmUninstall', { app: name })}</p>
          <RemovalImpact bind:ready={removalReady} keys={[app.key]} />
          <div class="buttons">
            <button class="danger" disabled={!removalReady} onclick={() => { confirming = false; return uninstall(app); }}>{t('common.uninstall')}</button>
            <button class="secondary" onclick={() => (confirming = false)}>{t('common.cancel')}</button>
          </div>
        </div>
      {/if}
      {#if checkError}<p class="check-error" role="status">{terror(checkError)}</p>{/if}
      {#if check?.runningApps?.length}<p>{t('queue.closeApps', { names: check.runningApps.join(', ') })}</p>{/if}
      {#if securityUpdate && required?.installed && checkError === undefined}
        <p>{t('app.requiredUpdate', { collection: app.collection, needs: describeNeeds(lang(), required.needs), installed: required.installed, target: required.target ?? '' })}</p>
      {/if}
      {#if required?.unknown}
        <p>{check?.external?.path
          ? t('app.requiredUnknownAt', { brand: store.brand.name, collection: app.collection, path: check.external.path })
          : t('app.requiredUnknown', { brand: store.brand.name, collection: app.collection })}</p>
      {/if}
      {#if status === 'installed' && !pending && check?.external}<div><External external={check.external} /></div>{/if}

      {#if app.held?.chosen}
        {@render offer(t(app.held.newer ? 'app.heldChosenNewer' : 'app.heldChosen', { app: name, date: formatDate(app.held.date) }), t('app.installCurrent'), () => installCurrent(app))}
      {:else if app.held}
        {@render offer(t('app.held', { app: name, date: formatDate(app.held.date) }), t('app.tryCurrent'), () => installCurrent(app))}
      {:else if failed?.previous}
        {@const date = formatDate(failed.previous.date)}
        {@render offer(t('app.previousWorks', { date }), t('app.installPrevious', { date }), () => installPrevious(app))}
      {/if}
      {#if !planOpen && installed && run?.requiresNewSession && (run.result === 'done' || run.result === 'fallback')}
        <p role="status">{t('session.after')}</p>
      {/if}
      {#if installed && Object.keys(app.optionChanges ?? {}).length}
        <div class="options-differ">
          {@render offer(t('app.optionsDiffer', { app: name }), t('app.reinstall'), () => reinstall(app), t('app.reinstalling'))}
          <OptionChanges {app} />
        </div>
      {/if}

      {#if installed && !check?.external}
        <div>
          <label class="setting">
            <span>{check?.zeroInstallUpdates?.only
              ? t(isLocked('noAutoUpdate') ? 'app.autoCollectionChangesLocked' : 'app.autoCollectionChanges')
              : t(isLocked('noAutoUpdate') ? 'app.autoUpdateLocked' : 'app.autoUpdate')}</span>
            <input
              type="checkbox"
              role="switch"
              checked={autoUpdate}
              disabled={isLocked('noAutoUpdate')}
              onchange={(e) => setAutoUpdate(app.key, e.currentTarget.checked)}
            />
          </label>
          {#if securityUpdate}<p class="setting-note">{t('app.autoUpdateRequired', { collection: app.collection })}</p>{/if}
        </div>
      {/if}
      {#if app.hasHealthChecks && store.settings}
        <div>
          <label class="setting">
            <span>{t(isLocked('noAutoRepair') ? 'app.autoRepairLocked' : 'app.autoRepair')}</span>
            <input
              type="checkbox"
              role="switch"
              checked={autoRepair && !store.settings.disableAutoRepair}
              disabled={store.settings.disableAutoRepair || isLocked('noAutoRepair')}
              onchange={(e) => setAutoRepair(app.key, e.currentTarget.checked)}
            />
          </label>
          {#if store.settings.disableAutoRepair}<p class="setting-note">{t('app.autoRepairGlobalOff')}</p>{/if}
        </div>
      {/if}
    {/snippet}
  </StatusCard>

  {#if app.options.length}
    <h2>{t('app.options')}</h2>
    <p class="lead">
      {installed ? t('app.optionsOnReinstall') : t('app.optionsOnInstall', { app: name })}
      {t('app.optionsFollow', { collection: app.collection })}
    </p>
    <Options target={app.key} options={app.options} scope="app" />
  {/if}

  {#if app.dependencies.length}
    <h2>{t('app.dependencies')}</h2>
    {#if !installed}
      <p class="lead">
        {app.dependencies.some((d) => !d.required)
          ? t('app.dependenciesLeadOptional', { app: name })
          : t('app.dependenciesLead', { app: name })}
      </p>
    {/if}
    <DependencyList {app} bind:chosen />
  {/if}

  <h2>{t('common.details')}</h2>
  <div class="card-list">
    <details bind:this={planPanel} bind:open={planOpen}>
      <summary>{t('app.setsUp')}
        {#if busy}<span class="hint">{t('plan.running')}</span>
        {:else if counted?.n && counted.status === status}<span class="hint">{t('app.changeCount', { n: counted.n })}</span>{/if}
      </summary>
      <!-- Mounted only while open: the preview asks DSC, which takes a moment. -->
      {#if planOpen}<Plan {app} bind:this={plan} oncount={(n) => (counted = { status, n })} />{/if}
    </details>
    {#if canChoose && status !== 'unavailable'}
      <details bind:open={versionsOpen}>
        <summary>{t('app.versions')}</summary>
        <!-- Mounted only while open: listing the versions may download earlier files. -->
        {#if versionsOpen}<Versions {app} />{/if}
      </details>
    {/if}
    <RunLog lines={store.logs[app.key] ?? []} {busy} />
    <details>
      <summary>{t('app.configuration')}</summary>
      <p class="file">apps/{app.id}.dsc.yaml</p>
      <!-- highlightYaml escapes the source before adding markup. -->
      <pre class="panel code">{@html highlightYaml(app.source)}</pre>
    </details>
  </div>
</section>

<style>
  .confirm { display: grid; gap: .75rem; }
  .confirm > p { margin: 0; color: var(--ink); font-weight: 600; }
  .buttons { display: flex; flex-wrap: wrap; gap: .6rem; }
  .check-error { white-space: pre-wrap; }
  .options-differ { display: grid; gap: .75rem; }
  .setting { display: flex; align-items: center; justify-content: space-between; gap: 1rem; cursor: pointer; }
  .setting:has(:disabled) { cursor: default; }
  .setting-note { margin: .25rem 0 0; color: var(--muted); font-size: var(--help-size); }
  /* A switch: these apply at once, unlike the checkboxes for what to install. */
  .setting input {
    flex: none;
    width: 2.75rem;
    height: 1.5rem;
    margin: 0;
    padding: 0;
    border: 0;
    border-radius: 99px;
    appearance: none;
    background: radial-gradient(circle closest-side, #fff 92%, transparent) .15rem 50% / 1.2rem 1.2rem no-repeat var(--muted);
    cursor: inherit;
  }
  .setting input:checked { background-color: var(--accent); background-position-x: calc(100% - .15rem); }
  .setting input:disabled { opacity: .5; }
  .file { margin: 0; color: var(--muted); font: .8rem var(--font-mono); }
  /* Terminal-style panel, dark in both themes. */
  .panel {
    margin: 0.75rem 0 0;
    padding: 0.9rem 1rem;
    max-height: 22rem;
    overflow: auto;
    border-radius: 12px;
    background: #0e1d21;
    color: #d5e5e3;
    font: 0.8rem/1.55 var(--font-mono);
  }
  .code :global(.y-key) {
    color: #7fdccf;
  }
  .code :global(.y-string) {
    color: #f0b98d;
  }
  .code :global(.y-expr) {
    color: #c8a8ff;
  }
  .code :global(.y-comment) {
    color: #6d878c;
    font-style: italic;
  }
</style>

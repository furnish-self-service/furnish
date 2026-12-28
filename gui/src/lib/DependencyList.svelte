<script lang="ts">
  import Description from './Description.svelte';
  // An app's dependencies: optional ones not yet installed can be deselected. `chosen` holds the
  // keys to install along with the app.
  import type { AppInfo } from './api';
  import { appStatus, appByKey, isInstalled, isPending, appName, appDescription } from './state.svelte';
  import AppRow from './AppRow.svelte';
  import { t } from './i18n.svelte';

  let { app, chosen = $bindable() }: { app: AppInfo; chosen: string[] } = $props();

  const unavailable = (key: string) => appStatus(key) === 'unavailable';
  const locked = (dep: AppInfo['dependencies'][number]) =>
    dep.required || isInstalled(dep.key) || isPending(dep.key) || unavailable(dep.key);

  function state(dep: AppInfo['dependencies'][number]) {
    if (unavailable(dep.key)) return t('common.notForThisSystem');
    if (isPending(dep.key)) return t('common.queued');
    if (isInstalled(dep.key)) return t('common.installed');
    return dep.required ? t('common.required') : t('common.optional');
  }

  function toggle(key: string, on: boolean) {
    chosen = on ? [...chosen, key] : chosen.filter((k) => k !== key);
  }
</script>

<ul class="card-list">
  {#each app.dependencies as dep (dep.key)}
    {@const depApp = appByKey(dep.key)}
    <AppRow app={depApp} name={depApp ? appName(depApp) : dep.key.split('/')[1]} state={state(dep)}
      checked={chosen.includes(dep.key)} locked={locked(dep)} muted={unavailable(dep.key)}
      onchange={(on) => toggle(dep.key, on)}>
      {#snippet description()}
        {#if depApp}<Description text={appDescription(depApp)} collection={depApp.collection} compact />{:else}{t('deps.notFound')}{/if}
      {/snippet}
    </AppRow>
  {/each}
</ul>

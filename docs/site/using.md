---
title: Install and manage apps
order: 4
group: Using Furnish
---
# Install and manage apps

## Find an app

Open **Discover** to browse the catalog. Recommendations appear first. Filter by category or search by name, description or category. Search also checks the fallback language and ignores capitalization and accents, so `buro` finds “Büro”.

Choose **Installed** to see apps on your device or **Updates** to see which apps have newer versions.

If the button says **Answer first**, answer the collection’s setup questions to enable **Install**. Choose **Later** to postpone setup. Furnish asks again the next time it starts.

## Sign in to your organization

Add your Furnish address in **Collections** and sign in with your work account in the browser. If you see a sign-in banner later, sign in again to resume catalog sync and updates.

The next sync adds any new collections your organization publishes. To restore a collection you removed, add the Furnish address again.

<a id="an-app-39-s-page"></a>

## Preview an installation

Select an app to see its source and what it will change on your device. Expand a section to inspect the details.

- **Versions** lists the revisions you can install by date. See [Earlier versions](app-updates.md#earlier-versions-of-an-app).
- **What this sets up** shows the commands, permissions, package manager and package name for this device. A skipped step includes the reason and the DSC expression you can copy.
- **Activity log** shows package manager output from the last installation.
- **DSC configuration** shows the source file from the collection.

![Thunderbird's page with the preview of its install step.](images/app-detail.webp)

## Install, update, uninstall

Select **Install** or **Update** on the app page, or **Uninstall** in its ⋯ menu. Expand **What this sets up** to see the start time, duration and result for each step. Select **Abort** to finish the current step before stopping, then **Force stop** to interrupt it.

If the system requests administrator credentials, canceling the prompt cancels the installation. On managed devices, IT can authorize the Furnish service to install approved apps for standard users.

### Why is Uninstall unavailable?

If the collection doesn’t define how to remove an app or setting, the ⋯ menu on the app page explains why **Uninstall** is unavailable.

If another tool installed the app, Furnish shows its location and leaves updates and removal to that tool. For example, uninstall an npm package with npm.

If an app belongs to your NixOS or Home Manager configuration, its page identifies the package to edit. See [NixOS deployment](nixos.md) or [Home Manager](home-manager.md) for configuration paths and install targets.

### Manage the installation queue

Furnish runs one installation at a time. Open **Activity** to check progress. Expand **Steps** for details or select ✕ next to a queued app to cancel it.

![The Activity page: one install running, two waiting.](images/activity.webp)

## Options

Open the app page to choose options such as installing for your account or for all users. Open **Collections** to set defaults across a collection. IT can lock some options. To apply changed options to an installed app, select **Reinstall with these options**.

![The Collections page with the example collection's options open.](images/collections.webp)

## Language

Choose **Settings → Language** to override the system language. If a collection has no translation for that language, Furnish tries your **Fallback language**, then uses the author’s original text.

## Share an app or kit

Choose **Share** in the ⋯ menu on the app or kit page. Select the action (install, update or uninstall), choose URL, HTML or Markdown, then select **Copy link**. The recipient reviews the action before Furnish applies it.

For example, `furnish://update?collection=work&app=editor` opens a confirmation for the editor update. The recipient must already have the named collection. If it is missing, they can add it separately where policy permits, then reopen the link.

See [Updates and recovery](app-updates.md) if an installation fails or an app needs an earlier version.

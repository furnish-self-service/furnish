---
title: Update apps and recover from failures
order: 5
group: Using Furnish
previous: using
---
# Update apps and recover from failures

Use **Updates** for apps in your catalog. To update the desktop app or CLI itself, see [Update Furnish](furnish-updates.md).

## Updates

By default, the desktop app checks for updates at launch and every 30 minutes while it runs. Choose **Settings → Updates** to change the schedule or check now. On GNOME, install the AppIndicator extension to keep Furnish in the tray after closing its window.

- **Update all** queues every available app update, including apps with automatic updates turned off. Follow the queue in **Activity**.
- If a step needs another app to close, quit the named app, then select **Recheck and continue**. Independent items continue while the step is paused.
- Automatic updates can wait while the computer is busy. A required security update takes precedence over this setting and an app’s automatic-update preference.
- If a collection’s updates keep failing for a day, Furnish shows one notification and marks its tray icon until an update succeeds. Select the notification to sign in again or see the error.

## Review collection changes

Under **Collections**, open **Preview collection update** to compare the installed revision with the proposed one. Expand an app for added, changed and removed steps. **Other collection files** lists changes outside those steps. Choose **Apply reviewed revision** to accept the comparison. If either revision changed, refresh it first.

The update source selects a branch or release tag. See [collection tracking rules](collection-updates.md) if you maintain the collection.

<a id="when-an-install-fails"></a>

## Retry a failed installation or update

1. Open **Activity** and expand the failed step. Read the error and the command output.
2. Resolve the cause and choose **Retry** to use the current collection revision.
3. If you used **Update all**, select **Retry failed** to repeat only the failed updates.

If policy allows fallback, the app page can offer the last revision that worked on this device or the revision before the latest change. Accepting it holds the app until the collection changes it again. **Try the current version** ends the hold immediately.

![The app page offers an earlier version after an installation failure.](images/fallback.webp)

## Earlier versions of an app

Open **Versions** on the app page to install a specific day or commit. A version you choose explicitly stays selected until you change it. A required security update can override that selection. Your organization controls which versions are available.

```sh
furnish versions <app>
furnish install <app> --version <day-or-commit>
furnish install <app> --current
```

## Command-line tools installed with mise

If a tool requires mise, install mise and retry. Open a new terminal after Furnish adds the shims directory to your PATH. For a shell Furnish cannot configure, [enable mise shims](https://mise.jdx.dev/dev-tools/shims.html). Projects can select their own tool versions.

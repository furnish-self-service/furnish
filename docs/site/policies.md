---
title: Configure device policy
order: 31
group: Administrators
previous: admins
---
# Configure device policy

Use device policy to distribute trusted collections, set defaults and lock settings across your fleet. Pilot changes with a standard account before rolling them out. A preset collection can provide apps to the [privileged service](service.md), so restrict who can publish to its repository.

## Upgrading to 0.4.0

Upgrade the CLI, desktop app and privileged service on each computer before deploying `nix`, `revokedApps` or `reportingDeviceId`. An older version can ignore the **entire policy** when it finds an unknown field, including existing restrictions. During a staged rollout, send the new fields only to upgraded computers. Remove them before downgrading.

Check [service permissions](service.md#authorize-standard-users) before rollout. Setting up shared collections, previewing or applying updates, and listing app versions through the service all require authorization. Linux checks these permissions without prompting.

## The policy

Deploy the policy through a location that only administrators can modify. Choose the delivery mechanism for each operating system.

| Platform | Policy location |
|---|---|
| Windows | the registry value `Policy` in `HKLM\SOFTWARE\Policies\furnish`, from Group Policy or Intune |
| macOS | managed preferences for `io.github.furnish-self-service.furnish`, from an MDM profile |
| Linux | `/etc/furnish/policy.json` |

### Example deployment

This policy assigns the `acme-it` catalog, restricts additional collections and starts the VPN installation on first launch. Replace the sample repository URL and abbreviated SSH key with your own values.

```json
{
  "settings": { "updateIntervalMinutes": { "value": 60, "locked": true } },
  "collections": {
    "preset": [{ "name": "acme-it", "url": "git@github.com:acme/it-apps.git" }],
    "usersCanAdd": false,
    "trustedKeys": ["ssh-ed25519 AAAAC3Nz… it-team"]
  },
  "parameters": { "acme-it": { "role": { "value": "developer" } } },
  "collectionSettings": { "acme-it": { "fallback": { "value": "off", "locked": true } } },
  "autoInstall": ["acme-it/vpn"],
  "allowedResourceTypes": ["Microsoft.Windows/Registry"]
}
```

### Set defaults and restrictions

| Key | What it controls |
|---|---|
| `settings` | Users can override defaults unless you set `locked` to `true`. |
| `parameters` | Set or lock options for a collection or app such as `acme-it/gimp`. Furnish skips questions you already answered in policy. |
| `collectionSettings` | Override [history and rollback settings](collection-updates.md#disk-use-and-earlier-versions) per collection. Each value can be a default or a locked setting. |
| `autoInstall` | Request installation once at first launch. If a user removes the app, this setting won’t reinstall it. |
| `osSpecific` | Set individual platform defaults or use `{ "value": …, "locked": true }`. [NixOS](nixos.md#nixos) supports `configuration`, `flakeAttribute`, `homeManagerConfiguration` and `installInto`. |
| `allowedResourceTypes` | Allow additional DSC resource types alongside built-in Furnish resources. Names are case-insensitive. Furnish rejects an entire app if any resource, including a nested resource, falls outside the list. Omit the key to allow every resource DSC discovers. |

Furnish stores user preferences in `settings.json` under `%APPDATA%\furnish` on Windows, `~/Library/Application Support/furnish` on macOS and `~/.local/share/furnish` on Linux.

### Protect preset collections

Use `collections.preset` to add collections that users can’t remove. Set `collections.usersCanAdd` to `false` to prevent users from adding others. Furnish reserves each preset name and checks the configured URL exactly as written. If a user previously added the same name or the URL changed, Furnish replaces the checkout with a fresh copy from the configured URL.

Use `collections.trustedKeys` to require SSH signatures. Without this setting, anyone with push access can change what runs on managed devices.

- Furnish checks the selected commit against your SSH keys and verifies it again before each installation. It rejects OpenPGP and X.509 signatures even if the device trusts those keys.
- Updates must descend from the current revision. This prevents the server from replaying an older signed commit.
- To deliberately reset the trusted history, remove the collection from `preset`, let Furnish run once, then add it back.

For an environment with its own package tool, ship a script in a preset collection and register it under `packageManagers` in that collection's `collection.yaml`. The service runs the script from its own checkout when it installs a system app. [Writing a collection](packages.md#package-managers-supplied-by-a-collection)

<a id="limit-the-collections-people-can-add"></a>

## Restrict collection sources

Upgrade clients before deploying `collections.allowedUrlPatterns`. Older releases ignore a policy that contains an unknown field.

Set `collections.allowedUrlPatterns` in the machine policy to let users add repositories from approved locations. This example allows HTTPS and SSH repositories in the GitHub organization `acme`. The two patterns cover URLs such as `https://github.com/acme/tools.git` and `git@github.com:acme/tools.git`.

```json
{
  "collections": {
    "usersCanAdd": true,
    "allowedUrlPatterns": [
      "https://github[.]com/acme/[A-Za-z0-9_-]+[.]git",
      "git@github[.]com:acme/[A-Za-z0-9_-]+[.]git"
    ]
  }
}
```

Furnish checks the complete configured Git URL against the list of Rust regular expressions. If Git rewrites the URL, the resulting URL must also match a pattern. To use a mirror, allow both the original address and the mirror address. For a relative local path, Furnish checks the absolute path that Git records. When someone adds a Furnish address, every collection URL in its description must match before Furnish accepts that address. Collections preset directly in policy or supplied by an address named in policy remain available.

Omitting `allowedUrlPatterns` allows any collection URL when `usersCanAdd` is true. An empty list or a malformed pattern blocks personal collections. Setting `usersCanAdd` to false continues to block all personal additions. When you tighten the policy, Furnish hides existing personal collections whose URLs no longer match and skips their updates. Their checkouts remain on disk and become available again if the policy allows them.

## Starting at sign-in

Furnish installs updates only while it runs. With `startAtSignIn` on, which is the default, it starts when users sign in, with the window closed and its icon in the system tray or menu bar. Furnish adds the entry for the current user: a value under `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` on Windows, a LaunchAgent in `~/Library/LaunchAgents` on macOS, `~/.config/autostart/furnish.desktop` on Linux. It updates or removes the entry each time it starts, so a locked policy value applies from the next start on:

```json
{ "settings": { "startAtSignIn": { "value": true, "locked": true } } }
```

On Linux, the tray icon needs libayatana-appindicator, which the Furnish packages and the Nix package bring along. GNOME shows tray icons only with the AppIndicator extension. Without a tray, closing the window quits Furnish.

<a id="updates-of-furnish"></a>

## Manage Furnish updates

Use `selfUpdate` to choose `auto`, `notify` or `off`. To keep deployment under IT control, lock the setting. A locked `notify` shows availability and disables installation through both the desktop and CLI.

```json
{ "settings": { "selfUpdate": { "value": "notify", "locked": true } } }
```

On [self-updating installations](furnish-updates.md), set or lock `updateChannel` independently to `stable` or `alpha`. An unset channel follows the installed build. Only machine policy can lock either setting.

## Languages

`language` sets the app's language: `"system"` (the default) or one of `en`, `de`, `fr`, `es`, `it`, `pl`, `pt`, `nl`. `fallbackLanguage` is the language for collection texts that have no translation into the app's language. It is a language tag such as `en` (the default), `de` or `pt-BR`, and may be a language the app itself doesn't come in, as long as your collections translate into it. See [Translations](catalog.md#translations).

```json
{ "settings": { "fallbackLanguage": { "value": "de", "locked": true } } }
```

## Native Nix deployment

Set the top-level `nix` object in machine policy. User settings, endpoint defaults and app parameters cannot change these controls.

```json
{
  "nix": {
    "deployment": "profile-only",
    "source": "github:NixOS/nixpkgs/b6018f87da91d19d0ab4cf979885689b469cdd41",
    "strict": true
  }
}
```

* `deployment` defaults to `auto`. With `profile-only`, new native Nix packages use the service's shared profile or the current user's profile even with an apps input. Furnish refuses declarative changes including direct `Furnish/NixOS` sets, previews, removals and Home Manager activation. Existing declarations stay in place. Move or remove them through the owning configuration before offering a profile replacement. An option-bearing resource needs a separate administrator decision.
* Without `source`, profile packages use the collection's source or the usual `nixpkgs` registry entry. The configured default accepts `github:OWNER/REPO/REV`, `git+https://mirror.example.org/org/packages?rev=REV` (40 lowercase hexadecimal digits) or `path:/nix/store/HASH-source` for a complete immutable store path. Use the actual store path from a locked flake input. Keep the closure available on the target.
* `strict` defaults to false. When true it requires a pin, permits an explicit identical `nixpkgs` and rejects all other overrides and collection-local flakes. Registry rewrites and lock updates are disabled when resolving the machine pin. With strict off, explicit sources still take precedence. In auto mode ordinary declarative packages continue to use the configuration's own locked nixpkgs. An explicit source or version requirement needs a profile. Furnish refuses to convert a matching declaration in place.
* Review each pin change as a rollout, including downgrades. Even the same version from a different pin can trigger an update. Version requirements still apply. If the new source cannot supply an acceptable version, keep the working installation and correct the pin or the catalog. Furnish stages a replacement before switching the profile. Avoid concurrent manual edits to that profile.

These settings cover Furnish's native Nix resources. Trusted commands, script managers, other package managers and arbitrary executables can act separately. Secure the Nix daemon, builders and caches independently. See [externally managed workstations](nixos.md#externally-managed-workstations).

## Withdraw an installed app

Put a nonempty, single-line reason under its exact preset collection and app ID in machine policy. Keep the collection preset at the same origin. Removing a catalog entry, hiding an app or losing network access never authorizes removal.

```json
{ "revokedApps": { "org/vpn": "Retired client. Use the new VPN." } }
```

Furnish blocks installs, updates, fallback, reinstalls and automatic repair. The desktop's health worker or `furnish health-check` attempts removal. `furnish list` and the desktop show the reason even after catalog deletion. The user session processes its own installations and asks the service to process its own. The service reads machine policy and protected records locally. The request supplies no definition, parameters or target. Keep a signed-in client running for periodic checks. A powered-off computer, a user who never logs in or a missing prerequisite can delay removal.

New managed installations retain a private snapshot of the installed revision's removal resources in the owner's data directory under `managed-apps`. This uses extra disk space, particularly for bundled installers. Test the uninstall with the same options and make it safe to repeat. Furnish checks ownership, origin, revision, snapshot integrity, dependencies and external ownership before removal. A legacy installation, a partial or pre-existing installation without evidence of ownership, a changed scope or a blocked resource requires review. Inspect the service log for details. Review dependencies across different users separately because their private installation records are independent. Withdraw dependents first. Keep external packages under the external deployment's control.

On update, Furnish compares each applicable resource with the previous installation record. A new or changed step that targets something already present can prevent automatic removal of the whole app. For example, adding an existing configuration file to a managed app does not give Furnish permission to delete it during withdrawal. Review the installation before removing any resources manually. Installations made before 0.4.0 without per-resource ownership records also require review.

The worker serializes with installation and repair. It saves the attempt before removal, retries at most three times in total at least five minutes apart, and skips busy cycles. Correct the cause and change the policy reason to start a new budget. Successful removal clears installation records. Delete the policy entry to reapprove. An observed withdrawal consumes the client's first-launch auto-install, so reapproval makes the app available for a fresh user choice. Remove any separate auto-install assignment for new users as well.

`revocation` outcomes use the [existing report queue](reports.md) and its privacy and sign-in controls. Treat the results as operational feedback. Revocation cannot prevent a user from running a copy acquired independently.

For a machine-wide reporting identifier, set the top-level `reportingDeviceId` as described in [Machine identity](reports.md#machine-identity).

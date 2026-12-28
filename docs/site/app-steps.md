---
title: Define installation and removal steps
order: 21
group: Collection authors
previous: collections
---
# Define installation and removal steps

Furnish evaluates each resource on the target device. Use [host information](#host-information) to select steps by operating system, architecture or available package manager. Declare [dependencies](#dependencies) when an app requires other software.

Before publishing, check which account runs the steps, how to detect drift and what happens on uninstall. A VPN profile, for example, might need a client dependency, a periodic check and an explicit removal command.

## Changes that need a new login session

If a change takes effect at the next sign-in, **What this sets up** warns the user before installation. After the change succeeds, the CLI and desktop app prompt the user to sign out and back in.

Furnish recognizes changes to Home Manager’s `home.sessionPath` and `home.sessionVariables` and content changes made by `Furnish/File`, `Furnish/Line`, and `Furnish/Block` to standard Unix login profiles such as `~/.profile` and `~/.zprofile`. For a package or custom installer whose changes require a new session, declare this at app level:

```yaml
metadata:
  furnish:
    requiresNewSession: true
```

With this declaration a successful install or update that changes any step produces the notice. An already up-to-date install produces no new notice.

## Periodic health checks

An app can opt a top-level `Furnish/Command` step into periodic health checks. The step's existing `test` and `set` are reused; do not write a separate monitoring script or supply reporting credentials.

```yaml
metadata:
  furnish:
    perUser: true
    healthChecks:
      vpn-dns:
        intervalMinutes: 5
        repairIntervalMinutes: 60
resources:
  - name: vpn-dns
    type: Furnish/Command
    properties:
      test:
        command: [vpn-profile, check-dns]
      set: [vpn-profile, reconnect]
      remove: keep
```

Here `vpn-profile` stands for the VPN's own command-line program. Intervals are whole minutes (1–10080); if omitted, `repairIntervalMinutes` equals `intervalMinutes`. A failed test can start at most one repair per repair interval. A repair that fails remains blocked until a later test actually passes, including after a desktop or service restart. A successful repair does not reset the cooldown. Checks run only for recorded successful installations, with the installed options and revision; removing or changing the check declaration in the current collection disables the earlier check. A missing historical revision is not replaced with the latest code. Tests and repair commands must be non-interactive, safe to run in the background, and return promptly. This first version supports native command steps only, not adapters, removal steps, file comparisons, packages or apps requiring a new session.

The desktop application schedules checks even when its window is hidden. Checks pause when the desktop is not running. For preset system installations the service executes the due check in its own context: the explicit declaration in the administrator's verified collection authorizes the operation, not any command or option supplied by the user. Per-user apps run in the desktop's user context. Failed tests and repair results use the existing [reports](reports.md) transport; a successful repair does not show a notification. Reporting can be turned off without disabling the checks.

Automatic repair is enabled by default for each app with health checks. On an app's page, turn off **Repair automatically** to exclude it. In Settings, turn on **Disable automatic repair** to suspend all automatic repairs; this global opt-out is off by default and preserves individual app choices. Checks, failed-check reports, cooldowns and failure latches remain active. Changes take effect on subsequent checks; a service check already dispatched may still complete its repair. The CLI provides `furnish settings --no-auto-repair collection/app`, `--auto-repair collection/app` and `--disable-auto-repair true` (or `false`).

These preferences belong to the desktop user. The service honors that caller's preference and its own effective settings; another signed-in user can still request an eligible system-wide repair. Administrators can disable repair on the computer with the native policy setting `disableAutoRepair: { value: true, locked: true }` under `settings`.

## Host information

Resource steps and dependencies can use the DSC variable `variables('furnish.host')` to choose an install method for the current computer.

| Field | Value |
|---|---|
| `documentsDir` | Documents folder for the account installing the app. Uses the configured XDG Documents directory on Linux (defaults to `~/Documents`), the Documents known folder on Windows (including OneDrive redirection), and `~/Documents` on macOS |
| `distribution` | Linux distribution ID from `os-release`, such as `fedora`, or an empty string when unavailable |
| `distributionLike` | Ordered list of Linux distribution IDs from `ID_LIKE`, or an empty list when unavailable |
| `packageManagers` | List of supported package managers available to the account running Furnish |
| `nixSetup.system` | Boolean. The NixOS configuration is ready to accept apps through Furnish's module |
| `nixSetup.home` | Boolean. The requesting user's Home Manager configuration is ready to accept apps through Furnish's standalone or NixOS-integrated module |

For a per-user app, set `metadata.furnish.perUser: true`. To let the user override a location inside their documents folder, give the app a string parameter:

```yaml
parameters:
  location:
    type: string
    defaultValue: "[concat(variables('furnish.host').documentsDir, '/Team docs')]"
```

Both setup fields are `false` on Windows. On macOS only the home destination can be configured. Installing Nix or Home Manager alone leaves the corresponding field `false`. Each field describes readiness independently of the preferred install destination.

For a step specific to Fedora and its derivatives, check both the exact ID and its parents:

```yaml
condition: "[or(equals(variables('furnish.host').distribution, 'fedora'), contains(variables('furnish.host').distributionLike, 'fedora'))]"
```

To prefer Nix wherever it is available, give the Nix step this condition and set `packageManager: nix`. Use the negated condition for the alternative step:

```yaml
condition: "[contains(variables('furnish.host').packageManagers, 'nix')]"
```

<a id="installing-for-one-person"></a>

## Run steps in the user account

Set `metadata.furnish.perUser: true` when an app writes files in a user's home folder or calls a tool that stores settings in their account. This includes importing a VPN profile for that user. By default, the Furnish service installs apps from an administrator's preset collection as root on Unix or SYSTEM on Windows. In that case, a command can succeed while configuring the service's account.

```yaml
metadata:
  furnish:
    description: Create a private folder for your SSH configuration.
    categories: [Tools]
    perUser: true
resources:
  - name: Personal SSH configuration folder
    type: Furnish/Directory
    properties:
      path: ~/.ssh
      private: true
```

For an administrator's preset collection, a per-user app can also include a [`Furnish/NixOS` step](nix-resources.md#furnish-nixos). When the step requires a system rebuild, Furnish asks the service to apply that step. With standalone Home Manager, the activation runs as the user. If someone chooses an older app version, its privileged step must still match the declaration in the current preset collection.

If an install option selects between a personal and a system-wide install, declare it as a boolean app parameter and set `perUser: "[parameters('userInstall')]"`. Use the same option in the steps that select the install location.

## Other DSC resources

An app can also use other DSC resources. An app that sets up a VPN connection or a setting needs no package at all.

```yaml
- name: Acme proxy
  type: Microsoft.Windows/Registry
  condition: "[equals(context().os.family, 'Windows')]"
  properties:
    keyPath: HKCU\Software\Acme
    valueName: Proxy
    valueData: { String: proxy.acme.example }
```

Furnish includes the resources of DSC 3.3.0, so computers don't need DSC installed for them. Among them:

| System | Resources |
|---|---|
| Windows | `Microsoft.Windows/Registry`, `Microsoft.Windows/EnvironmentVariable`, `Microsoft.Windows/Service`, `Microsoft.Windows/FirewallRuleList`, `Microsoft.Windows/WindowsFeatureList`, `Microsoft.Windows/OptionalFeatureList`, `Microsoft.DSC.Transitional/WindowsPowerShellScript`, `Microsoft.Windows/WindowsPowerShell` (Windows PowerShell DSC resources) |
| All systems | `Microsoft.Filesystem.File/Content`, `Microsoft.DSC.Transitional/RunCommandOnSet`, `Microsoft.DSC/Group`, `Microsoft.DSC/Include`, `Microsoft.DSC/Assertion` |
| Where PowerShell 7 is installed | `Microsoft.DSC.Transitional/PowerShellScript`, `Microsoft.DSC/PowerShell` (PowerShell DSC resources) |

Microsoft's [resource reference](https://learn.microsoft.com/powershell/dsc/reference/resources/builtin?view=dsc-3.0) describes their properties.

### Check resource availability

Furnish discovers resources in the bundled directory, on `PATH` and in the DSC installation. If an external directory declares a type Furnish bundles, Furnish skips that directory. The bundled implementation takes precedence.

If an app shows **Needs the DSC resource …**, install the missing resource on the affected devices or supply it as a dependency. A step whose `condition` is false doesn’t require the resource on that device.

Use a resource whose `test` can verify the change. A resource outside the desired state that omits `_exist` counts as absent. Pair a resource that always reports success, such as `RunCommandOnSet`, with a resource that detects the actual state. Furnish runs the test again after installation. If `set` cannot produce a state that passes `test`, the installation fails.

For `--dry-run` and the steps preview, Furnish's own resources describe what they would do. The package and installer resources show their exact commands. The configuration resources name each file and what happens to it, with the number of lines added and removed. `Furnish/Line` also names the line, and `Furnish/Command` shows its test command with the output it expected and got, and whether `present` found an outdated setting. Other resources show their type and properties.

### Preview file changes

`Furnish/File`, `Furnish/Block`, `Furnish/Line` and `Furnish/Value` show a diff with three lines of context. Expand the step in the desktop app or run the CLI with `--dry-run` for a unified diff. If someone edited the file locally, review which changes a reinstall would overwrite.

For `Furnish/Value`, the preview shows which comments and formatting survive the edit. If the file’s lines are hidden, the preview compares the previous and proposed values at the selected location.

A preview shows up to 200 lines per step and 200 characters per line. It flags a missing final newline and identifies binary files without displaying their contents.

Furnish shows only the change count for private files. This applies when `private: true`, a declared or existing mode denies read access to group and others (for example `600`), or a Windows access list restricts the file to the user. If the user cannot read the file at all, Furnish also hides the count.

### Restrict resource types

No other resource may declare one of Furnish's types, such as `Furnish/Package`. Furnish refuses to run when DSC finds one, whatever its version.

Your organization can limit which resource types apps may use (see [For admins](policies.md#the-policy)).

## Settings available to resources

Furnish passes its settings to every resource it runs as environment variables, so your own resources and commands can use them. `FURNISH_CONFIG__` variables hold every setting with the value in effect, as `furnish settings` shows it. `FURNISH_DETECTED__` variables hold what Furnish found out, such as where the NixOS configuration is.

The name is the setting's path in `settings.json`. Levels are separated by `__`, and the words of a name by `_`, in capitals:

| Setting | Variable |
|---|---|
| `updateOnLaunch` | `FURNISH_CONFIG__UPDATE_ON_LAUNCH` |
| `osSpecific.nixos.flakeAttribute` | `FURNISH_CONFIG__OS_SPECIFIC__NIXOS__FLAKE_ATTRIBUTE` |

Texts are passed as they are, `true` and `false` as words, numbers as digits, and lists and maps as JSON. A value nobody set and Furnish doesn't know is empty. Option values aren't passed: an app gets its own as parameters (see [Questions and options](catalog.md#questions-and-options)).

On NixOS, Furnish passes where the configuration is, whether a setting or a search found it:

| Variable | Value |
|---|---|
| `FURNISH_DETECTED__OS_SPECIFIC__NIXOS__CONFIGURATION` | the configuration's folder |
| `FURNISH_DETECTED__OS_SPECIFIC__NIXOS__CONFIGURATION_KIND` | `flake` or `channels` |
| `FURNISH_DETECTED__OS_SPECIFIC__NIXOS__CONFIGURATION_SOURCE` | `module` (Furnish's NixOS module), `policy`, `setting`, `etc-nixos`, `nh` or `nix-path` |
| `FURNISH_DETECTED__OS_SPECIFIC__NIXOS__CONFIGURATION_OWNER` | the folder's owner, as `<uid>:<user>` |
| `FURNISH_DETECTED__OS_SPECIFIC__NIXOS__CONFIGURATION_OTHERS_CAN_WRITE` | `true` if its group or everyone can write to it |
| `FURNISH_DETECTED__OS_SPECIFIC__NIXOS__FLAKE_ATTRIBUTE` | the name in `nixosConfigurations`, by default the host name |
| `FURNISH_DETECTED__OS_SPECIFIC__NIXOS__HOME_MANAGER_CONFIGURATION` | the Home Manager configuration's folder |

```yaml
- name: Show the configuration
  type: Microsoft.DSC.Transitional/RunCommandOnSet
  properties:
    executable: sh
    arguments: ["-c", "echo \"$FURNISH_DETECTED__OS_SPECIFIC__NIXOS__CONFIGURATION\""]
```

In the Furnish service, resources run as root, and the settings come from the admin policy and Furnish's defaults only, never from a user's own settings.

## Removal steps

Many resources can't remove what they set up. `File/Content` writes a file but doesn't delete it. `RunCommandOnSet` and the PowerShell script resources run their command or script every time. For such an app, list the steps that remove it under `metadata.furnish.uninstall`. They are DSC resources in the same format as `resources`, with conditions and `dependsOn`:

```yaml
metadata:
  furnish:
    uninstall:
      - name: delete the profile
        type: Microsoft.DSC.Transitional/RunCommandOnSet
        condition: "[equals(context().os.family, 'Linux')]"
        properties:
          executable: rm
          arguments: [-f, /etc/acme/profile.conf]
resources:
  - name: profile
    type: Microsoft.Filesystem.File/Content
    condition: "[equals(context().os.family, 'Linux')]"
    properties:
      path: /etc/acme/profile.conf
      content: "server = vpn.acme.example"
```

To uninstall the app, Furnish runs the removal steps in their order instead of the resources. The steps preview and `furnish uninstall --dry-run` show them. A removal step whose command exits with a code other than the expected one fails the uninstall. Afterwards Furnish tests the app's resources as usual. If they still find the app, the uninstall fails with a message that says so. The organization's list of allowed resource types and the checks on installer files apply to removal steps too.

Without removal steps, Furnish looks at each resource that applies on the computer. A resource can remove if its manifest has a `delete` operation or its `set` handles `_exist` (`handlesExist: true`). Furnish's own resources and `Microsoft.Windows/Registry` can, except a `Furnish/Command` without `remove`. If one of the app's resources can't, Furnish doesn't offer to uninstall the app: the app's page shows a note instead of the Uninstall button, and `furnish uninstall` refuses. `furnish check` warns about such apps.

## Dependencies

Declare dependencies by app ID within the same collection. Furnish installs required dependencies before the app. It selects optional dependencies by default, but users can clear them at installation time.

```yaml
metadata:
  furnish:
    dependencies:
      - app: homebrew
        required: true
        condition: "[equals(context().os.family, 'macOS')]"
      - app: fonts
```

A dependency can have a DSC `condition`, whether it is required or optional. Furnish includes the dependency when the expression is true and skips it when false. In this example, only macOS requires Homebrew, and fonts are optional on every system. Conditions can also use the app’s parameters and the [host information](#host-information) available to resource steps.

If a resource needs a tool that is missing, such as Homebrew on a Mac, the app shows "Needs Homebrew" instead of an Install button. A dependency can install the tool.

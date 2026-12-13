---
title: Install the privileged service
order: 36
group: Administrators
previous: admins
---
# Install the privileged service

Use the Furnish service to let standard users install approved apps without granting local administrator rights. The service runs system-wide steps from preset collections. Restrict access to a group and verify the collection source before enabling it.

<a id="people-without-administrator-rights"></a>

## Authorize standard users

By default, Furnish runs under the signed-in account. The operating system can prompt for credentials when a step needs elevated privileges.

To delegate installation, configure `service.allowedGroup` in [device policy](policies.md). Replace `staff` with the group you want to authorize. Install the service from an elevated terminal on each managed device.

```json
{ "service": { "allowedGroup": "staff" } }
```

```sh
sudo furnish service install     # on Windows: furnish service install, in an administrator prompt
```

| Platform | Service manager | Who can request installations in addition to root or SYSTEM |
|---|---|---|
| Windows | service `furnish`, running as SYSTEM | administrators in an elevated session, and members of `allowedGroup` |
| macOS | launchd daemon `io.github.furnish-self-service.furnish` | members of `allowedGroup`, including nested and directory groups |
| Linux | systemd unit `furnish` | members of `allowedGroup`; others need what polkit allows for `io.github.furnish.install` (by default an administrator password) |

### Secure the service executable

Run `furnish service install` from a system-wide installation. The command registers the executable you invoke. Standard users must have no write access to the executable or its parent directories.

On Unix, root must own the executable and its parent directories. Windows accepts SYSTEM, Administrators or TrustedInstaller. A binary in `~/.cargo/bin`, an AppImage in a home directory or the Homebrew cask does not meet these requirements. Use the system package for your platform.

The service uses `/usr/bin/git` on Linux and macOS. On NixOS it uses Git from the service’s `PATH`. On macOS, install Apple’s Command Line Tools alongside Furnish with `xcode-select --install` or your software deployment platform. The service can’t prompt for that installation.

The macOS launch daemon excludes `/usr/local/bin` and `/opt/homebrew/bin` because a Homebrew user may control those directories. See [Homebrew permissions](#macos-the-service-and-homebrew).

### Authorize updates and maintenance

The service sets up preset collections at startup. Clients need the permissions above to request setup, preview or apply updates, or list app versions through the service. These requests can run in the background, so Linux checks polkit without prompting for a password. If access is denied, automatic setup skips missing presets quietly. Explicit setup requests still report the refusal. For unattended updates, give the intended users access through `allowedGroup` or a suitable polkit rule.

Other local users can still trigger scheduled health checks and [revocation](policies.md#withdraw-an-installed-app). The service uses its own policy and installation records to decide what work is due. It logs health check failures in the journal of the `furnish` unit on Linux, `/var/log/furnish.log` on macOS and `C:\ProgramData\furnish\service.log` on Windows. The macOS and Windows logs are readable by administrators only.

The desktop app and CLI also record failed collection updates in `furnish.log` in the user's data folder. On macOS the default path is `~/Library/Application Support/furnish/furnish.log`, on Linux `~/.local/share/furnish/furnish.log`, and on Windows `%APPDATA%\furnish\furnish.log`. Each entry includes the UTC time, collection name and error. The file stays on the computer even when organization reporting is off. Furnish keeps up to 1 MiB in the current log and one previous file, `furnish.log.1`.

### Check service permissions and recovery

On Windows, Service Control Manager restarts the service after a crash or error. If startup fails, check `C:\ProgramData\furnish`. The service rejects links and directories writable by accounts other than SYSTEM and Administrators. Investigate unexpected ownership or permissions before making changes. Preserve any installation records and policy data before you let the service recreate its directory.

The service looks for DSC resources in its installation, its own `PATH` and the DSC installation directory. Each directory and all its parents must meet the same ownership and write restrictions as the service executable. A resource on a user’s personal `PATH` or in a user-writable Homebrew directory can’t run with elevated privileges.

The service applies the same checks to programs. It runs `brew` as the Homebrew owner, as described below.

For an install, the service reads the app from its own copy of a preset collection and checks the requested option values against the app's declarations and the policy. [Per-user apps](app-steps.md#run-steps-in-the-user-account) run in the user's account. If a per-user app needs a system rebuild, the service verifies the requested step against its preset collection before applying a NixOS declaration or adding an ordinary Nix package to the configuration. The app's file and command steps still run as the user who started the installation.

## macOS: the service and Homebrew

Homebrew refuses to run as root. So for `Furnish/Package`, the service runs `brew` as the account that owns Homebrew (`/opt/homebrew`, or `/usr/local/Homebrew` on Intel Macs). It never runs `brew` as root and needs no password for this.

Whoever can run programs as that account could take over the service's installs. So the service uses Homebrew only if:

- the account that owns it is an administrator (a member of `admin`),
- nobody else can change it: Homebrew's folder and the folders above it belong to that account or root, others can't write to them, and only the groups `admin` and `wheel` may.

Otherwise apps that need Homebrew show "Needs Homebrew that only administrators can change", with the reason. This happens, for example, when a user without administrator rights installed Homebrew and owns it. An administrator then has to give the folder to an administrator account, for example `sudo chown -R admin-account /opt/homebrew`, or remove Homebrew and install it again as an administrator.

Casks that run an installer package (`.pkg`), and the uninstall steps of many casks, call `sudo` themselves. The service has nobody to type a password, so allow it once:

```sh
sudo furnish service install --homebrew-sudo
```

This checks the same conditions and adds the file `/etc/sudoers.d/furnish-homebrew` (owner root, group wheel, mode 0440, checked with `visudo`):

```
admin-account ALL = (root) NOPASSWD: ALL
```

The rule names the account that owns Homebrew. It allows every command, because Homebrew runs its package installer, file removals and the casks' own scripts through `sudo`, and each of them already gives full control of the computer. A shorter list would protect nothing and would break casks. The rule gives nothing to standard users, since they can't run programs as that account. It does mean that the account can use `sudo` without its password. If the account belongs to a user, a program that user starts can then become root without asking. To avoid that, let a separate administrator account that nobody logs in to own Homebrew, and use `brew` through it (`sudo -u that-account -H /opt/homebrew/bin/brew …`).

`furnish service install` without `--homebrew-sudo` removes the file again, and so does `furnish service uninstall`. The service also removes it whenever it finds that Homebrew no longer meets the conditions. Without the file, the service still installs formulae and casks that need no `sudo`. Run `service install --homebrew-sudo` again after giving Homebrew to another account.

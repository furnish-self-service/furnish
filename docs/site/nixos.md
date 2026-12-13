---
title: Deploy Furnish on NixOS
order: 37
group: Administrators
previous: admins
---
# Deploy Furnish on NixOS

First decide which system manages installed packages. Use separate installation targets for centrally managed software and optional apps.

| Deployment model | Configuration |
|---|---|
| A central deployment tool owns the OS configuration | [Use profile-only mode](#externally-managed-workstations) to avoid local system rebuilds. |
| Furnish can update the system flake | [Enable declarative installation](#installing-apps-into-the-configuration) through the service. |
| Users manage their own packages and settings | [Configure Home Manager](home-manager.md). |

The module below installs Furnish. Enabling changes to the system configuration is a separate decision.

## NixOS

The flake provides the packages and a NixOS module:

```nix
{
  inputs.furnish.url = "github:furnish-self-service/furnish";
  # in the configuration, with furnish.nixosModules.default imported:
  services.furnish = {
    enable = true;
    policy.collections.preset = [{ name = "acme-it"; url = "https://github.com/acme/it-apps.git"; }];
    policy.collections.allowedUrlPatterns = [ "https://github[.]com/acme/[A-Za-z0-9_-]+[.]git" ];
    service.enable = true;
  };
  # furnish's binary cache: without it, Nix builds furnish from source on every update.
  nix.settings.extra-substituters = [ "https://furnish.cachix.org" ];
  nix.settings.extra-trusted-public-keys = [ "furnish.cachix.org-1:2kYBYAHpsUEykPAKjJ9a6IlwDPwjnq565I6cPtASA6k=" ];
}
```

Builds of the `main` branch are in the cache. The two `nix.settings` lines are needed because Nix reads a flake's own cache settings (`nixConfig`) only from the flake a command runs on, never from its inputs: `nixos-rebuild` doesn't ask about Furnish's cache and doesn't use it. For other revisions, Nix builds Furnish from source. The CLI and the desktop app share one build of their Rust dependencies, so they are compiled once.

Settings → About shows the running desktop’s source revision. A Nix package built from a locked Git revision uses a version such as `0.1.0-alpha+git.73b59dac28b3`. Nix exposes the locked commit and its timestamp even when the input URL used a release tag. The GitHub Actions alpha build number is available in Furnish’s published installers. Distributors building a numbered release from its matching source can override both the Nix derivation version and the embedded version with `furnish-gui.overrideAttrs { version = "0.1.0-alpha.332"; FURNISH_VERSION = "0.1.0-alpha.332"; }`. Run `furnish-gui --build-info` to inspect the installed desktop’s version, revision, target and source timestamp without opening a window.

Set `service.enable` to run the [privileged service](service.md#authorize-standard-users) and enable it in device policy. The service installs apps from preset collections. Members of `policy.service.allowedGroup` can request these installations without entering a password.

When Nix is the selected package manager and the selected configuration has Furnish’s apps input, a new `Furnish/Package` install goes into that configuration. For example, installing `jq` records it in `apps.json` and rebuilds NixOS or activates Home Manager. A collection can use the same package step on other operating systems. The `installInto` setting and the existing service permissions also apply to these installs.

Without a configured apps input, Furnish uses the user's Nix profile, or the shared `/nix/var/nix/profiles/furnish` profile when the service performs the install. Packages already installed in a profile keep that location. Steps that specify their own `nixpkgs` source or require particular versions also use the profile, where Furnish can select the requested build. Packages declared elsewhere in the configuration and programs detected through `command` keep their original ownership.

Packages from the NixOS configuration (`environment.systemPackages`, `users.users.<name>.packages`) and from Home Manager show as installed, with where they come from. Furnish finds them in the symlink farms NixOS and Home Manager build, such as `/run/current-system/sw`, and matches them by the package's name in nixpkgs. It doesn't install such a package a second time, doesn't update it, and refuses to uninstall it: you change it in the configuration. The app's page shows the package to remove there, for example `pkgs.jq`.

## Where the configuration is

Tell Furnish where the configuration is through the module:

```nix
services.furnish.nix = {
  configuration = "/home/alex/cfg";  # a string, so it stays the real folder and not a copy in the Nix store
  flakeAttribute = "alex-laptop";    # default: networking.hostName
};
```

The module writes these to `osSpecific.nixos` in `/etc/furnish/policy.json`, together with `services.furnish.policy`. It also writes `/etc/furnish/nixos.json` with what it knows when the system is built: the host name, `system.configurationRevision` if set, whether Home Manager's NixOS module is in use, the groups in `nix.trustedGroups` (see [Installing apps into the configuration](#installing-apps-into-the-configuration)), and its own version. When the policy or Furnish changes, a switch restarts the Furnish service once the service has finished what it is doing, so a switch that the service runs itself doesn't stop it midway. A flake can't name its own folder, because Nix evaluates a copy in the store, so the folder only comes from this option. Both values win over users's own setting, which the Settings page then shows as read-only. Users see the result on the Settings page and with `furnish settings`.

Without the option, users can set the folder in the app. Without either, Furnish searches, in this order, and takes the first configuration that passes a quick check:

1. `/etc/nixos/flake.nix`, following a symbolic link, as `nixos-rebuild` does;
2. the variables of nh: `NH_OS_FLAKE`, `NH_FLAKE`, `FLAKE`, also as NixOS sets them for sessions;
3. `nixos-config=` in `NIX_PATH`, else `/etc/nixos/configuration.nix` (channels).

The check reads the file and evaluates nothing. A `flake.nix` must mention `nixosConfigurations` and the flake attribute. A folder someone set only has to contain a `flake.nix` or `configuration.nix`. If the system reports `system.configurationRevision`, Furnish compares it with the folder's Git commit and says when they differ. When Furnish found the folder by searching, the Settings page offers the line to add to the configuration. Folders such as `~/nixos-config` or `~/dotfiles` are only offered as suggestions.

The Home Manager configuration comes from Furnish's Home Manager module (`services.furnish.nix.configuration` there, see [Installing apps into Home Manager](home-manager.md#installing-apps-into-home-manager)), `osSpecific.nixos.homeManagerConfiguration`, `HOME_MANAGER_CONFIG` or `~/.config/home-manager`.

The Furnish service ignores users's own settings for this. It takes the location from the policy or from places only root can change, such as `/etc/nixos`. The folder there can still belong to a user, for example when `/etc/nixos/flake.nix` links into a home folder. Furnish passes the folder's owner to its resources (see [Settings available to resources](app-steps.md#settings-available-to-resources)), so a rebuild as root can refuse a configuration that isn't root's (see [Installing apps into the configuration](#installing-apps-into-the-configuration)).

## Installing apps into the configuration

The configuration can hold ordinary Nix packages as well as apps that declare NixOS options. [Writing a collection](nix-resources.md#furnish-nixos) describes the resources. Furnish doesn't edit the configuration's files. Add these lines to its `flake.nix` once, next to the Furnish input:

```nix
inputs.furnish.url = "github:furnish-self-service/furnish";
inputs.furnish.inputs.nixpkgs.follows = "nixpkgs";
inputs.furnish.inputs.apps.url = "path:/var/lib/furnish/apps";
```

`/var/lib/furnish/apps` is a small flake that Furnish keeps, with the apps it installed in `apps.json`. The module creates it and adds its packages and options to the system, with no further imports. With `follows`, Furnish builds against your nixpkgs, and the apps' packages always come from it. `furnish settings` and the Settings page show the lines when they are missing.

An install needs the Furnish service (`services.furnish.service.enable`) and `services.furnish.nix.configuration`. Only the service changes the configuration, and it installs only the apps of preset collections. For an app from a collection that someone added themselves, Furnish names the collection and refuses. Preset the collection (`services.furnish.policy.collections.preset`) or list its Furnish address in `services.furnish.policy.endpoints`, and set `services.furnish.policy.service.allowedGroup` for standard users. The service:

1. writes the app into `apps.json`;
2. runs `nix flake update furnish/apps`, which changes only that entry of `flake.lock`;
3. builds the system and switches to it;
4. commits `flake.lock` if the repository had no other changes. Otherwise it leaves committing to you.

If the build fails, Furnish puts `apps.json` and `flake.lock` back. The switch's output is in the journal: `journalctl -u furnish-switch-to-configuration`. Steps 2 to 4 run as the account that owns the configuration's folder; only the switch runs as root. A folder that belongs to a user is rebuilt only when that user or root asks. Furnish refuses if anyone else can change the folder or a folder above it, with one exception: a group in `services.furnish.nix.trustedGroups` may.

The check keeps users who can't become root from changing what the service builds and switches to as root. Members of a group that may run any command as root gain nothing from changing the configuration. So by default the list has `wheel` when sudo (`security.sudo` or `security.sudo-rs`) or doas lets `wheel` run any command as root, as the rules NixOS adds for `wheel` do, and is empty otherwise. With `wheelNeedsPassword`, sudo and doas ask for the user's password, and changing the configuration lets them, or a program running as them, have it built as root without that password. A configuration in their own folder allows the same. If the folder belongs to root, steps 2 to 4 run as root, in a repository the group can change.

Its Git folder may belong to a member of a trusted group, as when an admin cloned the repository there. Git and Nix refuse to work as root in a repository whose Git folder belongs to someone else, so Furnish allows this one repository for those steps (Git's `safe.directory`) and otherwise uses root's own Git settings. What its commit adds to the Git folder stays changeable for the group (`core.sharedRepository = group`, unless the repository sets it). Furnish refuses if the Git folder belongs to someone outside the trusted groups, or if others or a group that isn't trusted can change it. The admins' own Git refuses the folder as long as it belongs to root; with `programs.git.enable`, `programs.git.config.safe.directory = [ "/etc/nixos" ];` allows it for everyone on the computer.

Set the list yourself for another group whose members can become root, or to `[ ]` to refuse every folder a group can write to. A folder everyone can write to is always refused, and the setgid bit makes no difference. A configuration that the admins share in `/etc/nixos`:

```nix
systemd.tmpfiles.rules = [ "d /etc/nixos 2775 root wheel -" ];
services.furnish.nix.configuration = "/etc/nixos";
# services.furnish.nix.trustedGroups = [ "wheel" ];  # the default with sudo or doas for wheel
```

By default, an app from a preset collection can set any NixOS option. To restrict the options these apps may set, configure `allowedOptions`.

```nix
services.furnish.nix = {
  allowedOptions = [ "programs.*.enable" "services.flatpak.enable" ];  # * stands for one part of the name
  rebuild = "boot";  # default "switch": switch now; "boot": when the computer starts next
};
```

An explicit list applies to both installation and module evaluation. An empty list allows packages only. Existing lists keep their meaning after an upgrade. Remove the setting to use the unrestricted default.

The module keeps Furnish's own source in the system, so the configuration still evaluates offline after a garbage collection. You can also run `nix flake update` yourself: the `furnish/apps` input stays where it points.

`flake.lock` records the folder `/var/lib/furnish/apps`. Evaluating the configuration on another computer, where that folder doesn't exist and the store doesn't have its content, fails with `error: path '/var/lib/furnish/apps' does not exist`. That happens in a CI job that runs `nix flake check`, or on a machine that builds or deploys this configuration. Point the input at Furnish's empty app list there:

```sh
nix flake check --override-input furnish/apps 'github:furnish-self-service/furnish?dir=nix/no-apps'
```

The computer itself keeps working, also when the folder is gone, as long as its store has the locked content.

## Externally managed workstations

Use this pattern when another deployment process owns NixOS generations, mandatory packages and upgrades of Furnish itself. It assumes a flake-based NixOS deployment, a trusted Git repository of reviewed apps, SSH commit signing and a multi-user Nix daemon. The example is a starting point for security review.

Copy [managed-nixos.nix](https://github.com/furnish-self-service/furnish/blob/main/docs/examples/managed-nixos.nix) beside the workstation flake. Include it in Git. Substitute a reviewed Furnish commit containing these policy features, your repository URL, the public signing key and an existing account. Resolve the inputs on the deployment host, check in `flake.lock` and deploy through the normal external process.

```nix
{
  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-25.11";
  inputs.furnish.url = "github:furnish-self-service/furnish/REVIEWED_40_HEX_COMMIT";
  inputs.furnish.inputs.nixpkgs.follows = "nixpkgs";

  outputs = { nixpkgs, furnish, ... }: {
    nixosConfigurations.workstation = nixpkgs.lib.nixosSystem {
      system = "x86_64-linux";
      modules = [
        ./configuration.nix
        (import ./managed-nixos.nix {
          inherit furnish;
          packageSource = nixpkgs.outPath;
          catalog = "https://git.example.org/it/optional.git";
          signingKey = "ssh-ed25519 REPLACE_WITH_PUBLIC_KEY";
        })
        { users.users.alice.extraGroups = [ "furnish-users" ]; }
      ];
    };
  };
}
```

The example imports the module, locks self-update off, disables personal collections, requires signed commits and selects strict profile-only deployment from the system's locked source. Omit the mutable apps input for a new fleet. Keep the module in rollback generations. Only add approved accounts to `furnish-users`. They can change the shared software for everyone. Review polkit rules for other users. They do not need wheel membership or Nix daemon trusted-user privileges.

Publish this as `apps/greeting.dsc.yaml` in the catalog and sign the commit with the corresponding private key. Keep private keys off the workstations.

```yaml
metadata:
  furnish:
    description: GNU Hello
    categories: [Tools]
resources:
  - name: Greeting
    type: Furnish/Package
    properties: { packageManager: nix, name: hello }
```

On a workstation where the OS does not already provide Hello, sign in again after group changes and run the following as the approved user.

```sh
furnish install org/greeting --dry-run
furnish install org/greeting
hello
# After deploying a reviewed source change or publishing a signed catalog update
furnish collection update org
furnish install org/greeting
furnish uninstall org/greeting
```

Compare `readlink -f /nix/var/nix/profiles/system`, the deployment's lockfile and `/var/lib/furnish/apps/apps.json` before and after each Furnish operation. Only the external deployment should change the system. The module includes `/nix/var/nix/profiles/furnish` in the session profiles. For desktop apps verify `share/applications` under that profile and its `share` directory in `XDG_DATA_DIRS`. Refresh the desktop's launcher index or sign out and back in after first activation.

### Prebuild and retain approved software

On a trusted builder for each target architecture, use the same locked input as the workstation. For example, expose `packages.x86_64-linux.greeting = nixpkgs.legacyPackages.x86_64-linux.hello;` in the flake outputs. Build, sign and copy its closure to an existing organizational cache with authenticated write access.

```sh
out=$(nix build --no-link --print-out-paths .#greeting)
nix store sign --recursive --key-file /secure/builder/cache-key "$out"
nix copy --to "$ORG_CACHE_WRITE_URL" "$out"
```

Distribute the verified public key and read URL through reviewed daemon settings (`extra-trusted-public-keys` and `extra-substituters`). Keep signature verification on. The example adds no cache trust. Test retrieval on a clean target, retain closures and source inputs through the rollback window, and prebuild before promoting every new lock. Offline use needs the source, locked inputs and package closure already local. A reachable cache can still require credentials. An uncached build may need downloads. Initial catalog fetch and later signed updates require repository access.

### Activation and recovery

A running authorized command can finish across a switch. Native resources read policy when dispatched, so later steps may fail under the new policy. Queued mutations authorize after acquiring the service operation lock. The module requests a restart when idle. Check `systemctl status furnish`, `journalctl -u furnish`, `/etc/furnish/policy.json` and the dry run if a request fails. Verify signing keys, group membership, source availability and the package's version requirements. Check `nix profile list --profile /nix/var/nix/profiles/furnish` before retrying.

Rollback restores the OS policy and pin independently of the shared profile. Reconcile approved apps with another install after checking the preview. If an app is mandatory, manage it in the OS. Use [explicit withdrawal](policies.md#withdraw-an-installed-app) for managed apps. An optional [reporting identity](reports.md#machine-identity) can correlate sessions. Review all trusted resources as privileged code. Neither catalog restrictions nor profile-only deployment prevent arbitrary executable files from running.

CI evaluates the module with local fixtures in `tests/nixos-managed.nix`. Run `nix build -L .#checks.x86_64-linux.nixos-managed` on a KVM-enabled builder for the non-admin installation, overlapping activation, update, rollback and removal test. The separate service test covers SSH signing.

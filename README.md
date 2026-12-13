<img src="logo.svg" alt="furnish logo: a white armchair on a teal tile" width="96" align="right">

# Furnish

Furnish is a self-service app catalog for Windows, macOS and Linux. IT teams publish approved apps in Git. Users choose the apps they need, preview changes and track installation progress on their devices.

[Install Furnish](https://furnish-self-service.github.io/#install) · [Browse the guides](https://furnish-self-service.github.io/docs/) · [View releases](https://github.com/furnish-self-service/furnish/releases)

![Discover shows recommended apps and the full catalog.](docs/site/images/discover.webp)

## Choose a deployment model

| Your environment | How to deploy |
|---|---|
| Users administer their own devices | Publish a [collection](docs/site/collections.md) in Git. Users add its URL in **Collections**. |
| IT manages a fleet of devices | Distribute [device policy](docs/site/policies.md) through your management platform. Authorize standard users to install approved apps through the [privileged service](docs/site/service.md). |
| Remote users need private apps | Configure an [endpoint](docs/site/endpoint.md) for organization sign-in and optional OpenTelemetry reporting. |
| A central deployment tool manages NixOS | [Use profile-only mode](docs/site/nixos.md#externally-managed-workstations) for optional software while the deployment tool manages system generations. |

## How it works

Each collection is a Git repository. An app definition uses [DSC v3](https://learn.microsoft.com/powershell/dsc/overview) to describe packages, files and configuration. Furnish embeds the DSC engine, checks the current state on each device and runs the steps needed to reach the desired state. Collections can also group apps into kits and recommend software by role.

Furnish can run steps with administrator privileges. Only add collections you trust. For shared deployments, restrict repository access and [require signed commits](docs/site/policies.md).

## Try the example catalog

Install the [stable release](https://github.com/furnish-self-service/furnish/releases/latest). For macOS on Apple silicon, run `brew install --cask furnish-self-service/tap/furnish`. See the [installation guide](docs/site/install.md) for Windows and macOS signing information and Linux package instructions. The Linux repository [signing key](packaging/repo/gpg-key.asc) has fingerprint `3A87 437D E7A2 B5DE 9436  AD89 8C29 D9C7 FFF4 823E`.

Add the example collection and list its apps.

```sh
furnish collection add https://github.com/furnish-self-service/self-service-example.git
furnish list
```

```
   App          Collection  Categories             Description
✓  firefox      example     Internet               ★ Web browser from Mozilla.
✓  git          example     Development            Distributed version control system.
·  thunderbird  example     Communication, Office  ★ Email, calendar and contacts.
```

✓ is installed, · not installed, ★ recommended for you.

## Publish a cross-platform app

Save this definition as `apps/slack.dsc.yaml` in a collection. The conditions select WinGet on Windows and Homebrew on macOS.

```yaml
# apps/slack.dsc.yaml
metadata:
  furnish:
    description: Team chat with channels, huddles and file sharing.
    categories: [Communication]
    icon: icons/slack.svg
resources:
  - name: slack (winget)
    type: Furnish/Package
    condition: "[equals(context().os.family, 'Windows')]"
    properties:
      name: SlackTechnologies.Slack
  - name: slack (Homebrew)
    type: Furnish/Package
    condition: "[equals(context().os.family, 'macOS')]"
    properties:
      name: slack
```

## Docs

- [Get started](docs/site/index.md): installing Furnish and adding a collection.
- [Using the app](docs/site/using.md): installs, updates, options.
- [Command line](docs/site/cli.md): the `furnish` command.
- [Writing a collection](docs/site/collections.md): apps, kits, questions, private repositories.
- [For admins](docs/site/admins.md): the policy, sign-in without a VPN, branding, the Furnish service, NixOS.
- [Endpoint reference setup](packaging/endpoint): the proxy for signing in from outside the network.
- [DSC v3 guide](docs/dsc-v3-guide.md): how DSC v3.3 behaves, checked against its source code.
- [authoring-dsc-v3 skill](.claude/skills/authoring-dsc-v3/SKILL.md): rules and a tested example for writing DSC v3 documents. Claude Code loads it in this repository; copy the folder to use it in yours.

Follow the [writing guide](docs/writing.md) and run `scripts/check-prose.sh` before submitting documentation. The website sources are in [`docs/site/`](docs/site); `docs/screenshots/run.sh` retakes the screenshots.

## Development

Use the cargo aliases `cargo b`, `cargo t` and `cargo r`: a plain debug build fails without PowerShell, because a DSC build script runs `pwsh` in debug builds, and the `fast` profile avoids that. `cargo cw` checks the Windows build from Linux (needs `mingw-w64-gcc`). `tests/e2e.sh` installs and uninstalls against a fake package manager; the other scripts in `tests/` cover the desktop app, the Furnish service, packages, Nix, private repositories and the endpoint.

The desktop app is in `gui/` (Tauri 2 and Svelte): `cd gui && npm ci && npx tauri dev -- --profile fast` runs it, `npm run bundle` builds its installers with the CLI inside, and `gui/scripts/dev-desktop-entry.sh` gives development builds their icon on Linux desktops. `packaging/linux/build.sh` builds the published Linux packages on Ubuntu 22.04.

The installers include DSC's own resources (`packaging/dsc.json`). `node scripts/fetch-dsc.mjs target/fast/dsc` puts them beside a development build, where Furnish finds them too.

`vendor/tree-sitter-dscexpression` holds grammar sources that DSC generates at build time; `scripts/vendor-dsc-grammar.sh <tag>` regenerates them for a new DSC version.

## License

MIT. The installers contain open-source components under their own licenses, listed in [THIRD-PARTY-LICENSES.html](THIRD-PARTY-LICENSES.html) (`node scripts/licenses.mjs` regenerates it).

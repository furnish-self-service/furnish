---
title: Create an app collection
order: 20
group: Collection authors
---
# Create an app collection

Publish an app by adding a YAML file to a Git repository called a **collection**. Start with one app in `apps/`. Add kits, icons and translations as you expand the catalog.

## Set up the repository

Use this layout for the collection root.

```
collection.yaml          # the collection's icon and the questions it asks
apps/<app>.dsc.yaml      # one file per app
kits/<kit>.yaml          # apps that are installed together
locales/<lang>.yaml      # translations, one file per language
icons/                   # images the files above refer to
```

## Apps

Create `apps/gimp.dsc.yaml` for an app with the ID `gimp`. The CLI, dependencies and device policy use this filename as the ID without the `.dsc.yaml` suffix. Keep it stable when you rename the app in the catalog.

In the [DSC v3](https://learn.microsoft.com/powershell/dsc/overview) document, use `metadata.furnish` for the catalog entry and `resources` for the installation steps. This example uses a different package ID for WinGet.

```yaml
metadata:
  furnish:
    name: GIMP                # shown instead of the ID; optional
    description: Image editor for photo retouching, image composition and painting.
    categories: [Graphics, Photo]
    icon: icons/gimp.svg
resources:
  - name: GIMP
    type: Furnish/Package
    properties:
      name: gimp
      namesByManager:
        winget: GIMP.GIMP.3
```

Furnish evaluates each step’s condition on the target computer. An app with no applicable steps is hidden. Installation stops on a failed step and reports any resource still outside its desired state after the final check. Uninstall applies the steps in reverse order unless you supply [removal steps](app-steps.md#removal-steps).

## Test and publish

1. Run `furnish check` at the repository root. Resolve validation errors before publishing.
2. Add the collection to Furnish on a test device. Run `furnish install gimp --dry-run` and verify the selected package manager and package name.
3. Test installation and removal on each target platform. Commit your changes and [publish the revision](collection-updates.md) that users should receive.

See the [example collection](https://github.com/furnish-self-service/self-service-example) for complete definitions.

| What you want to do | Guide |
|---|---|
| Install software or require a specific version | [Packages and installers](packages.md) · [Version requirements](versions.md) |
| Configure a machine | [Files and directories](files.md) · [Commands](commands.md) · [NixOS resources](nix-resources.md) |
| Choose steps by platform, set dependencies or customize uninstall | [App conditions and lifecycle](app-steps.md) |
| Group apps or tailor the catalog to different users | [Kits and catalog presentation](catalog.md) |
| Test changes before publishing | [Validation and CI](validation.md) |

## Private repositories

Choose how users authenticate to the Git host.

- **HTTPS**. Furnish stores credentials in the operating system’s credential store and sends them only to the repository that requested them. Run `furnish collection add <url> --username alice` to enter a password or access token at the prompt. For automation, use `--password-stdin`.
- **SSH**. Furnish uses your existing Git configuration, SSH keys, `ssh-agent` and `~/.ssh/config`. Connect once with `ssh` to verify the server’s host key.

Git credential helpers and credentials in the URL also work. For centrally managed access, see [Organization sign-in](sign-in.md).

![The add form with the login fields for a private HTTPS repository.](images/private-collection.webp)

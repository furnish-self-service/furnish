# Writing for Furnish users, IT teams and collection authors

Start with the task and identify who controls it. Someone installing an editor needs the name of the button and a way to check progress. An administrator enabling the same installation needs its scope, authorization requirements and rollback behavior.

## Terms and evidence

These choices reflect language in public issue reports and product documentation. We have no survey data on how often Furnish customers use each term.

| Audience and task | Wording to use | Evidence |
|---|---|---|
| Users browsing the catalog | Find, install, update and uninstall an app. Name the screen and the next step when an installation fails. | [Microsoft Company Portal user guide](https://learn.microsoft.com/en-us/intune/user-help/apps/install-apps-windows) and [Jamf Self Service](https://www.jamf.com/products/jamf-pro/) |
| IT teams distributing apps | Deploy across a fleet, configure managed devices, enable self-service for standard users. Distinguish an available app from a required installation. | [Intune app assignments](https://learn.microsoft.com/en-us/intune/app-management/deployment/assign-groups), [Fleet self-service dependencies](https://github.com/fleetdm/fleet/issues/50614) and [Munki optional installations](https://github.com/munki/munki/issues/1410) |
| Admins retiring an app | Say whether the change hides the app, blocks installation or removes an existing installation. Explain when manual review is required. | [Furnish withdrawal requirements](https://github.com/furnish-self-service/furnish/issues/153) |
| NixOS administrators | Name the owner of the system configuration. Distinguish a profile installation from activating a system generation. | [Managed workstations](https://github.com/furnish-self-service/furnish/issues/156), [profile-only installs](https://github.com/furnish-self-service/furnish/issues/151) and the [NixOS manual](https://nixos.org/manual/nixos/stable/) |
| Collection authors | Describe the desired state, how to test it and what repair or removal changes. Use one concrete example per decision. | [Furnish health checks](https://github.com/furnish-self-service/furnish/issues/144) and the [DSC reference](dsc-v3-guide.md) |

## Editorial checks

- Use **Furnish** for the product and `furnish` for the executable. Keep paths, package IDs, policy keys and command names in code formatting. Preserve exact UI labels.
- Describe the catalog users see. Introduce a **collection** as the Git repository that defines its apps. Use **kit** for a group of apps users install together.
- Explain scope before listing commands. Identify whether a change affects one account, a managed device or a fleet. Call out local administrator rights and service permissions separately.
- A recommendation helps users find software. `autoInstall` requests installation once at first launch. A package version requirement constrains acceptable versions. Avoid promising continuous enforcement for any of these.
- Write a heading that names a task or decision. Show how to verify the result. Preserve existing links when you rename a section.

Run `scripts/check-prose.sh` from the repository root. CI checks the current guides, READMEs and DSC reference with the rules in [docs/vale/Furnish](vale/Furnish/). The website uses the same rules for its HTML source. Release notes and historical guide snapshots retain the wording of their release. To check a specific file, pass its path to the script. On non-Linux systems, install [Vale](https://vale.sh/) locally first.

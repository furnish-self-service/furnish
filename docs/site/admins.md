---
title: Deploy Furnish across your fleet
order: 30
group: Administrators
---
# Deploy Furnish across your fleet

Use Furnish to offer approved software on managed Windows, macOS and Linux devices. Decide which apps users can install on demand, which apps IT installs at first launch and which settings users can change.

## Pilot a deployment

1. [Create a collection](collections.md) with one app. [Validate it](validation.md) for your target operating systems.
2. [Install Furnish](install.md) on a test device. Use [device policy](policies.md) to add your collection as a preset. Configure trusted signing keys before granting elevated access.
3. For users without local administrator rights, [install the privileged service](service.md) and authorize a test group.
4. Sign in with a standard account. Preview and install the app, verify the result in **Activity**, then test updates and removal.
5. Roll out the tested policy with your device management platform. If you enable [installation reports](reports.md), review failures by device and app before expanding the rollout.

## Manage an existing deployment

| Task | Guide |
|---|---|
| Stage catalog changes and control rollback | [Manage collection releases](collection-updates.md) |
| Give remote users access to private catalogs | [Configure sign-in](sign-in.md) and [deploy the endpoint](endpoint.md) |
| Retire an approved app | [Withdraw an installed app](policies.md#withdraw-an-installed-app) |
| Customize the desktop app for your organization | [Configure branding](branding.md) |
| Keep optional apps separate from the OS configuration | [Managed NixOS workstations](nixos.md#externally-managed-workstations) |
| Deploy software per user with Nix | [Home Manager](home-manager.md) |

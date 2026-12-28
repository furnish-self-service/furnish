---
title: Get started with Furnish
order: 1
group: Using Furnish
---
# Get started with Furnish

Use Furnish to find and install apps your IT team makes available for Windows, macOS and Linux. A **collection** is a Git repository that defines the apps in your catalog. You can connect to one with a Furnish address or a Git URL.

## Add a collection

1. [Install Furnish](install.md) if it isn’t already on your device.
2. Open **Collections**. If IT already added your collection, go to **Discover**.
3. Otherwise, add the Furnish address or Git URL from IT. If a browser window opens, sign in with your work account.
4. Answer any setup questions. Your answers can determine which apps Furnish recommends.

To try the [example collection](https://github.com/furnish-self-service/self-service-example), add its Git URL in **Collections** or run this command.

```sh
furnish collection add https://github.com/furnish-self-service/self-service-example.git
```

## Install your first app

Open **Discover** and select an app. Expand **What this sets up** to review the changes and any administrator permissions it needs. Choose **Install**, then open **Activity** to follow the installation. You can find the app under **Installed** when it finishes.

## Next

| I want to… | Start here |
|---|---|
| Update an app or resolve a failed installation | [Updates and recovery](app-updates.md) |
| Install from a terminal | [Furnish CLI](cli.md) |
| Publish apps for my team | [Create a collection](collections.md) |
| Roll out self-service software to managed devices | [Deployment guide for IT](admins.md) |

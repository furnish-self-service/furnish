---
title: Install for your account
order: 3
group: Using Furnish
previous: index
---
# Install for your account

Choose a per-user installation if you don’t have local administrator rights. Furnish installs in your user profile. IT policy still applies to the apps you install.

## Windows x64

Download the **Windows x64 current-user installer** from the [installation page](https://furnish-self-service.github.io/#install). Run the setup file. It includes Git and Git LFS. The desktop app also requires WebView2.

Run a newer current-user installer to update Furnish. To remove it, open **Settings → Apps → Installed apps** in Windows.

## macOS on Apple silicon

Open the [disk image](https://furnish-self-service.github.io/furnish/stable/furnish-macos.dmg). Drag `furnish.app` into `~/Applications`. Create that folder in your home directory if it doesn’t exist.

Run the CLI from `~/Applications/furnish.app/Contents/MacOS/furnish`.

## Linux current-user install

On the [installation page](https://furnish-self-service.github.io/#install), select **Linux** and download the **Linux x86-64 user archive**. Open a terminal in the download directory and replace `<version>` with the version in the filename.

```sh
mkdir -p -m 700 "$HOME/.local/opt"
tar -xzf "furnish_<version>_linux-x86_64_user.tar.gz" -C "$HOME/.local/opt"
```

Start the desktop with `"$HOME/.local/opt/furnish/bin/furnish-gui"`, or run the CLI directly:

```sh
"$HOME/.local/opt/furnish/bin/furnish" --version
"$HOME/.local/opt/furnish/bin/furnish" --help
```

The desktop uses GTK 3, WebKitGTK 4.1 and Ayatana AppIndicator from the host. If it reports a missing shared library on a managed machine, use the static CLI or ask IT to provide the desktop libraries. Both interfaces use Git and Git LFS for collections. Check that `git --version` and `git lfs version` work in your account.

### Update Furnish on Linux

Since v0.2.0, the desktop verifies signed archives and updates automatically when idle in the tray. Select Stable or Alpha in **Settings → About**, or run `"$HOME/.local/opt/furnish/bin/furnish" self-update` to update immediately. Keep the extracted directory and its parent owned by your account and writable only by you. The updater replaces the entire extracted directory in one filesystem operation, so keep user files outside it.

### Recover a previous installation

Quit Furnish, including its tray process. Move the extracted `$HOME/.local/opt/furnish` folder aside and extract the new user archive into the same parent directory. Launch the new copy and check its version before deleting the old folder.

### Uninstall Furnish

Quit Furnish and delete the extracted `furnish` folder. Your settings and collections stay in the data directory shown under **Settings → About → Data folder**.

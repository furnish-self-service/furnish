---
title: Customize the desktop app
order: 35
group: Administrators
previous: admins
---
# Customize the desktop app

Set a display name, logo and accent color in [device policy](policies.md) so users recognize your organization’s catalog. Preview the result in light and dark mode. Check the tray icon separately because small icons need a simpler design.

## Branding

This example uses an SVG from the preset collection `acme-it`. Deploy the collection and logo with the policy.

```json
{ "branding": { "name": "Acme Apps", "logo": "acme-it/icons/logo.svg", "accent": "#c2410c" } }
```

The app then shows your name, logo and color. Furnish derives the lighter and darker shades of the color and keeps text in it readable in light and dark mode. `accentDark` sets the color for dark mode, and `theme.light` and `theme.dark` set any other color of the app.

![Furnish as "Acme Apps" with an orange accent.](images/branded.webp)

### Check where the logo appears

Use an SVG, PNG, JPEG or WebP file up to 1 MB. Supply an absolute path or a path inside a preset collection. Convert SVG text to paths so it renders in icons.

| Location | Expected behavior |
|---|---|
| Running app, taskbar, Dock, system tray and macOS menu bar | Furnish uses the organization’s logo in its original colors. |
| Linux application menu and Wayland taskbar | Furnish creates a per-user desktop entry on launch. Removing the branding restores the packaged entry. Existing personal launcher customizations stay in place. |
| Windows Start menu, pinned Windows taskbar buttons and macOS Launchpad | These keep the original Furnish icon. |

### Configure a monochrome tray icon

Set `trayIcon` to use a separate design for the system tray.

```json
{ "branding": { "logo": "acme-it/icons/logo.svg", "trayIcon": "acme-it/icons/tray.svg" } }
```

Draw it in black on a transparent background, as a square or close to it. Furnish shows it the way each system shows its own tray icons:

| System | The tray icon |
|---|---|
| Windows | black on a light taskbar, white on a dark one |
| macOS | as a template image: the menu bar colors it for light and dark mode |
| Linux | white, or black when the desktop uses light colors (on GNOME always white, since its top bar is dark) |

Furnish uses `trayIcon` if it can read it, otherwise the logo, otherwise its own icon. It follows when the policy or the theme changes while it runs.

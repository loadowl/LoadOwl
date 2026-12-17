# LoadOwl artwork

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="wordmark-on-dark.svg">
  <img alt="LoadOwl" width="336" src="wordmark-on-light.svg">
</picture>

**Your PC's vitals, right on the taskbar.**

The Pixel Owl has two raised ears, square eyes and stepped wings. Use the full name **LoadOwl** in prose. The wordmark has outlined lettering and needs no font files. Settings uses Segoe UI. The taskbar widget uses Segoe UI Variable Text.

| Asset | On light surfaces | On dark surfaces |
| --- | --- | --- |
| Wordmark | [SVG](wordmark-on-light.svg) | [SVG](wordmark-on-dark.svg) |
| Pixel Owl | [SVG](owl-on-light.svg) · [512 px PNG](owl-on-light.png) | [SVG](owl-on-dark.svg) · [512 px PNG](owl-on-dark.png) |
| One color | [SVG](mono-on-light.svg) · [512 px PNG](mono-on-light.png) | [SVG](mono-on-dark.svg) · [512 px PNG](mono-on-dark.png) |

Keep a margin of at least two grid squares around the standalone owl. Use a flat background behind the transparent eye cutouts. Scale the 16 × 16 grid by whole numbers where possible. For small sizes, use the supplied app icons.

## Windows icon

![16 px](icons/16.png) ![20 px](icons/20.png) ![24 px](icons/24.png) ![32 px](icons/32.png) ![40 px](icons/40.png) ![48 px](icons/48.png) ![64 px](icons/64.png)

![256 px](icons/256.png)

The [ICO](loadowl.ico) contains all eight [PNG sizes](icons/). The [editable app icon](app.svg) places the owl on a Midnight Navy tile so its outline stays visible in light and dark shells. The smallest icon uses a dedicated 14 × 14 silhouette inside the tile.

## Palette

| Color | Hex | Role |
| --- | --- | --- |
| Midnight Navy | `#080F27` | Midnight Navy skin and app icon |
| Owl Amber | `#FFAA00` | Eyes, accent bars and selected readings |
| Warm Ivory | `#FFF6E2` | Main text and reversed artwork |
| Slate | `#64748B` | Dividers |

In the [latest Windows build](https://github.com/loadowl/LoadOwl/releases/latest/download/LoadOwl-Setup.exe), the shared widget defaults to **Follow Windows**, a Blue accent and 75% background opacity. Choose **Midnight Navy** and **Skin default** for the brand colors. Only the widget background blends with the taskbar. High contrast keeps a solid background.

<img src="../../docs/navy.png" width="400" alt="Midnight Navy widget with amber bars and solid values">

[See the Midnight Navy dashboard](../../docs/popup.png) · [Compare all four light and dark layouts](../../docs/widget-layouts.png)

Use [palette.json](palette.json) for the exact values. Keep Slate for graphical separators. Secondary text uses a lighter tint for legibility. Windows contrast themes take priority over the whole palette.

## Rebuild the assets

Edit the grids, colors and letter outlines in [scripts/brand.mjs](../../scripts/brand.mjs). From the repository root, use Node.js 22.2 or later and run `node scripts/brand.mjs`. Run `node scripts/brand.mjs --check` to compare the generated files with the checked-in set. Use the same Node version for byte comparisons because PNG compression can change. No packages are required. The Windows build uses the committed ICO directly.

The artwork and generation script use the project's [MIT license](../../LICENSE).

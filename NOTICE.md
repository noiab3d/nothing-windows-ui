# Notices

## Trademarks

"Nothing", "CMF" and all related names, logos, products and trademarks belong to Nothing Technology Limited. This project is not affiliated with, endorsed by or sponsored by Nothing Technology Limited. They are named only to describe which products this app works with.

## Third-party work

| What | From | License |
|---|---|---|
| Protocol knowledge; per-model data in `models.json` | [ear-web](https://github.com/radiance-project/ear-web) by the radiance-project contributors | GPL-3.0 |
| Reference for the fit test and unsolicited frames | [nothingx-pc](https://github.com/debarkak/nothingx-pc) | See that project |
| Doto, Space Grotesk and Space Mono fonts, in `fonts/` | Their authors, via Google Fonts | SIL Open Font License 1.1, see `fonts/` |
| Sans tray numerals in `digits.a8` and their previews | [Inter](https://github.com/rsms/inter), Copyright (c) 2016 The Inter Project Authors | [SIL Open Font License 1.1](fonts/OFL-Inter.txt) |

Because `models.json` is derived from ear-web, this project is released under the GPL-3.0 too.

The app uses [Tauri](https://tauri.app) and other crates, listed with their licenses in `rust/src-tauri/Cargo.lock`.

## Tray artwork

The Device icon uses a solid earbud silhouette drawn for this project with the CMF Buds icon in Nothing X as a visual reference. The Classic numerals follow the original tray icon's 3 × 5 grid. Dot Grid, Mosaic, Wide, Segmented, Outline and Soft Dots use geometric drawings. Nothing OS lock-screen clocks inspired Mosaic, Wide and Segmented.

The settings preview sheet (`tray/samples.png`) contains alpha masks rendered by the app's tray renderer at 65% left and 80% right. Each row holds one style with the light and dark taskbar versions side by side.

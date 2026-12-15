# PMVHeaven

An ad-free Windows desktop client for [PMVHaven](https://pmvhaven.com), built with [Tauri 2](https://tauri.app/) and [Svelte 5](https://svelte.dev/).

## Features

- **Browse and discover:** trending, search, uploader pages and a filter panel (sort, tags, models, music, duration, rating, views) with autocomplete, saved presets and infinite scroll. Cards show hover previews, rating colours and a badge on videos you've watched.
- **Player:** HLS playback through a local media proxy, with quality, speed, loop, picture-in-picture, theater mode, scrub thumbnails, keyboard shortcuts and media keys.
- **Queue:** a resizable side rail with a drag-to-reorder queue. Video cards have *Play next* and *Add to queue*.
- **Your account:** sign in to pmvhaven.com for likes, subscriptions, comments and playlists (create, add, remove, follow). History and favorites sync both ways.
- **Sync you control:** history, watch progress, favorites and watch later sync between your computers through a folder you choose: any synced folder (OneDrive, Syncthing, a network share…), a Dropbox app folder or Google Drive.
- **Updates:** on launch the app checks this repository's releases and offers newer versions.

## Install

Download `PMVHeaven-<version>-x86_64-setup.exe` from the [latest release](https://github.com/goonedoutgames/pmvheaven/releases/latest) and run it. It needs the WebView2 runtime, which Windows 10 and 11 already include. Installing a newer version updates the app in place.

Data from v2 is imported on first launch.

## Develop

Requires Node 22, [pnpm](https://pnpm.io/) and stable Rust.

```powershell
pnpm install
pnpm tauri dev
```

Checks: `pnpm check` (TypeScript and Svelte) and `cargo test --lib` in `src-tauri`.

Build the installer locally with `pnpm tauri build --bundles nsis`. It lands in `src-tauri/target/release/bundle/nsis/`.

## Releases

[`.github/workflows/build.yml`](.github/workflows/build.yml) builds the Windows installer on every push and pull request; download it from the run's artifacts.

To publish a release:

1. Set the same version in `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml` and `package.json`.
2. Commit, then push a matching tag, for example `v3.0.1`.

CI checks that the tag matches the version, builds the installer and publishes a GitHub release with the installer and its SHA-256 checksum attached.

Dropbox and Google Drive sync need app credentials, baked in at build time from these optional repository secrets: `PMV_DROPBOX_APP_KEY`, `PMV_GOOGLE_CLIENT_ID` and `PMV_GOOGLE_CLIENT_SECRET`. Without them, folder sync still works, and users can enter their own keys in Settings.

## Layout

```
src/            Svelte UI (pages, components, lib)
src-tauri/src/  Rust backend: PMVHaven client, media proxy, store, sync
assets/         App icon and brand artwork
```

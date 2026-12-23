<p align="center">
  <img src="assets/rustify_logo.png" width="104" alt="Rustify logo">
</p>

<h1 align="center">Rustify</h1>

<p align="center">
  <a href="README_UK.md">Українська</a>
  &nbsp;·&nbsp;
  <strong>English</strong>
  &nbsp;·&nbsp;
  <a href="README_RU.md">Русский</a>
</p>

<p align="center">
  <strong>A light Spotify player for Windows, written in Rust. The official Spotify Soloist plays the music.</strong>
</p>

<p align="center">
  <a href="https://github.com/r1pperI/rustify/actions/workflows/test.yml"><img src="https://github.com/r1pperI/rustify/actions/workflows/test.yml/badge.svg?branch=main" alt="Windows build"></a>
  <img src="https://img.shields.io/badge/platform-Windows%20x64-5A67D8?style=flat-square" alt="Platform: Windows x64">
  <a href="LICENSE"><img src="https://img.shields.io/github/license/r1pperI/rustify?style=flat-square" alt="MIT license"></a>
</p>

<p align="center">
  <img src="docs/screenshots/home.png" alt="Home. The names in the picture are made up" width="100%">
</p>

Rustify has its own interface and does not need the Spotify app on your PC. [Spotify Soloist](https://developer.spotify.com/documentation/soloist), Spotify's small player without a window, fetches and plays the music in the background, and Rustify controls it. Rustify does not decrypt Spotify's files.

This is an independent project. It is not made or endorsed by Spotify.

## What you need

- 64-bit Windows 10 or 11.
- **Spotify Premium** for Spotify's music. Spotify gives keys for Soloist to Premium accounts only. Without Premium, Rustify plays the music files on your computer.
- A phone or another device with the Spotify app in the same network, once, to connect Soloist.

## Download

Finished versions are under [Releases](https://github.com/r1pperI/rustify/releases).

If there is none yet, take the newest build: open the latest successful run under [Actions](https://github.com/r1pperI/rustify/actions/workflows/test.yml) and download **Rustify-windows-x86_64** from **Artifacts**. GitHub asks you to sign in for that.

You get two programs. **Setup** installs Rustify for your Windows account, and the other `.exe` runs without installation. They are not signed, so Windows SmartScreen may warn you.

**Mac:** there is a trial version for Apple Silicon. [How to install it](MACOS.md).

## First start

<p align="center">
  <img src="docs/screenshots/setup.png" alt="The three steps on Home" width="100%">
</p>

Start Rustify and sign in to Spotify. Home then shows three steps:

1. **Install.** Rustify downloads Soloist from Spotify's server and checks Spotify's signature. If you already have Soloist, press **Choose…** and select `soloist.exe`.
2. **Get a key.** Create a [Soloist key](https://developer.spotify.com/dashboard/soloist) on Spotify's site with your own Premium account, copy it and press **Paste** in Rustify. The key is personal, so do not share it.
3. **Choose Rustify in the Spotify app.** Play a song on your phone, tap the devices icon and choose **Rustify**. If Windows asks about network access for Soloist, allow it.

From then on you only open Rustify. It starts and stops Soloist by itself.

Every build of Soloist works for 90 days. Rustify gets a new one 14 days before the end and starts it when no music plays.

## Features

- Home, search, library, playlists, albums, artists and podcasts
- Queue, shuffle, repeat and autoplay
- Lyrics from Spotify and LRCLIB, highlighted as the song goes
- Music files from your computer
- The Rustify look in black and orange, and also Windows 11 (on Windows only), Spotify and Liquid Glass, chosen on the first start and in Settings
- A volume slider with fine steps where it is quiet
- Scrolling with the pressed mouse wheel
- Mini player, media keys and headphone controls
- Canvas videos and Discord Rich Presence
- Spotify DJ for accounts that have it, with **Skip speech** and **Auto-skip voice**
- [Spotify Connect](#spotify-connect-beta) to control your other devices
- Ukrainian, English, Russian, Polish, German and Spanish

<p align="center">
  <img src="docs/screenshots/playlist.png" alt="A playlist and lyrics. The names in the picture are made up" width="100%">
</p>

To save power, Rustify draws 30 frames per second in the background. Settings can limit it further.

## Spotify Connect (beta)

Turn on **Settings → Playback → Spotify Connect (beta)** and use the same Spotify account on both devices.

- To control Rustify from your phone, choose **Rustify** in Spotify's list of devices.
- To control another device, start the music there and use Rustify's player bar.
- To move the music, open **Devices** in the **…** menu of the player bar and choose one.

Some devices do not let others change their volume. The slider is disabled then.

## Discord Rich Presence

Open the Discord desktop app and turn on **Settings → Discord Rich Presence → Share listening activity**.

Discord then shows the title, artist and progress. A click on the title or cover of a public song opens it in Spotify, and the **GitHub** button leads to this repository. Pausing hides the timer. Who sees the activity is up to your privacy settings in Discord.

## Install, update and remove

- **Setup** uses `%LOCALAPPDATA%\Programs\Rustify` unless you choose another drive or folder. A portable copy can install itself through **Settings → Install Rustify**.
- **Rustify offers new versions itself.** Press Update, and it gets the new version from this repository, checks the file and restarts. Settings, About Rustify has a button to check at once. Version 0.2.2 and older can’t do that: install a new version over them once. Your settings, key and sign-in stay.
- **To remove it,** open **Installed apps** in Windows. Your data stays in `%LOCALAPPDATA%\rustify`. To delete the sign-in and the key too, first press **Sign out** and **Remove** in Rustify's settings.

## Data and privacy

- Settings and the Spotify session are in `%LOCALAPPDATA%\rustify`.
- The Soloist key is in `soloist.key` there. Windows encrypts it for your account. Rustify hands it to Soloist through standard input, never on a command line, and does not log it.
- Soloist keeps its own copy of the key and its sign-in in `rustify-data` next to `soloist.exe`. Only your Windows account and the system can open that folder.
- Rustify talks to Soloist over a connection that only this computer can reach.
- Soloist reports what you play to Spotify, as Spotify's own apps do.
- `connect.log` holds times, connection events and status codes, but no tokens, device ids or songs.

## Limitations

- Soloist has no equalizer, effects, spectrum, transitions, choice of quality or volume above 100%, so Rustify hides them.
- There are no downloads for offline listening.
- Spotify's other apps show the song that plays, but not Rustify's queue.
- **Catalog, search and library use Spotify's internal interfaces,** not its public Web API. Spotify can change or close them at any time.
- Video is not supported.

## Building from source

You need Rust and the MSVC tools with the Windows SDK.

```powershell
cargo test --locked --workspace
cargo build --locked --release --workspace
.\scripts\package-windows.ps1
```

The last command writes the portable program and Setup to `dist\windows`. Every push does the same on GitHub, and a tag such as `v0.2.0` publishes a release.

For a Mac, see [MACOS.md](MACOS.md#building). The packaging for Linux comes from the original project and is not maintained here.

## Credits and license

Rustify is a fork of [Davidonchik/rustify](https://github.com/Davidonchik/rustify), whose author made the interface. You can support the original author on [Buy Me a Coffee](https://buymeacoffee.com/Davidonchik). Questions about this version belong in [this repository](https://github.com/r1pperI/rustify), not there.

The code is under the [MIT license](LICENSE). Spotify Soloist is Spotify's program with its own terms. It is not part of this repository or of Rustify's downloads.

<p align="center">
  <img src="assets/rustify_logo.png" width="104" alt="Rustify logo">
</p>

<h1 align="center">Rustify</h1>

<p align="center">
  <strong>English</strong>
  &nbsp;·&nbsp;
  <a href="README_RU.md">Русский</a>
</p>

<p align="center">
  <strong>A native Windows client for Spotify written in Rust: its own Liquid Glass interface, music through the official Spotify Soloist.</strong>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/platform-Windows-5A67D8?style=flat-square" alt="Platform: Windows">
  <img src="https://img.shields.io/badge/Rust-2021-000000?style=flat-square&logo=rust&logoColor=white" alt="Rust 2021">
  <a href="LICENSE"><img src="https://img.shields.io/github/license/r1pperI/rustify?style=flat-square" alt="MIT license"></a>
  <a href="https://buymeacoffee.com/Davidonchik"><img src="https://img.shields.io/badge/Buy%20Me%20a%20Coffee-FFDD00?style=flat-square&amp;logo=buymeacoffee&amp;logoColor=black" alt="Buy Me a Coffee"></a>
  <a href="https://t.me/rustify_official"><img src="https://img.shields.io/badge/Telegram-@rustify__official-26A5E4?style=flat-square&amp;logo=telegram&amp;logoColor=white" alt="Telegram: @rustify_official"></a>
</p>

<p align="center">
  <a href="#download"><strong>Download</strong></a>
  &nbsp;·&nbsp;
  <a href="https://buymeacoffee.com/Davidonchik"><strong>Buy me a coffee</strong></a>
  &nbsp;·&nbsp;
  <a href="https://t.me/rustify_official">Telegram</a>
</p>

<p align="center">
  <img src="docs/screenshots/home.png" alt="Rustify home screen" width="100%">
</p>

This is a fork of [Davidonchik/rustify](https://github.com/Davidonchik/rustify). It does not decrypt Spotify's files: [Spotify Soloist](https://developer.spotify.com/documentation/soloist) fetches and plays the music, and Rustify controls it. Rustify is not affiliated with Spotify AB.

## Download

Every push builds `Rustify.exe` for Windows x64. Open the latest run under [Actions](https://github.com/r1pperI/rustify/actions/workflows/test.yml) and take `Rustify-windows-x86_64` from **Artifacts**; GitHub asks you to sign in for that. It holds a portable `.exe` and **Setup**. Tagged versions are under [Releases](https://github.com/r1pperI/rustify/releases).

## Setting up Soloist

You need Spotify Premium.

1. Start Rustify and sign in to Spotify.
2. On Home, press **Install**. Rustify downloads Soloist from Spotify’s server, checks Spotify’s signature and puts it into `%LOCALAPPDATA%\rustify\soloist`. Rustify does not include Soloist. If you already have it, press **Choose…** and select `soloist.exe`.
3. Press **Get a key**, create a [Soloist key](https://developer.spotify.com/dashboard/soloist) with your own Premium account and copy it.
4. Press **Paste** in Rustify.
5. Once: open Spotify on your phone in the same network, play a song, tap the devices icon and choose **Rustify**.

Without Premium, Rustify says so on Home and plays only the music files on your computer.

Every build of Soloist works for 90 days. Rustify downloads a new one by itself 14 days before that and starts it when no music plays. Your key and sign-in stay. Soloist keeps its data in `rustify-data` next to `soloist.exe`.

## Features

- OAuth device-flow login;
- Home with filters, search, library, playlists, albums, artists, and podcasts;
- queue, shuffle, repeat, and autoplay, with gapless playback through Soloist;
- local files;
- Two versions of the interface, Spotify and Liquid Glass, chosen on the first start and in Settings;
- Lyrics from Spotify and LRCLIB, highlighted by word, by line, or as a fill;
- Canvas and Discord Rich Presence with a built-in application;
- system media keys and headphone controls;
- Spotify DJ for eligible Premium accounts: open DJ beside the volume slider, then type a request, pick a suggestion, or let DJ choose. Use **Skip speech** to skip one introduction or **Auto-skip voice** to skip all of them;
- [Spotify Connect (beta)](#spotify-connect-beta) for two-way playback control and device switching;
- one running copy: launching Rustify again brings the open window forward, and reinstalling closes it automatically;
- a portable `.exe` and a per-user installer.

## Discord Rich Presence

Open the Discord desktop app and enable **Settings → Discord Rich Presence → Share listening activity** in Rustify. Rustify uses its registered Discord application (`1583970475883626640`) through [Discord's desktop RPC](https://docs.discord.com/developers/discord-social-sdk/development-guides/setting-rich-presence#rich-presence-without-authentication). No bot token or separate launcher is needed.

The activity shows the title, artist, and playback progress. For public Spotify tracks and episodes, click the title or cover art to open Spotify. The **GitHub** button opens the [Rustify repository](https://github.com/Davidonchik/rustify). Discord only shows this button to other viewers. Pausing hides the timer, and stopping playback clears the activity. Discord's Activity Privacy settings control who can see it.

Soloist reports what you play to Spotify, as Spotify’s other apps do.

## Spotify Connect (beta)

Sign in to the same Spotify account on both devices and enable **Settings → Playback → Spotify Connect (beta)** in Rustify.

- To control Rustify from your phone, select **Rustify** in Spotify’s device picker.
- To control another device from Rustify, start playback on that device and use Rustify’s player bar.
- To move playback, open **Connect** in the player bar and choose a device.

Remote volume control depends on the device. If the slider is disabled, adjust the volume on the device playing the music.

## Windows installation

Run the portable `.exe` directly or use **Setup** to install Rustify for your Windows account.

Open **Setup** or choose **Settings → Install Rustify** in a portable copy. The default folder is `%LOCALAPPDATA%\Programs\Rustify`. Click the free space indicator to switch drives, or use **Browse** to choose a folder. The bar shows how much space is in use. Setup adds a Start menu shortcut and, by default, a desktop shortcut. Rustify opens automatically when installation finishes. You can delete the downloaded installer afterwards.

Rustify does not look for updates. Reinstalling closes any open Rustify window before replacing the app, and launching Rustify while it is already open brings that window forward. To remove the app, use **Settings → Apps → Installed apps** in Windows. Uninstalling keeps your local data and sign-in. Sign out first if you want to remove the saved Rustify session.

## Building from source

You need Rust and the MSVC tools with the Windows SDK.

```sh
cargo build --locked --release --workspace
cargo test --locked --workspace
```

`.\scripts\package-windows.ps1` then writes the portable program and Setup to `dist\windows`. The packaging for Linux and macOS is the original project's and is not maintained here.

## Support

Rustify is a free, independent project. If you find it useful, you can support development on [Buy Me a Coffee](https://buymeacoffee.com/Davidonchik).

## Community

Updates and discussion: [Telegram — @rustify_official](https://t.me/rustify_official).

## Data and privacy

- Settings and the Spotify session are in `%LOCALAPPDATA%\rustify`. The Soloist key is there too, in `soloist.key`, encrypted with Windows DPAPI for your account. Rustify gives it to Soloist through standard input, never on a command line, and does not log it.
- Soloist keeps its own copy of the key and its sign-in in `rustify-data`. Only your Windows account and the system can open that folder. **Remove** in Settings deletes both copies of the key.
- Rustify talks to Soloist over a WebSocket that only this computer can reach.
- Spotify Connect shows and controls your other devices. Turn it off in **Settings → Playback**.
- `connect.log` holds times, connection events and status codes, no tokens, device ids or songs. It starts over at 64 KiB.

## Limitations

- Soloist has no equalizer, effects, spectrum, transitions, volume above 100% or choice of quality, so Rustify hides them.
- In Spotify's other apps you see the song that plays, but not Rustify's queue.
- The catalog, search and library still use Spotify's internal interfaces, not its public Web API.
- Video is not supported.

## License and third-party resources

The code is under the [MIT license](LICENSE). Spotify Soloist is Spotify’s program with its own terms and is not part of this repository.

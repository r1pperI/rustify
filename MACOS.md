# Rustify for Mac

**This version is new and has not been used on many Macs yet.** If something does not work, please open an [issue](https://github.com/r1pperI/rustify/issues) with your macOS version and what you see.

## What you need

- A Mac with an Apple processor (M1 or newer) and macOS 13 or later. Spotify has no Soloist for Macs with an Intel processor.
- Spotify Premium for Spotify's music.
- A phone or another device with the Spotify app in the same network, once.

## Install

1. Open the `.dmg` and drag **Rustify** to **Applications**.
2. Open Rustify. macOS says that it can't check the app, because the app does not have Apple's paid signature. Press **Done**.
3. Open **System Settings → Privacy & Security**, scroll down and press **Open Anyway** next to Rustify. macOS asks for this once per version.

Rustify then leads you through the same three steps as [on Windows](README.md#first-start): install Soloist, paste your key, choose Rustify in the Spotify app. If macOS asks whether Rustify may find devices on your local network, allow it. Without that, your phone doesn't see Rustify.

## Updating and removing

Rustify does not update itself. Drag the new version over the old one in **Applications**. macOS then asks again whether Rustify may use its entry in your keychain. Enter the password of your Mac and press **Always Allow**.

To remove Rustify, first press **Sign out** and **Remove** in its settings, then drag the app to the Trash. Its data is in `~/Library/Application Support/rustify`.

## Data

- Rustify encrypts the Spotify session and the Soloist key with a key that it keeps in your login keychain, in the entry `com.rustify.Rustify`.
- Soloist and its data are in `~/Library/Application Support/rustify/soloist`. Only your account can open the folder with the data.
- Rustify downloads Soloist from Spotify's server and installs it only if Apple confirms Spotify's signature.
- Soloist ends together with Rustify.

## Building

You need Rust and the Xcode Command Line Tools:

```sh
cargo test --locked --workspace
cargo build --locked --release --workspace
bash scripts/package-macos.sh target/release/Rustify target/release/rustify-cli
```

The app, a `.dmg` and a `.zip` are then in `dist/macos`. Every push does the same on GitHub, in `.github/workflows/mac.yml`.

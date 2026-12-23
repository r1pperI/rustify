# Rustify 0.2.0

Rustify now plays Spotify's music through [Spotify Soloist](https://developer.spotify.com/documentation/soloist), Spotify's own player. You need Spotify Premium and your own Soloist key.

## What’s new

- **Setup in three steps.** Home guides you: Rustify downloads Soloist from Spotify and checks its signature, takes your key from the clipboard and shows how to connect. Windows encrypts the key for your account.
- **Soloist stays up to date.** Its builds work for 90 days, and Rustify gets a new one before the end.
- **Without Premium,** Rustify says so and offers the music files on your computer.
- **Volume** is in the player bar at every window size, with finer steps and a quieter low end.
- **Less load.** Rustify draws no more frames than the screen needs, and 30 per second in the background.

## What’s gone

- Decrypting Spotify’s files, downloads for offline listening and the use of the official app’s session. Sign in to Spotify once more after the upgrade.
- The equalizer, effects, spectrum and Mix are hidden, because Soloist does not offer them.
- Rustify no longer looks for updates of itself.

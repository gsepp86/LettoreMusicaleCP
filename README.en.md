# Lettore musicale CP (Music Player CP)

🇮🇹 [Versione italiana](README.md)

Cross-platform music player for Windows, Linux and Mac: modern and no-frills, with three interfaces to choose in **Settings**: **Simple** (the usual one), **Modern 1 · disc on top** and **Modern 2 · disc on the left**, the latter two CarPlayer-style with a cover strip at the bottom and a playlist drawer. A record spins while music plays: the album cover fills almost the whole disc, with the small centre label like records used to have.

🌐 **Language:** the program interface is available in **English** and Italian.

![Modern 2 theme, disc on the left and track drawer from below](docs/screenshots/moderno2-tendina.svg)

![Central cover disc style like CarPlayer: grooved vinyl with cover art in the centre circle](docs/screenshots/moderno2-copertina-centrale.svg)

![Central cover with no cover art: musical note in the centre circle](docs/screenshots/moderno2-nota-senza-copertina.svg)

![Modern 1 theme, disc on top and playlist drawer on the right](docs/screenshots/moderno1-tendina.svg)

![Settings: choose Simple, Modern 1 or Modern 2](docs/screenshots/impostazioni-interfacce.svg)

![Simple interface](docs/screenshots/interfaccia.png)

![Full-screen effects view](docs/screenshots/schermo-intero.png)

![Minimal screensaver](docs/screenshots/salvaschermo-minimale.png)

![Settings with automatic screensaver](docs/screenshots/impostazioni.png)

## What's new in 2.2.1

- **Disc style choice** in **Settings → Disc style**, saved: **Large cover** (the usual one, default) or **Central cover** like CarPlayer Android/car head units, with black grooved vinyl around it, cover art inside the centre circle spinning with the disc and a **musical note** in the circle when cover art is missing. It applies to Simple, Modern 1, Modern 2, full screen and screensaver, and switches right away even while music is playing

- **Now also for Linux and Mac**: same version and same **Simple**, **Modern 1 · disc on top** and **Modern 2 · disc on the left** interfaces on Windows, Linux and Mac. Linux gets a portable x86_64 `.tar.gz` with executable, icon, `.desktop` file and instructions; Mac gets a universal app (Apple Silicon and Intel) in a `.zip`, for macOS 11 or later
- **Honest limits outside Windows**: WMA on Linux/Mac needs `ffmpeg` installed (on Windows the system reads it); the File Explorer right-click entry, taskbar preview/progress and matching file/shortcut icons remain Windows-only. On Linux/Mac open tracks from the program, by dragging them onto the window or passing them on the command line
- **First launch on Mac**: the app is not Apple-signed/notarized, so the first time right-click the app → **Open** and confirm; after that it opens normally

## Features

- **Three interfaces** (2.2.0) in **Settings → Interface**, saved and remembered: **Simple** (the usual one, still the default when updating), **Modern 1 · disc on top** with a playlist drawer opening on the **right**, and **Modern 2 · disc on the left** (wide horizontal window) with a track drawer opening from **below**. Switching applies right away, even while music is playing, without losing playlist, track or position. Both Modern themes have big pill controls, a bottom strip of clickable cover thumbnails (scroll with the wheel, click to play, current one outlined in your colour) and a **shuffle** button (off by default, saved): the next track is picked at random, never the same one, also at track end and with crossfade; with Repeat off, playback still ends on the last track as before

- **Screensaver in the foreground** (2.1.9): when the automatic screensaver starts it opens in front of every open window and covers the screen even if the player was behind other apps; move the mouse to exit and the window returns to normal, never staying always-on-top
- **Taskbar progress** (2.1.9): the taskbar button shows track progress like an Explorer file copy, green while playing and yellow paused at the position; after Stop, with no track or at the end of the playlist the bar disappears. Always on, no setting to hunt for
- Automatic screensaver (Settings, off by default): after 1, 2, 3, 5, 10 or 15 minutes without using the PC (default 5) the full-screen animation starts by itself and exits when you move the mouse, without stopping the music; it does not start while the window is minimized. Choose the new calm, dark **Minimal** animation (the default for automatic start) or the **Full** effects, unchanged. Manual full screen (button or F11) still exits only with its button or Esc
- **Colour themes**: in **Settings** pick the app colour (CP Blue, Purple, Green, Orange, Pink or Graphite) on top of light/dark; it applies to buttons, selections, disc, effects and the taskbar preview, and on Windows also matches the associated audio-file icon and your Desktop/Start-menu shortcuts. The icon embedded in the executable stays blue; the portable build changes colour in-app but registers no system icons
- **"Aggiungi file alla riproduzione Lettore Musicale CP"** (Add file to playback) in the File Explorer right-click menu** (installed version only): on supported audio files, playlists and folders it appends the tracks to the playlist without interrupting playback and without asking; multi-select adds them all in order. If the program is closed it opens with the tracks added, first track ready paused. On Windows 11 the entry is under right-click → "Show more options"; on Windows 10 it is directly in the menu. The installed program restores the entry by itself at startup if it is missing; the portable build does not register it
- Smoother screensaver since 2.1.8: Minimal and Full animations redraw every frame, so the disc and glows move continuously without judder (Minimal used to run at about 15 frames per second)
- Optional disc scratch (DJ), much stronger since 2.1.8 (Settings, off by default): drag the disc in a circle, in the window or manual full screen, and the track moves forwards and backwards like vinyl (about one turn = 3.0 seconds, was 1.8) with speed and pitch bending strongly to follow your hand (up to about 4.5x normal speed), even on short DJ-style movements, and a crossfader-like volume attack: hold the disc still and the sound is held back, move and it comes back full. A theme-coloured ring circles the disc while you drag. On release playback resumes from the new position, or stays paused if it was paused. Backwards the scrubbing is denser and more audible, but it is still position scrubbing, not true reverse audio
- Full-screen effects view (top-right button or F11, Esc to exit): spinning disc with track title and artist at the top left, light colourful effects tinted from the cover art
- Animated disc with cover art from file tags shown large across almost the whole disc with a smooth, anti-aliased edge, centre label the same size with or without cover art; compact window height that adapts to the number of tracks (never larger than before, the playlist scrolls inside)
- Resizable side playlist, seek bar, previous/play/stop/next controls (Stop halts the track and rewinds it to the start) with auto-advance
- Taskbar thumbnail preview: title and artist in slightly smaller type over the dimmed, blurred cover art, or soft gradient colours when there is no cover (never the program interface); with no track loaded the program name fits fully in smaller type, the disc has a very thin single outer rim line on both themes (light on dark, dark on light), and buttons get a thin outline on the light theme
- Optional crossfade (Settings, off by default, 1–10 seconds): the next track starts overlapping while the current one fades out, also on Next/Previous and Repeat
- Light and dark theme, Italian or English interface
- MP3, MP2, FLAC, WAV, OGG Vorbis, Opus, M4A/AAC/ALAC, AIFF, CAF, MKA/WebM/MP4 audio, and WMA through Windows' built-in media system — no extra codecs or programs needed (DRM-protected WMA cannot be played; Windows N editions need Microsoft's free Media Feature Pack)
- Playlist with durations and track count, volume, repeat toggle, drag & drop of files, folders and playlists
- **Save and open playlists** in standard M3U8 format (old `.m3u` files open too), from the File menu or the buttons above the playlist
- Associated audio and playlist files get their own sheet-and-disc icon, distinct from the app icon
- Settings are remembered (theme, language, playlist, volume, repeat)
- About window with **Check for updates** button and donation button
- Taskbar thumbnail preview shows only the track name and artist, not the interface
- The installer registers the app for all supported audio and playlist extensions, so it appears in **Settings → Apps → Default apps** on Windows 11 (it never changes your default by itself)
- Opening a file while the program is already running brings the window to the front and asks whether to **add it to the current playlist** or **open a new playlist** — no second window

## Download

From the [Releases](https://github.com/gsepp86/LettoreMusicaleCP/releases) page download the file for your system:

- **Windows**: **`LettoreMusicaleCP_Setup_2.2.1.exe`** (installer), or the portable single-file `LettoreMusicaleCP-2.2.1.exe` (the portable build does not register itself in Windows)
- **Linux x86_64**: `LettoreMusicaleCP-2.2.1-linux-x86_64.tar.gz` — extract it and run `./LettoreMusicaleCP`; the archive also contains the icon, a `.desktop` file and `LEGGIMI.txt` with system dependencies (ALSA/libasound2, libxkbcommon, Wayland/X11 and OpenGL) and optional app-menu instructions
- **Mac (Apple Silicon and Intel, macOS 11+)**: `LettoreMusicaleCP-2.2.1-macos-universal.zip` — extract **Lettore Musicale CP.app** wherever you like, for example Applications. The app is not Apple-signed/notarized: the first time right-click it → **Open** and confirm; after that it opens normally

To make it the default player on Windows 11: install it, then open **Settings → Apps → Default apps**, search for **Lettore Musicale CP**, and assign the extensions you want (for example `.mp3`, `.flac`, `.opus`, `.wma`, `.m3u8`). For build instructions, see the [Italian README](README.md).

## Support the project

If you would like to support my work, press the button below to donate an amount of your choice. Thank you if you do! 😉

<a href="https://paypal.me/PeppeCP"><img src="https://img.shields.io/badge/Donate-PayPal-blue.svg?logo=paypal&style=for-the-badge" alt="Donate via PayPal" width="220"></a>

## License

MIT © Peppe CP. Created by Peppe CP with the help of AI.

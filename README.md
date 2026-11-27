<div align="center">

# Echo

**A native Rust desktop music player with real-time FFT ambient edge glow, word-by-word synced lyrics, and a fullscreen kinetic stage.**

[![Status](https://img.shields.io/badge/Status-Beta%20%2F%20Under%20Development-yellow?style=flat-square)](#)
[![PRs Welcome](https://img.shields.io/badge/Pull%20Requests-Closed%20During%20Beta-red?style=flat-square)](#)
[![Rust](https://img.shields.io/badge/Backend-Rust-orange?style=flat-square&logo=rust)](https://www.rust-lang.org/)
[![Tauri v2](https://img.shields.io/badge/Shell-Tauri%20v2-24C8D8?style=flat-square&logo=tauri)](https://v2.tauri.app/)
[![Svelte 5](https://img.shields.io/badge/Current%20UI-Svelte%205%20%2B%20TS-FF3E00?style=flat-square&logo=svelte)](https://svelte.dev/)
[![Upcoming Rewrite](https://img.shields.io/badge/Next%20Gen%20UI-Rust%20%2B%20Dart%20%2B%20Flutter-02569B?style=flat-square&logo=flutter)](https://flutter.dev/)

</div>

---

> **Beta & Active Development Notice**
>
> Echo is currently in **beta** and under active development. APIs, architecture, and features are changing rapidly — **please do not open any Pull Requests at this time**.
>
> Echo's audio engine, FFT pipeline, streaming resolver, and word-sync lyrics core are written in **Rust**. While the current prototype UI runs on **Tauri v2 + Svelte 5**, **Echo will soon be rewritten in Rust + Dart + Flutter** to deliver a smoother, GPU-accelerated native UI, custom fragment shaders, and tighter 120fps animations powered directly by the Rust backend.

---

## Features Added So Far

### Audio Engine & DSP (`Rust`)
- **Multi-Format Native Decoding** — Pure-Rust decoding via `symphonia` supporting `MP3`, `FLAC`, `OGG / Vorbis`, `AAC`, `M4A / ISOMP4`, `WAV`, `PCM`, and `ALAC`.
- **Low-Latency Output & Device Switching** — Cross-platform playback over `cpal` + lock-free `ringbuf` with runtime output device selection.
- **60Hz Real-Time FFT Analysis** — 1024-point Hann-windowed `rustfft` computing `sub_bass`, `bass`, `mid`, `high`, overall `energy`, beat onset detection, and a 32-band spectrum streamed to UI windows via Tauri IPC channels.
- **OS Media Key & Lockscreen Integration** — Hardware play/pause/next/previous controls and rich track metadata via `souvlaki` (Windows SMTC / OS media controls).
- **Local Library & Drag-and-Drop** — Import individual audio files, scan folders recursively (`walkdir`), or drop tracks directly into the app with automatic tag & cover art extraction (`lofty`), plus a built-in ambient **Demo** synth track.

### Streaming, Discovery & Caching
- **Music Search & Discovery** — Fast search backed by YouTube Music InnerTube with iTunes metadata fallback (`src-tauri/src/sources/search.rs`).
- **Progressive HTTP Range Streaming** — Resolves direct audio streams cleanly via InnerTube + Piped fallback instances and buffers concurrently using chunked Range requests so playback starts immediately.
- **Smart LRU Disk Cache** — 1.5 GB configurable local audio cache with one-click cache inspection and clearing from the header.

### Word-by-Word & Kinetic Synced Lyrics
- **Multi-Source Word-Sync Resolution** — Queries multiple providers concurrently and prioritizes true syllable/word timestamps:
  - **BetterLyrics (Apple Music TTML)** pure-Rust `<p>` / `<span>` syllable parser
  - **LyricsPlus / YouLy+** (`Apple` & `Musixmatch` word sync)
  - **NetEase Cloud Music** multi-candidate ranking across `YRC`, `KRC`, and `LRC`
  - **LRCLIB**, local `.lrc` sidecar files, embedded file lyrics tags, and YouTube Music plain lyrics fallback
- **In-App Synced Lyrics View** — Word-level highlight sweep, click-any-line seek, live timing offset adjustments (`-0.25s` / `+0.25s`), refresh, and persistent lyrics caching.
- **Floating Desktop Lyrics Overlay** (`lyrics.html`) — Transparent always-on-top mini lyrics bar with album-palette tinting, adjustable font scale and opacity, click-through mode, and offset controls.
- **Fullscreen Kinetic Lyrics Stage** — Three custom beat-reactive themes with fullscreen toggle, optional lockscreen clock header, and pure OLED dark mode:
  - **Constellation** — 360° 2D star-node lyric field with collision avoidance and spring camera tracking.
  - **Editorial** — Dynamic mixed-typography kinetic cards with expressive emojis.
  - **Messages** — iOS-style chat bubbles with SVG tails, typing indicator animation, and smooth upward flow.

### Screen Edge Glow & Adaptive Palette
- **Album Art Color Extraction** — Extracts primary, secondary, accent, and glow colors from track artwork (`visuals/colors.rs`).
- **Transparent Perimeter Edge Glow** (`glow.html`) — Always-on-top click-through screen border lighting using seamless 45°-mitered gradients with customizable:
  - **Rim Size** & **Blur (Bloom)**
  - **Intensity**
  - **Color Mode**: Auto **Album Palette** or custom **2-Color** gradients
  - **Reactive Modes**: `Pulse`, `Spectrum`, `Breathe`, and `Orbit`
  - **Multi-Monitor** targeting

---

## Roadmap (Will Be Added)

- [ ] **Rust + Dart + Flutter UI Rewrite** — Replace the Svelte/WebView shell with a native Flutter UI bound directly to Echo's Rust audio/DSP/lyrics engine for higher frame stability, lower memory footprint, and custom shader visuals.
- [ ] **10-Band / Parametric Equalizer & DSP Effects** — Per-band EQ presets, loudness normalization, gapless playback, and configurable crossfade.
- [ ] **Playlists & Library Management** — Persistent saved playlists, liked tracks, play history, shuffle/repeat queue modes, and local SQLite library indexing.
- [ ] **Shader-Powered Visualizers & Expanded Kinetic Themes** — Custom GPU fragment-shader backgrounds and expanded kinetic typography themes in Flutter.
- [ ] **Shortcuts & Release Installers** — Customizable global/in-app hotkeys and signed installers for Windows (`MSI` / `NSIS`), macOS, and Linux.

---

## Project Structure

```text
Echo/
├── index.html                  # Main player window entry
├── glow.html                   # Transparent ambient edge-glow overlay window
├── lyrics.html                 # Floating desktop synced-lyrics overlay window
├── package.json                # Frontend scripts & Tauri/Svelte dependencies
├── src/                        # Current Svelte 5 + TypeScript frontend (migrating to Flutter)
│   ├── App.svelte              # Main player UI, queue, visualizer & settings popovers
│   ├── lib/
│   │   ├── components/         # Fullscreen kinetic lyrics stage components
│   │   ├── lyricsSync.ts       # Word/line sweep interpolation helpers
│   │   └── playerApi.ts        # Tauri command & IPC channel wrappers
│   └── windows/
│       ├── glow/glow.ts        # Perimeter glow canvas renderer
│       └── lyrics/lyrics.ts    # Desktop overlay lyrics renderer
└── src-tauri/                  # Core Rust backend (retained in Rust + Flutter architecture)
    ├── Cargo.toml
    ├── tauri.conf.json
    └── src/
        ├── lib.rs              # Tauri state, IPC commands & multi-window lifecycle
        ├── media_controls.rs   # OS media key integration (souvlaki)
        ├── metadata.rs         # Local file/folder scanning & tag parsing (lofty)
        ├── audio/
        │   ├── engine.rs       # Symphonia decoder + cpal output + ringbuf clock
        │   └── fft.rs          # 1024-pt Hann FFT & beat/band analyzer
        ├── sources/
        │   ├── search.rs       # YouTube Music InnerTube & iTunes search
        │   ├── puller.rs       # Audio stream URL resolution
        │   ├── cache.rs        # Concurrent HTTP Range streaming & LRU cache
        │   └── lyrics.rs       # BetterLyrics TTML, LyricsPlus, NetEase YRC & LRCLIB resolver
        └── visuals/
            ├── colors.rs       # Artwork palette extractor
            ├── glow_window.rs  # Always-on-top monitor glow overlay manager
            └── lyrics_window.rs# Floating lyrics window manager
```

---

## Running Locally (Current Tauri + Svelte Build)

### Prerequisites
- [Rust](https://www.rust-lang.org/tools/install) (stable toolchain)
- [Node.js](https://nodejs.org/) (v18+ recommended)
- [Tauri v2 prerequisites](https://v2.tauri.app/start/prerequisites/) for your OS (on Windows: Microsoft Edge WebView2 & MSVC build tools)

### Development Setup

```powershell
# 1. Install frontend dependencies
npm install

# 2. Launch Echo in development mode
npm run tauri dev
```

### Checks & Tests

```powershell
# Frontend typecheck
npm run check

# Rust unit tests
cargo test --offline --manifest-path src-tauri/Cargo.toml
```

---

<div align="center">
<sub>Built with Rust &bull; Transitioning UI to Dart + Flutter</sub>
</div>

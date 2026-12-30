# OuTube

A lightweight, AMOLED dark desktop app built with **Rust** and **GPUI Kit** for discovering, analyzing, and tracking YouTube outlier videos — complete with a custom animated Windows installer built automatically on every release build.

## Features

- **Randomized Home Feed**: Distraction-free main feed with **All / Long-form / Shorts** pills, manual shuffle refresh, and configurable **3h / 6h / 12h / 24h** auto-rotation.
- **All Outliers Feed**: Full library with virtualized grid scrolling, visible-first concurrent thumbnail caching, and advanced search operators (`"exact phrase"`, `-exclude`, `word1 OR word2`).
- **Word Analyzer**: 100% local, zero-AI exact whole-word outlier scoring with hit rate, median score, and matching videos.
- **Games**:
  - **Thumbnail Game**: Pick the higher-view long-form video between 2 cards.
  - **Outlier Game**: Pick the highest outlier long-form video from 3 videos of the same channel.
  - **Practice / Difficult / Custom** modes with timer, lives, round limits, and **50-game SQLite history** with **Re-analyse** and **Replay**.
- **Video Notes & Bookmarks**: Write personal insights on any video (via 3-dot menu or inline on Bookmarks).
- **Trending Formats & Export/Import**: Local format clustering, non-blocking JSON/TXT export, **Copy JSON + Prompt**, and emoji/mojibake-safe JSON import.
- **Accurate Shorts Detection**: Multi-signal detection plus zero-quota `HEAD /shorts/{id}` redirect verification and `UUSH...` Shorts RSS fallback, plus manual **Mark as Short / Unmark Short** in the card menu.
- **Google Drive-Safe SQLite**: Single `.db` file (`PRAGMA journal_mode = DELETE; PRAGMA synchronous = FULL;`), moves cleanly when changing sync folders, and shows size in KB/MB/GB.
- **Live Quota Tracking**: Midnight Pacific Time reset countdown, 1-unit live reload probe, and optional `23:30 PT` Windows Task Scheduler pre-reset scrape.

## Build (App + Custom Animated Installer)

Run `build.bat` on Windows:

```bat
build.bat
```

It automatically:
1. Initializes Visual Studio Build Tools (`vcvars64.bat`).
2. Builds `target\release\OuTube.exe`.
3. Stages the binary into `installer\payload\OuTube.exe` and builds the standalone animated installer `OuTube-Setup.exe`.
4. Copies both outputs to `dist\OuTube.exe` and `dist\OuTube-Setup.exe`.

### Installer Options
- GUI setup (animated progress ring, concentric obsidian cards, Start Menu & Desktop shortcuts, Windows Apps uninstall entry)
- Headless install: `OuTube-Setup.exe --silent`
- Uninstall: `OuTube-Setup.exe --uninstall`

## Companion Android App (`android/`)

A strictly read-only Kotlin / Jetpack Compose companion app lives in [`android/`](android/) and links directly to your `yt_outlier_radar.db` in Google Drive or local storage via Android's Storage Access Framework:

- **Dynamic Auto-Sync**: Automatically checks and refreshes from your linked database on launch, on app resume, and periodically in the foreground using SHA-256 change detection (no manual re-link needed when your desktop DB updates).
- **Word Analyzer**: 1:1 local exact whole-word title analyzer matching the desktop app (`"exact phrase"`, `-exclude`, `OR`) with 6 summary metrics, top matching videos, and **unlimited side-by-side word comparison** with independently ranked bar charts and winner leaderboard.
- **Browse & Play**: Randomized Home feed, All Outliers with uncapped filters, Bookmarks, Early Breakouts, Trending Formats, Title Changes, Cached Insights, Channels, and Thumbnail / Outlier Games.
- **APK Downloads**: Pre-built companion APKs are attached to [GitHub Releases](https://github.com/ZaneYeet/outube/releases).

## Run Tests

```bash
cargo test
```

## Module Layout

```text
src/
├── main.rs            # GPUI Kit bootstrap, global scaling & AMOLED theme setup
├── app.rs             # Root view state, async Tokio workers, caching & DB orchestration
├── models.rs          # Domain types, search operators, PT quota helpers, DB size formatter
├── theme.rs           # Obsidian/AMOLED theme tokens
├── cache.rs           # Concurrent thumbnail/avatar caching with fallback URLs
├── analytics/mod.rs   # Baselines, outlier score, Shorts detection, Word Analyzer
├── security/mod.rs    # Strict HTTPS YouTube URL/channel/video validation
├── db/mod.rs          # SQLite schema v4, move_to_path, video_notes, game_history
├── youtube/mod.rs     # YouTube Data API v3, public RSS feeds, zero-quota Shorts checks
├── ai/mod.rs          # Format JSON parsing, merging & symbol sanitization
└── ui/
    ├── home.rs        # Default randomized outliers feed
    ├── feed.rs        # All Outliers grid, filters, search bar & 3-dot card menu
    ├── games.rs       # Thumbnail Game & Outlier Game UI
    ├── word_analyzer.rs # Local exact-word outlier analyzer
    ├── sidebar.rs     # Collapsible overlay sidebar with quota reload & PT countdown
    └── views.rs       # Bookmarks (with notes), Trending Formats, Export/Import, Settings

installer/
├── Cargo.toml         # Standalone OuTube-Setup crate
├── build.rs           # Embeds assets/outube.ico
└── src/main.rs        # Custom animated GPUI Kit Windows installer
```

## License

MIT

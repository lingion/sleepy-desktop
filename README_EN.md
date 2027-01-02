<p align="center">
  <img src="docs/logo.png" width="120" alt="Sleepy logo">
</p>

<h1 align="center">Sleepy · Desktop</h1>

<p align="center">
  A free and open-source class schedule for Windows, macOS and Linux. No ads, no account.<br>
  Windows、macOS 和 Linux 上的开源课表，没有广告，不用注册。
</p>

<p align="center">
  <a href="https://github.com/lingion/sleepy-desktop/releases"><img src="https://img.shields.io/github/v/release/lingion/sleepy-desktop?style=flat-square&label=version" alt="version"></a>
  <a href="https://github.com/lingion/sleepy-desktop/stargazers"><img src="https://img.shields.io/github/stars/lingion/sleepy-desktop?style=flat-square&logo=github" alt="stars"></a>
  <a href="https://github.com/lingion/sleepy-desktop/releases"><img src="https://img.shields.io/github/downloads/lingion/sleepy-desktop/total?style=flat-square" alt="downloads"></a>
  <img src="https://img.shields.io/badge/platform-Windows%20%7C%20macOS%20%7C%20Linux-4285F4?style=flat-square" alt="platform">
  <img src="https://img.shields.io/badge/lang-Rust-DEA584?style=flat-square&logo=rust&logoColor=white" alt="Rust">
  <img src="https://img.shields.io/badge/UI-egui%20%2B%20wgpu-6750A4?style=flat-square" alt="egui + wgpu">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0-blue?style=flat-square" alt="GPL-3.0"></a>
  <img src="https://img.shields.io/badge/QQ-1063407652-12B7F5?style=flat-square&logo=tencentqq&logoColor=white" alt="QQ group 1063407652">
</p>

<p align="center">
  <a href="README.md">简体中文</a> ·
  <a href="https://github.com/lingion/sleepy-desktop/releases/latest#assets">Download</a> ·
  <a href="https://github.com/lingion/sleepy">Android</a> ·
  <a href="https://github.com/lingion/sleepy-ios">iOS</a> ·
  <a href="https://sleepy.is-my.app">Website</a> ·
  <a href="https://sleepy.is-my.app/preview">Web preview</a> ·
  <a href="https://github.com/lingion/sleepy-desktop/issues">Issues</a>
</p>

> The desktop port of [Sleepy for Android](https://github.com/lingion/sleepy), rewritten in Rust and matched against Android v1.1.0. See [Differences from Android](#differences-from-android) for what works differently.

---

## Screenshots

<table>
  <tr>
    <td align="center" valign="top"><img src="docs/screenshots/01-schedule-today.png" width="420" alt="Wide window: schedule on the left, today on the right"><br><sub>Wide window: schedule and today</sub></td>
    <td align="center" valign="top"><img src="docs/screenshots/02-schedule-glass-dark.png" width="420" alt="Liquid glass, dark"><br><sub>Liquid glass, dark</sub></td>
  </tr>
</table>

<table>
  <tr>
    <td align="center" valign="top"><img src="docs/screenshots/03-manage-glass.png" width="420" alt="Schedule management"><br><sub>Schedule management</sub></td>
    <td align="center" valign="top"><img src="docs/screenshots/04-schedule-narrow.png" width="180" alt="Narrow window: schedule"><br><sub>Narrow window: schedule</sub></td>
    <td align="center" valign="top"><img src="docs/screenshots/05-today-narrow.png" width="180" alt="Narrow window: today"><br><sub>Narrow window: today</sub></td>
  </tr>
</table>

<sub>Rendered on Linux by the online build, with demo data. Two-pane shots are 1280×800, narrow ones 412×915.</sub>

---

## Features

- **Three views**: week, grid and today. Swipe to change weeks. Wide windows show two panes.
- **School import**: sign in to your school's system inside the app and read the schedule. 357 directory entries have an import method configured, and you can try any other school by URL.
- **File and text import**: WakeUp codes and files, ICS, CSV, HTML and plain text, with a preview before anything is saved.
- **AI conversion**: copy a prompt, give it to an AI of your choice with a photo of your schedule, paste the reply.
- **Desktop widgets**: 15 variants in 5 families. Keep them on top, let clicks pass through, or lock them in place.
- **Reminders**: today's summary, tomorrow's preview and before-class alerts, while the app is running.
- **Conflicts and undo**: overlapping courses stay visible, and edits can be undone step by step.
- **Appearance**: light and dark, preset and custom themes, Material Design or liquid glass.
- **Your data stays with you**: schedules live on your computer. Back up to a file or to your own WebDAV server.

## Download

Everything is on [GitHub Releases](https://github.com/lingion/sleepy-desktop/releases/latest#assets). Checksums are in `sha256sums.txt` on the same page.

| System | File | How to install |
|---|---|---|
| Windows 10 / 11 (x64) | `sleepy-desktop-<version>-windows-x64-portable.zip` | Unzip, then run `sleepy-desktop.exe` |
| macOS 11 or later (Apple silicon and Intel) | `Sleepy-<version>-macos-universal.dmg` | Open it and drag Sleepy into Applications |
| Ubuntu 22.04 or later, Debian-based | `sleepy-desktop_<version>_amd64.deb` | `sudo apt install ./sleepy-desktop_<version>_amd64.deb` |
| Other Linux (x86_64) | `Sleepy-<version>-x86_64.AppImage` | Make it executable and run it |

**First launch on macOS**: the app is not notarized by Apple, so macOS blocks it once. Open Sleepy, then go to System Settings → Privacy & Security and click Open Anyway.

**First launch on Windows**: the program is not code-signed, so SmartScreen may appear. Click More info → Run anyway. School sign-in pages need WebView2, which Windows 11 includes.

**Linux**: school sign-in pages need WebKitGTK 4.1. The deb package installs it for you; with the AppImage you install it yourself.

## Overview

| Item | Value |
|---|---|
| Systems | Windows x64 · macOS 11+ (arm64 / x86_64) · Linux x86_64 |
| Languages | Simplified Chinese · Traditional Chinese · English · Japanese · Spanish |
| Data folder | Windows `%LOCALAPPDATA%`, macOS `~/Library/Application Support`, Linux `$XDG_DATA_HOME` (default `~/.local/share`) |
| Files it opens | `.sleepy` · `.sleepybackup` · `.ics`, plus `.json`, `.csv`, `.html` and `.txt` through Open with |

**When it goes online**: school import contacts the school's site (Tsinghua University also reads its calendar from `schedule-data.netlify.app`). WakeUp codes contact the WakeUp service. Refreshing holidays contacts `unpkg.com`. Update checks contact GitHub, or the project mirror if GitHub is unreachable. WebDAV only contacts the server you enter. The update check runs at startup and can be turned off in Me → About.

---

## Views

- Courses are filtered by week range, odd or even weeks, and specific weeks.
- Click a course for details. Click an empty grid cell to add a course at that day and period.
- The today page tells apart a free day, a term that has not started and a term that has ended.

## Importing

Open Manage and choose to add a schedule. Nothing is saved until you confirm.

<table>
  <tr>
    <td align="center" valign="top"><img src="docs/screenshots/06-import-entry.png" width="220" alt="Import options"><br><sub>Import options</sub></td>
    <td align="center" valign="top"><img src="docs/screenshots/07-school-search.png" width="220" alt="School search"><br><sub>School search</sub></td>
    <td align="center" valign="top"><img src="docs/screenshots/08-import-preview.png" width="220" alt="Conflict preview before import"><br><sub>Conflict preview before import</sub></td>
  </tr>
</table>

| Entry | Steps |
|---|---|
| **School system** | Pick a school or enter its URL, sign in on the page, read the schedule |
| **Paste text** | Paste any supported text; the format is detected |
| **AI conversion** | Copy the prompt, give it to an AI, paste the reply |
| **From file** | Choose a `.json`, `.ics`, `.csv`, `.html` or `.txt` file |

Adding a schedule creates a new one. Adding courses lets you pick which ones to append to the current schedule, and lists the ones that conflict. Lines that could not be read are listed too.

A school in the directory is not always importable; go by the status shown in the app. The desktop and Android versions share one directory: see the [school list](https://github.com/lingion/sleepy/blob/main/docs/schools-list.md). If yours is missing, enter its URL in the search box, or [request support](https://github.com/lingion/sleepy/issues/new?template=school_adaptation.yml). Never post your account, password or verification codes in an issue.

Sleepy does not upload your schedule or call any AI service. AI can misread a photo, so check courses, weeks and periods before importing. The plain-text format is described in [sleepy-v1](https://github.com/lingion/sleepy/blob/main/docs/sleepy-v1.md).

## Editing courses

<p align="left">
  <img src="docs/screenshots/09-edit-occurrence.png" width="240" alt="Adjusting one class">
</p>

- **Several time slots**: each slot has its own teacher, room, note, day, periods and weeks.
- **Alias**: give a long course name a short one.
- **Change one class only**: adjust a single date and leave the other weeks alone.
- **Drag**: press and hold a course in the grid to move it or stretch its periods. Drag to the edge to change weeks. It asks before saving.

## Conflicts and undo

When courses overlap, the grid keeps all of them visible, in one of three styles: side rail, offset stack or folded corner. Change it in Me → Schedule settings. Saving a conflicting course lists what it clashes with and lets you go back or save anyway.

Undo and redo are in the top bar. Set the number of steps in General settings. The history lives in memory and is cleared when you quit.

## Desktop widgets

<table>
  <tr>
    <td align="center" valign="top"><img src="docs/screenshots/10-widget-gallery.png" width="240" alt="Widget gallery"><br><sub>Widget gallery</sub></td>
    <td align="center" valign="top"><img src="docs/screenshots/11-widget-behavior.png" width="320" alt="Widget behavior"><br><sub>Settings per widget</sub></td>
  </tr>
</table>

Widgets are small floating windows on your desktop.

| Family | Variants |
|---|---|
| Today | standard, small, wide |
| Two days | standard, small, wide |
| Week list | standard, small, wide |
| Week view | standard, small |
| Week grid | standard, small, vertical, horizontal |

Each one can follow a different schedule, and has its own always-on-top, click-through and lock settings.

## Reminders

| Reminder | Content |
|---|---|
| **Today's summary** | How many classes you have today |
| **Tomorrow's preview** | How many classes you have tomorrow |
| **Before class** | An alert before each class; you choose how many minutes ahead |
| **Quiet during class** | Holds back Sleepy's own notifications in class; system settings are not touched |

> Sleepy sends reminders itself, so they stop when you quit the app.

## Holidays and swapped days

- Refresh China's public holidays by year, or add your own dates.
- Make one day follow another day's classes, across weeks if needed.
- Swapped days carry over to reminders and ICS export.

## Schedules and timetables

Keep several schedules, each with its own name, start date, number of weeks and timetable. Timetables are stored separately, so several schedules can share one.

<p align="left">
  <img src="docs/screenshots/12-period-manual.png" width="220" alt="Editing a timetable by hand">
</p>

Enter each period by hand, or give the class length, number of periods, first start time and breaks and let Sleepy fill in the day.

## Appearance

- **Themes**: five presets. Light and dark can be set separately or follow the system.
- **Custom themes**: random, generated from one color, or picked color by color.
- **Style**: Material Design or liquid glass.
- **Navigation bar**: docked or floating.

## Export

| Format | Use |
|---|---|
| **Sleepy format** | A `.sleepy` file you can edit, import again, or send to Sleepy on your phone |
| **Share text** | Paste into a chat; the other person can copy and import it |
| **WakeUp-compatible JSON** | For WakeUp and similar apps |
| **ICS calendar** | For Apple, Google and Outlook calendars, with swapped days applied |
| **Web preview link** | An encrypted link that opens in [Sleepy Web](https://sleepy.is-my.app/preview) |

Timetables can be exported separately.

## Backup

Me → Backup and restore packs schedules, timetables, preferences and widget settings into one `.sleepybackup` file. Restoring can merge with what you have or replace it.

You can also upload to, and restore from, your own WebDAV server. Only HTTPS addresses are accepted, and nothing syncs in the background.

> Backups are not encrypted. Upload them only to a server you trust. The WebDAV password is kept in the system's credential store and is not part of the backup.

## Differences from Android

| Item | Desktop |
|---|---|
| Reminders | Only while the app is running; no tray icon or start at login |
| Quiet during class | Holds back Sleepy's own notifications only |
| System calendar | Not written directly; import an ICS file instead |
| XiaoAi schedule | Not supported |
| System colors | Not supported; the option uses the default palette |
| Schools near you | Pick a city by hand; location is not read |
| Updates | Shows that a new version exists and opens the download page in your browser |
| File association | Set up by the deb package; the Windows zip includes `file_assoc.reg`; not available on macOS |

---

## Development

Building, testing and packaging run on [GitHub Actions](.github/workflows/ci.yml). Each pull request produces installers for all three systems. See the [build policy](docs/BUILD_POLICY.md) (in Chinese).

```bash
git clone https://github.com/lingion/sleepy-desktop.git
cd sleepy-desktop
cargo build --release -p sleepy-app
```

On Linux, install the GTK 3 and WebKitGTK 4.1 development packages first. The full list is in the [CI configuration](.github/workflows/ci.yml).

| Area | Technology |
|---|---|
| Language | Rust (edition 2021) |
| UI | egui / eframe 0.38 |
| Rendering | wgpu 30, with WGSL shaders for liquid glass |
| School sign-in pages | wry 0.58, using the system WebView |
| Storage | SQLite (rusqlite 0.44) |
| Network and HTML | reqwest 0.13 (rustls), scraper 0.29 |
| Import scripts | boa_engine 0.22 |
| Passwords and notifications | keyring 3, notify-rust 4 |

| Path | Content |
|---|---|
| `crates/sleepy-core/` | Schedule model, database, import and export, backup, undo, conflicts |
| `crates/sleepy-jw/` | School system protocols and parsers |
| `crates/sleepy-glass/` | Liquid glass rendering |
| `crates/sleepy-app/` | UI, widgets, reminders and system integration |
| `packaging/` | Packaging for Windows, macOS and Linux |
| `tests/golden/` | Screenshot baselines |
| `docs/` | Build policy and porting notes |

## Community

- Questions and ideas: [GitHub Issues](https://github.com/lingion/sleepy-desktop/issues)
- QQ group: 1063407652

---

## License

[GPL-3.0](LICENSE). Liquid glass rendering is ported from Sleepy for Android, which builds on FLClash (GPL-3.0). Projects and contributors behind the school support are listed in the [acknowledgements](https://github.com/lingion/sleepy/blob/main/ACKNOWLEDGEMENTS.md).

<p align="center"><sub>构建无壳，自由自在。</sub></p>

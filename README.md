<img src="app-icon.svg" alt="Husk logo" width="96" align="right">

# Husk

[![CI](https://github.com/goodmagma/husk/actions/workflows/ci.yml/badge.svg)](https://github.com/goodmagma/husk/actions/workflows/ci.yml)
[![Release](https://github.com/goodmagma/husk/actions/workflows/release.yml/badge.svg)](https://github.com/goodmagma/husk/actions/workflows/release.yml)
[![Latest release](https://img.shields.io/github/v/release/goodmagma/husk)](https://github.com/goodmagma/husk/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/goodmagma/husk/total)](https://github.com/goodmagma/husk/releases)
[![License: MIT](https://img.shields.io/github/license/goodmagma/husk)](LICENSE)
![Platforms](https://img.shields.io/badge/platform-Windows%20%7C%20Linux%20%7C%20macOS-informational)

Finds the folders and files left behind by uninstalled programs, plus logs and crash dumps that
can be deleted. Report only: nothing is ever deleted.
Windows, Linux, macOS. One program: a window, and the same scan from the command line.

![Husk](docs/images/husk.png)

> **Disclaimer:** use at your own risk. Husk only reports what it finds, and its results can be wrong:
> always check a folder before deleting it. The authors accept no responsibility for any loss of data
> or damage resulting from the use of this software or of its reports.

## Install

Download the latest release from the [Releases page](https://github.com/goodmagma/husk/releases/latest):

- **Windows**: `Husk_<version>_x64-setup.exe`. No administrator rights needed. The installer is not signed
  yet: if SmartScreen warns, choose "More info", then "Run anyway".
- **Linux**: `.AppImage` (most distributions: `chmod +x`, then run it) or `.deb` (Debian, Ubuntu).
- **macOS** (Apple silicon): `.dmg`. The app is not notarised yet: the first time, allow it in
  System Settings, Privacy & Security, "Open Anyway".

Husk checks for updates at start and shows an **Update** button when a new version is out
(it can be turned off in Settings).

## Usage

Start Husk and press **Start scan**. The results are grouped by status: likely orphans, disposable
files (logs, crash dumps), recently used, portable programs, shared folders. Select a row to see why
it was listed, show it in its folder or copy its path. **Export report** writes the HTML and CSV files.

The same executable works from a terminal: with options it prints the report instead of opening the window.

```bash
husk --help                  # all options
husk -v --show all           # every status, with match and notes
husk --report                # also write the HTML/CSV files and open the HTML page
husk --report --out report --no-open
```

On Windows the installer puts `husk.exe` in `%LOCALAPPDATA%\Husk`; use the full path or add that folder to PATH.

Report files: each export creates a `husk_<date>_<time>` folder inside the report folder
(default: the system temp folder) with `husk_report.html`, `husk_report.csv`, `husk_programs.csv`,
`husk_env.csv` and `husk_suggestions.toml`.

## Local configuration

- `dictionary/{windows,linux,darwin}.toml`: built-in dictionary, embedded in the executable.
  `paths` can list folders and files (wildcards allowed); files matching one pattern are reported as
  one row, and `kind = "logs"` or `"dump"` files are listed as disposable even if the program is installed.
  Loose `.log`, `.dmp`, `.hprof`, `.tmp` files and files over 100 MB in the profile folder are listed too.
  `env` lists the environment variables a program sets (`JAVA_HOME`): they are reported when it is not installed.
- Environment variables: all the user and system variables (Windows registry; the process environment on
  Linux and macOS) are checked. Reported: PATH entries that are duplicated, missing, without executables or
  inside an orphan folder; variables, or entries of list variables such as `PSModulePath`, pointing to a
  missing path or into an orphan folder; variables of programs that are not installed. Exclude variables with
  `[ignore] env = ["NAME", "PREFIX_*"]` in `apps.user.toml`.
- `apps.user.toml`, `ignore.txt`: personal entries and exclusions, read from the executable folder and from
  `%APPDATA%\husk` (Windows), `~/.config/husk` (Linux), `~/Library/Application Support/husk` (macOS).
  Settings, "Personal dictionary", opens that folder. Not tracked in the repository.

## Contributing

Missing a program? Report it with the [Add a program](https://github.com/goodmagma/husk/issues/new?template=new-program.yml)
form (also from the detail panel in the app), or add it to the dictionary yourself: see [CONTRIBUTING.md](CONTRIBUTING.md).

## Build

Husk is a Rust workspace with a [Tauri 2](https://tauri.app) window (React, TypeScript, Vite):

| Path | What |
|---|---|
| `crates/husk-core` | the scan: dictionaries, program sources per system, classification, reports |
| `crates/husk-cli` | the command line |
| `src-tauri` | the app: one `husk` executable, window or command line |
| `src` | the window (React) |
| `dictionary` | built-in dictionaries |

Requirements: [Rust](https://rustup.rs) (stable), [Node.js](https://nodejs.org) 22+, and the
[Tauri prerequisites](https://tauri.app/start/prerequisites/) for your system (WebView2 on Windows; on Debian/Ubuntu
`libwebkit2gtk-4.1-dev libxdo-dev libssl-dev librsvg2-dev`).

```bash
git clone https://github.com/goodmagma/husk.git
cd husk
npm install
npm run tauri dev            # run with live reload
npm run tauri build          # installer in target/release/bundle
```

Checks (the same as CI):

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

The version is in `Cargo.toml` (workspace), `src-tauri/tauri.conf.json` and `package.json`.

## Release

GitHub Actions (`.github/workflows`):

- `ci.yml`: on every push to `main` and pull request, format, clippy and tests on Windows, Linux and macOS.
- `release.yml`: on a `v*` tag, builds and publishes a GitHub release with the Windows installer,
  the Linux `.deb` and `.AppImage`, the macOS `.dmg`, and the signed files of the updater (`latest.json`).
  The release text comes from `docs/release-notes/<tag>.md`. A manual run (Actions, Release, Run workflow)
  without a tag only builds.

```bash
git tag -a --cleanup=verbatim v0.2.0 -F docs/release-notes/v0.2.0.md
git push origin v0.2.0
```

## License

MIT, see [LICENSE](LICENSE). Third-party libraries: [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

This software is provided "as is", without warranty of any kind, express or implied. Use it at your own
risk. The authors are not liable for any claim, damage or data loss arising from its use, including
the deletion of folders listed in its reports.

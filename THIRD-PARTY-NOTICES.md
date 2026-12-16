# Third-party notices

Husk is released under the MIT License (see `LICENSE`). It is built with the open-source
libraries below, which keep their own licences. Husk bundles no separate program.

## Libraries compiled into Husk

All of them are under permissive licences: MIT, Apache-2.0, BSD, ISC, Zlib, Unicode-3.0 or
CC0. The main ones are:

- Tauri: MIT or Apache-2.0
- toml, serde, regex, glob, chrono, clap: MIT or Apache-2.0
- winreg: MIT; windows-sys: MIT or Apache-2.0
- React: MIT
- Lucide icons: ISC

The full list, with every library's version, licence and licence text, is in
`licenses/THIRD-PARTY-LICENSES.txt` in the installation folder. The build generates it with
`scripts/collect-licenses.mjs`.

Some of the Rust crates that Tauri uses (cssparser, selectors, dtoa-short, option-ext) are under
the Mozilla Public License 2.0. Husk uses them unmodified, and their source is available on
crates.io.

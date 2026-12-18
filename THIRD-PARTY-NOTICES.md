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

## Data in the dictionary

Part of the folder names in `dictionary/darwin.toml` come from the `zap` lists of
[Homebrew Cask](https://github.com/Homebrew/homebrew-cask), under this licence:

```text
BSD 2-Clause License

Copyright (c) 2013-present, Homebrew contributors
All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are met:

* Redistributions of source code must retain the above copyright notice, this
  list of conditions and the following disclaimer.

* Redistributions in binary form must reproduce the above copyright notice,
  this list of conditions and the following disclaimer in the documentation
  and/or other materials provided with the distribution.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS"
AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE
FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL
DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR
SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER
CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY,
OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```

# Husk

Strumento che trova le cartelle residue dei programmi disinstallati (Program Files, ProgramData,
AppData, cartelle "dot" del profilo). **Solo report**: non cancella mai nulla, decide l'utente.

Nome precedente: Ghostdir. **Nome scelto: Husk** (comando `husk`).

## Regole di lavoro

- Nei commit **mai** `Co-Authored-By: Claude` né altre righe di attribuzione.
- Commit e push **solo quando l'utente lo chiede**.
- Branch: si lavora su `main` (niente `develop`, decisione del 17/09/2026); le versioni sono i tag `v*`.
  Per modifiche corpose: branch brevi con pull request verso `main` (la CI gira sulle PR).
- Il PoC Python (`poc/`) resta solo libreria standard (3.11+) e legge `dictionary/windows.toml`.
- I dizionari TOML sono condivisi da PoC e versione Rust: stesso formato.
- Sorgenti con fine riga LF (`.gitattributes`); controllare con `cargo fmt --all -- --check` e clippy `-D warnings`.
- **Lingua del programma: inglese** (decisione del 17/09/2026) per codice, commenti, CLI, GUI, report,
  log, dizionari TOML e README. Nessuna traduzione per ora (i18n rimandata). Eccezioni: il PoC in
  `poc/` resta in italiano; questo file e la conversazione con l'utente restano in italiano.

## Stato (17/12/2026)

Fase: **0.3.1 pubblicata** (18/12/2026). Versione in Rust (dalla 0.2.0, PR #1 su `main`) con la stessa
tecnologia di screencup e photocoop: workspace Cargo (edition 2024), Tauri 2, React 19, TypeScript, Vite.
La versione Go (0.1.x) resta solo nella storia di `main` (tag `v0.1.0`, `v0.1.1`); il codice Go è stato
rimosso dopo la verifica di parità.

Scelte dell'utente (16/12/2026):
- **un solo eseguibile `husk`**: senza argomenti apre la finestra, con argomenti è la CLI (su Windows
  `AttachConsole(ATTACH_PARENT_PROCESS)`, perché la release è un'app GUI);
- aggiornamenti come photocoop: controllo all'avvio, evento `update-available`, bottone "Update" nella barra;
- grafica professionale sul modello di photocoop, **senza galline**; accento arancione del logo (`#c2410c`);
- pacchetti: Windows NSIS, Linux `.deb` e `.AppImage`, macOS `.app`/`.dmg`;
- badge nel README (CI, release, download, licenza); licenza MIT (`LICENSE`).

Parità verificata sul PC dell'utente (16/12/2026): `husk -v --show all --all` identico riga per riga alla CLI
Go (620 righe, 308 cartelle); file CSV/HTML uguali salvo dimensioni di cartelle che cambiano durante la
scansione. Tempo: ~12 s release (Go ~32 s). La finestra compila e si avvia ma **non è ancora stata provata**.

Ambiente: Rust 1.99.1 (`/c/Users/Denis/.cargo/bin`, da aggiungere al PATH nella shell Bash di Claude Code),
Node 24, target `x86_64-unknown-linux-gnu` e `aarch64-apple-darwin` installati per
`cargo clippy -p husk-core -p husk-cli --target ...` (la parte Tauri non si controlla in cross).

Comportamento della CLI (invariato dal 17/09/2026): stampa il report completo (sezioni per stato; `--show`
sceglie gli stati, default orphan,suspect,portable,shared; gli altri solo come riepilogo); file HTML/CSV solo
con `--report`, in `husk_<data>_<ora>` dentro la cartella temporanea di default. La finestra mostra i risultati
in tabella e scrive i file con "Export report" (cartella dalle impostazioni, `reportDir`).

Verifica disponibilità del nome Husk (fatta il 17/09/2026):
- liberi: winget, Homebrew (formula e cask), Snap, Flathub;
- AUR occupato da un vecchio front-end iptables → usare `husk-bin` o `husk-scanner`;
- PyPI, crates.io e npm occupati (crates.io: il crate pubblicato non serve).

### File

| Percorso | Cosa |
|---|---|
| `Cargo.toml` | workspace (`crates/*`, `src-tauri`), versione 0.2.0 |
| `crates/husk-core` | motore: `model`, `pathutil`, `wildcard`, `matcher`, `dictionary` (TOML incorporati con `include_str!`), `platform/` (`windows.rs`, `unix.rs`, `linux.rs`, `macos.rs`), `scanner/` (`mod.rs`, `files.rs`, `envcheck.rs`), `report/` (`template.html`, `text.rs`); test in `tests/dictionaries.rs` |
| `crates/husk-cli` | libreria `husk_cli::run(args) -> i32` (clap): `--show`, `-v`, `--days`, `--min-mb`, `--all`, `--report`, `--out`, `--no-open`, `--workers`, `--version` |
| `src-tauri` | app `husk` (lib `husk_lib`): `main.rs` (CLI o finestra), `lib.rs` (comandi: impostazioni, `start_scan`/`cancel_scan` con evento `scan-progress`, `export_report`, `open_path`/`reveal_path` solo per percorsi del report, `pick_folder`, `open_config_dir`, `folders`), `settings.rs` (`%APPDATA%\husk\settings.json`), `updater.rs`, `about.rs` |
| `src` | finestra React: `App.tsx`, `api.ts`, `format.ts`, `theme.ts`, `ui.tsx`, `styles.css`, `screens/` (Start, ScanOptions, Scanning, Findings, Detail, EnvView, Programs, About, Settings) |
| `dictionary/` | `windows.toml`, `linux.toml`, `darwin.toml` |
| `app-icon.svg`, `public/app-icon.svg` | logo; icone in `src-tauri/icons` generate con `npx tauri icon app-icon.svg -o src-tauri/icons` (tolte android, ios e Square*) |
| `scripts/collect-licenses.mjs` | licenze di terze parti in `src-tauri/binaries/licenses` (`npm run build:licenses`) |
| `.github/workflows/` | `ci.yml` (fmt, clippy `-D warnings`, test su 3 sistemi; macOS non bloccante con `continue-on-error`, 17/12/2026, perché i runner macOS arm64 spesso non partono), `release.yml` (tag `v*`: `tauri-apps/tauri-action@v1`, note da `docs/release-notes/<tag>.md`, `latest.json` dell'updater) |
| `docs/release-notes/` | testo delle release (`v0.2.0.md`) |
| `CONTRIBUTING.md`, `.github/ISSUE_TEMPLATE/`, `.github/pull_request_template.md` | flusso per i contributori del dizionario |
| `docs/images/husk.png` | screenshot del README: finestra in Vite con una scansione vera (nome utente sostituito da `user`) e il backend simulato da `mockIPC`, catturata con Edge headless (1240×820, scala 1,5) |
| `poc/` | PoC Python, solo locale (`.gitignore`) |

File personali (`dictionary::user_dirs()`): `apps.user.toml` e `ignore.txt` accanto all'eseguibile e in
`config_dir()` (Windows: `%APPDATA%\husk`).

Comandi:
- `npm install`, `npm run tauri dev`, `npm run tauri build` (in locale senza firma: `npx tauri build --no-bundle`);
- controlli: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo test --workspace`; per compilare `src-tauri` servono prima `npm run build` e `npm run build:licenses`;
- CLI: `target/release/husk.exe -v --show all`.

Versione: **0.3.1** in `Cargo.toml`, `src-tauri/tauri.conf.json`, `package.json`.
Updater: chiave creata dall'utente il 16/12/2026 (`~/.tauri/husk.key`, come photocoop e screencup); la pubblica
è in `tauri.conf.json`, la privata e la password sono i segreti GitHub `TAURI_SIGNING_PRIVATE_KEY` e
`TAURI_SIGNING_PRIVATE_KEY_PASSWORD`.

Fonti per sistema:
- Windows: registro, menu Start, Store (`Get-AppxPackage`), processi (Toolhelp32), **driver** (0.1.1:
  `HKLM\SYSTEM\CurrentControlSet\Control\Class\*\*`, `ProviderName` come editore, `DriverDesc` solo
  corrispondenza esatta; ~160 voci), PATH, portabili;
- Linux: dpkg, rpm, pacman, Flatpak, Snap, file `.desktop`, `/proc/*/exe`, PATH, portabili in `/opt`
  e `~/.local/opt`; nel profilo solo cartelle "dot"; anche `~/.var/app` (dati Flatpak);
- macOS: bundle `.app` (nome e `CFBundleIdentifier`), `pkgutil --pkgs`, Homebrew, `ps`, PATH;
  radici `~/Library/{Application Support,Caches,Logs,Preferences,Containers,Group Containers}`;
  cartelle `com.apple.*` e bundle `.app` esclusi.
- Su Linux e macOS il controllo del PATH usa il PATH del processo (ambito "processo").

### Logica di classificazione

Radici analizzate (`scan_roots()`): Program Files, Program Files (x86), ProgramData, AppData\Roaming,
AppData\Local, AppData\Local\Programs, AppData\LocalLow, profilo, `.cache`, `.config`, `.local\share`.
Si analizzano le sottocartelle di primo livello.

Programmi installati: registro (chiavi Uninstall HKLM/HKCU, 32 e 64 bit), menu Start,
app dello Store (`Get-AppxPackage`), processi in esecuzione (`Get-Process`, esclusa la cartella di
Windows), eseguibili nel PATH. Le cartelle del PATH senza eseguibili non contano (voci rimaste dopo una
disinstallazione, es. Ollama). Anche i nomi dei processi valgono per `detect.names` del dizionario.
Programmi portabili (`read_portable_programs()`): le cartelle delle aree programmi con `.exe` nei primi
2 livelli forniscono nome cartella e nomi degli eseguibili **solo al dizionario** (non al matcher, sennò
ogni cartella corrisponderebbe a se stessa). Se una di queste fa rilevare una voce, la cartella diventa
`associato` a quella voce invece di `portabile`.

Una voce di apps.user.toml con lo stesso `name` di una integrata la **completa**: `detect.*` e `paths`
si sommano, `category`, `notes` e `clean` (se indicati) sostituiscono quelli integrati. In apps.user.toml
vanno solo le informazioni specifiche del PC (percorsi di installazione da zip, esclusioni).

Stati:
- **Cartella del dizionario**: `condivisa` se è una voce `[[shared]]`; `associato` se il programma
  risulta installato; altrimenti `orfano`, con la nota "cartella vuota" o "modificata di recente"
  (modifiche negli ultimi 90 giorni). **Compare sempre, a qualunque dimensione.**
- **Cartella trovata per euristica**:
  - `associato` se c'è una corrispondenza per nome, editore o percorso di installazione;
  - altrimenti `portabile` se è in un'area programmi e ha `.exe` nei primi 2 livelli
    (installer, disinstallatori e aggiornatori esclusi);
  - altrimenti `orfano` se non è stata modificata da 90 giorni o è vuota (nota "cartella vuota"),
    `sospetto` ("usata di recente") se no.
  - `--min-mb` si applica solo qui (default 0).
- `ignorato`: cartelle di sistema in `BUILTIN_IGNORE`, `[ignore]` di apps.user.toml, ignore.txt.

Matcher per nome (`Matcher.find`):
- corrispondenza esatta sul nome normalizzato;
- somiglianza solo su **parole intere** (`tokens()` + `aligned()`); per le chiavi di almeno 8 lettere
  basta l'inizio di una parola;
- eseguibili del PATH e processi valgono solo con corrispondenza esatta;
- i nomi sotto 3 caratteri non vengono confrontati (es. `mc`): servono voci nel dizionario;
- il suffisso `-updater` viene rimosso prima del confronto;
- le parole troppo generiche (`GENERIC_KEYS`: update, setup, desktop, ...) non contano per la somiglianza.

Voci del PATH (`check_path_entries()`): legge `Path` di utente (HKCU\Environment) e sistema
(HKLM\...\Session Manager\Environment) dal registro e segnala le voci duplicate, inesistenti, senza
eseguibili (valgono PATHEXT, `.dll`, `.ps1`) o dentro una cartella `orfano`.
Nessun elenco fisso nel codice (decisione dell'utente, 17/09/2026): una voce mancante o senza eseguibili
che sta dentro le `paths` di una voce del dizionario (`Dictionary.Owner`, confronto per componenti con
caratteri jolly, vince la voce più specifica) **non** viene segnalata se il programma è installato o la voce
è `[[shared]]` (es. `%USERPROFILE%\go` copre `go\bin`, che nasce al primo `go install`); se il programma non è
installato: "belongs to X, which is not installed". `~/.local/bin` (e `%USERPROFILE%\.local\bin`) è una
voce `[[shared]]` "User executables"; .NET SDK aggiunto anche a linux/darwin.toml.
Controllo dei dizionari (0.1.1, `dictionary/dictionary_test.go`, gira in CI): chiavi conosciute, `category`
e `kind` validi (elenchi nel test e in CONTRIBUTING.md: aggiornarli insieme), `[[app]]` con almeno una regola
`detect`, `[[shared]]` con `used_by` e senza `detect`, stile dei percorsi per sistema (Windows: variabile `%...%` e `\`;
Linux/macOS: `~/`, `/` o `$VAR`), nessun nome utente, caratteri jolly validi, nomi unici.

Variabili d'ambiente (branch `env-vars`, 17/12/2026, richiesta dell'utente: controllo "a 360 gradi"):
`check_env()` in `crates/husk-core/src/scanner/envcheck.rs` legge **tutte** le variabili (Windows: registro
utente e sistema, non espanse; Linux/macOS: ambiente del processo). PATH con le regole sopra; le altre
variabili (o le voci delle liste: nomi che finiscono con `PATH` o `_DIRS`, su Windows ogni valore con `;`)
se il valore è un percorso assoluto: "missing path" (per le righe di comando conta il programma, es.
`editor.exe -w`) o "inside an orphan folder"; qui il programma installato **non** cancella la segnalazione
(`JAVA_HOME` verso un JDK rimosso resta un problema). Chiave `env` del dizionario (`env = ["JAVA_HOME",
"OLLAMA_*"]`, senza maiuscole/minuscole): se la voce non è installata, "program not installed" ("belongs to X,
which is not installed"); la variabile non conta mai come prova di installazione. Esclusioni: `[ignore] env`
in apps.user.toml e `BUILTIN_IGNORE` (`_`, `PWD`, `OLDPWD`, `MAIL`, `SHLVL`). Tab "Environment" nella finestra,
sezione in fondo al report HTML, file `husk_env.csv` (prima `husk_path.csv`), elenco in console.
Prima prova sul PC dell'utente: `FREETOKEN_HOME`, `OneDrive` e `TORCHINDUCTOR_CACHE_DIR` (Unsloth Studio)
puntano a cartelle che non esistono più.

Finestra (17/12/2026, scelte dell'utente): Findings resta solo per cartelle e file, con il pallino del numero
di `orphan`; le variabili restano nel tab "Environment" con il loro pallino; "Programs" non è più un tab ma un
bottone (icona pacchetto) nella barra in alto, accanto a Settings: è uno strumento di verifica, non un risultato.

Test: `crates/husk-core/src/scanner/envcheck.rs` (`issues`, `variables`, `command_line`, `dictionary_owner`).

Scansione dei file (0.1.1, `crates/husk-core/src/scanner/files.rs`, con i test):
- le `paths` del dizionario possono indicare file con caratteri jolly (`Dictionary.ResolveFiles`); i file di
  uno stesso schema sono **una riga** (`Result.Type = "files"`, `Path` = schema, `Files` = quanti);
- nuovo stato `disposable` ("Disposable files (logs, crash dumps)") per `kind = "logs"` o `"dump"` (nuovo tipo
  "Crash dump"): elencati anche se il programma è installato, senza le note della voce;
- euristica sui file sciolti della cartella del profilo: `.log/.dmp/.mdmp/.hprof/.tmp` → disposable,
  altri file ≥ 100 MB (`largeFile`) → orphan se vecchi, suspect se recenti; nomi uguali a meno delle cifre
  raggruppati (`jcef_1234.log` → `jcef_*.log`); esclusi `platform.IsSystemFile` (ntuser.*, desktop.ini, ...);
- voci: JetBrains (`jcef_*.log`, `java_error_in_*.hprof/.log`), `[[shared]]` "Java crash files"
  (`hs_err_pid*.log`, `replay_pid*.log`, `java_pid*.hprof`), Aider (`.aider.conf.yml`);
- sul PC dell'utente (17/09/2026): `java_error_in_phpstorm.hprof` 2,4 GB (PhpStorm, maggio 2025), 26
  `jcef_*.log` vuoti, `.aider.conf.yml` orfano; `global.yml` vuoto non segnalato (origine ignota).

Report HTML: filtri per stato, menu "Minimum size" (default "all", prima 100 MB: nascondeva i piccoli residui del dizionario), colonne ordinabili.
In console: i primi 15 orfani per dimensione.

### Risultati verificati sul PC dell'utente

Veri orfani confermati dall'utente o da controlli:
- VS Code (`Roaming\Code`, `.vscode`), Rust (`.rustup`), Cline (`.cline`);
- Winhance (`ProgramData\Winhance`, era portabile), Adobe (`LocalLow\Adobe`), PhotoSì (`Roaming\PhotoSi`);
- AnythingLLM, Aider (disinstallato il 17/09 con `uv tool uninstall aider-chat`), AiderDesk;
- Pinokio (`pinokio-updater`), Microsoft PC Manager (`PC Manager Store`), MarkText (`marktext-updater`);
- rivisti il 17/09 e aggiunti al dizionario: Ollama, PhotoGenie X (con `Roaming\@iplabs`),
  `Program Files\PhotoSi`, Zed, Mullvad, Bun, OpenWork, S3 Browser, Qodo, Semgrep, browser-use,
  Goose (resta `Local\Goose\bin` nel PATH), Kilo Code (disinstallato il 17/09), Azure CLI (`.azure`, `.ms-ad`);
- `ProgramData\Goodix` (driver del lettore di impronte, la cartella viene ricreata): era un falso positivo,
  dalla 0.1.1 è collegata al driver "Goodix MOC Fingerprint"; la fonte driver collega anche
  `ProgramData\Waves` (Waves APO) e le cartelle Samsung (Samsung Universal Print Driver);
- cartelle vuote di origine ignota, lasciate all'euristica: `Roaming\RtSubscribe`,
  `Local\Snowflake`, `.ai` (contiene solo `mcp\mcp.json` vuoto).

Da tenere:
- Liferay Developer Studio (`Program Files\LiferayDevStudio`, da zip): rilevato automaticamente come
  portabile; la voce Eclipse IDE riconosce anche `Liferay*`. apps.user.toml aggiunge solo
  `C:\WORKAREA\Applications\eclipse\eclipse.exe` (fuori dalle radici analizzate);
- Syncthing Tray: portabile in `Roaming\Syncthingtray`, rilevato tramite processo e `detect.files`;
- ArubaSign (installato): crea anche `.ArubaSign`, `.store` (chiave), `.stats`, `Local\RootUpdater` (WebView2);
- MinIO Client (`~\mc`, eseguibile in `C:\WORKAREA\Applications\tools`); rclone in uso
  (`Roaming\rclone` vuota, in `[ignore]` di apps.user.toml);
- `Local\Downloaded Installations`: cache InstallShield con il .msi della Killer Performance Driver
  Suite, che è ancora installata;
- cache condivise: `Local\Pandoc` (scaricato da pypandoc), `Local\datalab` (modelli marker/surya),
  `.paddlex`, `Local\puccinialin`, `.chromium-browser-snapshots` (Puppeteer), librerie Python
  (`pypa`, `pip-audit`, `nltk_data`, `.matplotlib`, `.triton`, `.dspy_cache`, `.streamlit`), PsySH,
  `Local\NEO` (driver Intel), `.swt`, `Local\CEF`; le cache di pacchetti npm (`node-gyp`, `js-v8flags`,
  `Prisma`, `configstore`, `chrome-devtools-mcp`) sono nella voce Node.js; `Roaming\fyne` e
  `Local\fyne` (dati delle app Fyne, compreso husk-gui) sono una voce `[[shared]]`.

Output (richiesta dell'utente, 17/09/2026): ogni scansione crea `husk_<data>_<ora>` (suffisso `_2`, `_3`
se esiste già) dentro la cartella scelta (default: cartella temporanea di sistema, `report.DefaultDir()`) con
`husk_report.html/csv` (CSV con virgola), `husk_programs.csv`, `husk_env.csv`, `husk_suggestions.toml`.
La GUI sostituisce la vecchia preferenza `%TEMP%\husk` con il nuovo default. Il PoC usa ancora i nomi italiani (`husk_programmi_*`, `husk_suggerimenti_*`).
Stati (Go e Rust): `orphan`, `suspect`, `portable`, `shared` (etichetta "Shared folder", non più
"Shared cache": le voci `[[shared]]` sono anche modelli e programmi, es. `.local\bin`), `associated`, `ignored`
(nel PoC e più sotto in questo file: orfano, sospetto, portabile, condivisa, associato, ignorato).
Ultimo report (17/09/2026, Go e PoC uguali): 59 probabili orfani (4,8 GB) e 19 cache condivise (4,5 GB);
file di suggerimenti con 4 voci (le cartelle vuote di origine ignota).
PATH utente da sistemare: `Local\Goose\bin` (Goose disinstallato), `Local\Programs\Ollama` (vuota);
`%USERPROFILE%\.dotnet\tools` e `%USERPROFILE%\go\bin` mancano ma non sono segnalate (SDK .NET e Go installati).
Dopo che l'utente ha pulito il PATH (17/09/2026): 0 voci da rivedere; `.local\bin` compare tra le cache condivise.

## Prossimi passi

Release pubblicate: Go 0.1.0 (17/09/2026, tag su `f8e4f36`) e 0.1.1 (18/09/2026, tag su `8e5cac6`);
Rust 0.2.0 (16/12/2026, PR #1), 0.3.0 (17/12/2026, tag su `0338702`: variabili d'ambiente, PR #2) e
0.3.1 (18/12/2026: dizionari ampliati, PR #3). Numeri: 0.3.x per dizionario e correzioni, 0.x.0 per funzioni nuove.

1. Provare la CLI dal terminale (PowerShell e cmd: output con `AttachConsole`) e l'aggiornamento
   automatico 0.3.0 → 0.3.1.
2. Voci aggiunte il 18/12/2026: Unsloth Studio (`.unsloth`, `TORCHINDUCTOR_CACHE_DIR`), FreeToken, Microsoft OneDrive
   (sul PC: `Program Files\Microsoft OneDrive` con soli log di setup, orfano).
   Branch `dictionary-expansion` (18/12/2026): `darwin.toml` da 31 a 277 programmi, `windows.toml` da 88 a 256
   (più 3 `[[shared]]`: `.kube`, `.aws`, download di Playwright/Puppeteer/Cypress/Electron).
   macOS: percorsi dagli `zap` di Homebrew Cask (BSD-2, avviso in `THIRD-PARTY-NOTICES.md`), filtrati e senza
   i percorsi comuni a più programmi; **non provati su un Mac**. Windows: scritti a mano e confrontati con
   Homebrew e Winapp2 (CC-BY-SA: solo confronto, **non copiare** da lì né da BleachBit, GPL).
   Cursor ora si chiama anche "Grok Build", Windsurf "Devin": nomi aggiunti a `detect.names`.
3. Provare i pacchetti su Linux e macOS reali e ampliare `linux.toml` (33 programmi).
4. Più test: classificazione (`scanner`), unione delle voci del dizionario.
5. Residui come file: mancano i `.plist` di macOS e i file sciolti fuori dal profilo.
6. Nuove fonti di programmi installati: winget, Scoop, Chocolatey.
7. Firma del codice (Windows SmartScreen, macOS Gatekeeper) non ancora presente.

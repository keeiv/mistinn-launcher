<div align="center">

**EN** | [繁中](../CONTRIBUTING.md)

<img src="../src-tauri/icons/icon.png" alt="" width="64">

</div>

# Contributing

The Mistinn Launcher welcomes bug fixes, features, tests, art and documentation. Contributions come through a fork and a pull request; maintainers merge through pull requests too, and nothing is pushed straight to `main`.

Code is written to the **[Mistinn Code Style](CODE_STYLE.en.md)** shared by every Mistinn project: tabs, comments in British English, line comments as fragments without a full stop, and the rules for each language. This guide covers only what is the launcher's own.

## Scope

Small fixes and documentation can go straight to a PR. New dependencies, changes to where data is kept or to file formats (`launcher.json`, `accounts.dat`, `playtime.json`, the instance and backup folders), changes to the three ways to play, and anything touching sign-in start with an issue that explains the purpose and compatibility.

## Before you start

- **Look at the issues first.** Before building a feature, check whether someone has already said they are on it, and whether a PR doing the same has been merged. If someone is on it, coordinate in that issue instead of doing it twice.
- **Bugs start as issues.** Open an issue saying how to reproduce the bug, with the zip from **匯出問題回報** (export a problem report). A fix sent with no issue is not turned away, but it is looked at later.
- **Tell us about typos in an issue.** Typos, punctuation and small wording go in an issue, and the team fixes them together.

## Using AI tools

**AI-assisted programming is allowed**, on these terms:

- **Say so.** Tick whether you used AI in the "AI assistance" part of the pull request description. CI fails an outside contributor's pull request that ticks neither.
- **AI is not a co-author.** A commit message's co-author trailers must not name an AI tool. CI checks that every co-author is a person's GitHub account: to credit a co-author, use their GitHub noreply address (`ID+login@users.noreply.github.com`).
- **You are responsible.** You need not understand every line an AI wrote, but what you send is yours: if it breaks something or does harm, the responsibility lies with whoever sent it.

**A pull request is merged only when it has no security issues**, whoever or whatever wrote it. Before sending one, check:

- The launcher never handles passwords: Microsoft sign-in uses only the device code flow, and tokens are saved only encrypted with DPAPI, never logged, and never in an exported problem report.
- Every download is checked by hash (SHA-1 for Mojang and Modrinth, the SHA-256 GitHub records for the embedded mod and launcher updates); file names and paths never use unchecked input, and unpacking refuses paths that reach outside their folder.
- Code that deletes or overwrites players' data (worlds, accounts, settings) leaves the data where it was when it fails, never half done.
- `unsafe` is used only to call the Windows API, one operation per block, each with the reason it is sound (see "Memory" below).
- New dependencies exist, are maintained and have no known high-risk advisories. Tools sometimes invent package names; verify before installing.

Comments are for future maintainers: say why the code does what it does; do not leave conversations with tools or edit history.

## Setup

You need Rust (the MSVC toolchain), Node.js 22, Python 3, a Java 25 JDK and the Visual Studio Build Tools.

```powershell
git clone https://github.com/keeiv/mistinn-launcher.git
cd mistinn-launcher
npm ci
.\build.ps1 test
```

The first build downloads the jar to embed from the mod's latest release (`scripts/fetch-mod.ps1`) into `src-tauri/resources/mods`, which is not under version control. With the sources in OneDrive or under a path with Chinese characters, always use `build.ps1`: it puts Cargo's output under `~/.cargo-targets` and picks the MSVC toolchain.

Rust Anchor Kit (`kit/`, the small mod the launcher embeds) is built by `build.ps1` through `scripts/build-kit.ps1` every time, into `src-tauri/resources/mods` as well. It touches nothing but the game's own classes, so one jar serves both Fabric and NeoForge; a new fix goes behind its own switch in `config/anchorkit.properties`, with a check for it in `kit/src/selftest`.

### Editor settings

The repository carries its editor settings, so a fresh clone writes to the rules without any setup:

- `.editorconfig`: source (Rust, the page, styles, scripts, TOML) in tabs shown four wide; JSON, YAML, Markdown, Python and PowerShell in spaces. At most 140 columns, a newline at the end, no trailing whitespace.
- `rust-toolchain.toml`: the first cargo run installs the rustfmt and Clippy CI uses.
- `.vscode/`: opening the folder suggests rust-analyzer, Tauri, Prettier, ESLint and EditorConfig; saving formats with rustfmt or Prettier, and rust-analyzer marks problems with CI's strict Clippy.
- `.gitattributes`: text is stored with LF and checked out the way each system likes; pictures, icons, fonts and the embedded mod are never treated as text.

`rustfmt.toml` for Rust and `.prettierrc.json` for the page are this repository's formatting rules, so there is no `.clang-format`.

## Art

- **Original work only.** Backgrounds, icons and interface pictures taken from other games, resource packs or the web are not accepted.
- **AI-generated art is not allowed at all**: pictures, icons, music and sound alike.
- **Fonts** must be openly licensed, with their licence beside them and credited in the README.
- The background and icon come from the mod's title-screen art, and new art follows it: pixel art, in the night-fog and rust palette (see `:root` in `src/style.css`).
- Commit only finished files (PNG, ICO, fonts), never the working files they were drawn in.
- **Art from anyone outside the developers and the core team is reviewed by hand.** A PR carrying art gets the `needs-art-review` label and cannot merge until a team member approves its latest commit. Attach screenshots of the launcher and keep "Allow edits by maintainers" ticked. Art that is not approved is taken out by the developers, and the code goes in without it.

## Checks

CI runs seven code checks on every pull request, plus three contribution checks, and all of them must pass. The quick ones (formatting, ESLint, comments, names) run with one command: `npm run check`. Run them all locally before committing:

```powershell
cargo fmt --manifest-path src-tauri/Cargo.toml --check
```

```powershell
npm run format:check
```

```powershell
npm run lint
```

```powershell
npm run check:comments
```

```powershell
python scripts/check_names.py
```

```powershell
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets --locked -- -D warnings
```

```powershell
.\build.ps1 test
```

When a change touches `kit/`, run the kit's self-test as well. It starts a hidden, silent game, checks each fix in it and closes, within ten minutes:

```powershell
.\scripts\build-kit.ps1 -Selftest
```

When the formatting is off, `cargo fmt --manifest-path src-tauri/Cargo.toml` and `npm run format` fix it in place.

### Code and comment style

The rules are all in the [Mistinn Code Style](CODE_STYLE.en.md); here is which tool checks them:

- **Formatting**: rustfmt for Rust (`rustfmt.toml`, `hard_tabs`, at most 140 columns); Prettier for the page, styles and script (`.prettierrc.json`, `useTabs`); ESLint for `main.js` as well.
- **Clippy**: the `all` and `pedantic` groups, every warning a failure (`[lints]` in `Cargo.toml`).
- **Indenting and text files**: `scripts/check_names.py` checks that source is indented with tabs and JSON, YAML and the rest with spaces, that files end with a newline, and that there is no trailing whitespace or invisible control character.
- **Comments**: `scripts/check_comments.py` checks that:
  - every Rust file opens with `//!`, and every module-level item and every `pub fn` in an `impl` has `///`;
  - every JavaScript file and every top-level function has `/** */`, and every CSS file opens with a comment;
  - a line comment has a space after `//` and no full stop at its end;
  - comments are in British English (colour, behaviour, centre, grey) and never in the first person (we, our, us);
  - Rust has no `/* */` block comments, and no comment keeps a TODO, FIXME, XXX or HACK.

### Names

Checked by `scripts/check_names.py`. The window (`src/*.js`) and the Rust side meet only by name, and a name spelled two ways still compiles on both sides and breaks only when a player clicks. So:

- every command the page invokes is a `#[tauri::command]` registered in `generate_handler!`, and every registered command is invoked;
- the arguments the page sends are the command's parameters (camelCase on the page, snake_case in Rust), with none the command needs left out;
- every event the page listens for is emitted by the Rust side, and every event emitted is listened for.

`scripts/locked-names.json` also locks the names players' installs depend on: the identifier and product name in `tauri.conf.json` (a new identifier is a different program to Windows), the command and event names, and the folders and files under the players' `.mistinn` folder (every one in `paths.rs`; moving them loses every player's accounts, installs and backups). To add one, or when a change is truly meant, run `python scripts/check_names.py --update` and commit `locked-names.json` with it; the diff shows exactly what moved.

### Window boot

CI builds the launcher on Windows and opens the real window with `--selftest-window`, which waits for the page to read the accounts and versions and report; an error in the page, or three minutes of silence, is a failure (`scripts/selftest-window.ps1`). Locally: `.\build.ps1 build --no-bundle`, then `.\scripts\selftest-window.ps1 -Exe <the built mistinn-launcher.exe>`.

When a change touches starting the game (`launch.rs`), also start it once with `--selftest <version> <smooth|normal|ultra> <name>`. It opens the real game; to check only the start, end Java once it is running, and the result is printed as `game ended: Outcome { ... }`.

### Memory

- `unsafe` is denied across the code (`unsafe_code = "deny"`); only the functions that call the Windows API opt in with `#[allow(unsafe_code)]`, at present in `auth.rs` (DPAPI) and `hardware.rs` (DXGI). `unsafe` anywhere else fails CI.
- Each `unsafe` block holds one unsafe operation, with a `// SAFETY:` comment above saying why it is sound; memory Windows allocates for the launcher is always freed, and freed once.
- Nothing is leaked on purpose (`mem::forget` is denied).
- Dependencies are checked against the RustSec database on every run (`cargo audit`): a known vulnerability fails, and unmaintained crates are listed for the reviewer.

### Contribution checks

Every PR also runs three checks (`.github/workflows/contribution.yml`), the same as the mod's:

- **Art review**: art from outside the developers and the core team passes only once a team member approves the PR's latest commit.
- **AI disclosure**: outside contributors tick one box under "AI assistance" in the PR description.
- **Co-authors**: every co-author named in a commit message is a person's GitHub account.

An outside PR linked to no issue gets the `no-linked-issue` label: it is looked at later, never blocked.

### About the check messages

CI's messages may come across as a little hard to take.

That is this project's style, and it is not going away because someone dislikes it. Every message names the file, the line, what is wrong and how to fix it; the sarcasm is always aimed at the line of code, never at whoever wrote it. The maintainers get the very same sentences.

**If you cannot stand the tone, please do not contribute to this project.** That is not said in anger; we simply do not plan to blur the messages so that everyone feels comfortable.

**If you love the project and think a message is wrong, unclear, or crosses the line of "aimed at the code", open an issue.** Include the message and your reasons; if they hold up, we change it.

## Commits and pull requests

Commit messages and PR titles use a Conventional Commits prefix with a short description in Traditional Chinese: `feat:`, `fix:`, `docs:`, `style:`, `refactor:`, `test:`, `ci:`, `chore:`. Branch names start with the same type (`feat/...`); one commit per PR is preferred, merged by rebase.

Fill in the PR template: the problem and the new behaviour, the related issue, AI assistance, art, and what was verified (checks run, screens looked at; only what was really done). Commit only files related to the change; `node_modules/`, `target/`, `dist/`, `src-tauri/resources/mods/` and keys of any kind are never committed.

## Releases

Nothing is released by hand. The `Release` workflow checks every five minutes whether 霧宿：追放 has a new release, and when it has, builds a launcher with the new mod embedded and publishes it as `v<launcher version>-mod.<mod version>`. Before building it runs all seven checks above again; after building, the very exe to be published opens its window once more, and the embedded mod version must match the tag. If anything fails, nothing is published. When the launcher's own code changes and needs a release, raise the version in `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml` and `package.json` together; it is published within the hour after merging, or run `Release` by hand from Actions.

## Reporting problems

Report on the [森之宿茶室 site](https://moriteahouse.shizune.life/account), or open an issue here, with the launcher version, the Windows version, how to reproduce it, and the zip from the launcher's **匯出問題回報** (account tokens and your user folder's name are already taken out of it).

## License

The launcher is licensed **AGPL-3.0-only**; see [LICENSE](../LICENSE) for the full text. New contributions use the same license.

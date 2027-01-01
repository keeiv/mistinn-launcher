<div align="center">

**EN** | [繁中](../README.md)

<img src="../src-tauri/icons/icon.png" alt="" width="96">

# Mistinn Launcher

**A Minecraft launcher that gets everything ready for Mistinn: Exile and Mistinn: Woodland.**

[![CI](https://github.com/keeiv/mistinn-launcher/actions/workflows/ci.yml/badge.svg)](https://github.com/keeiv/mistinn-launcher/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/keeiv/mistinn-launcher?label=release)](https://github.com/keeiv/mistinn-launcher/releases/latest)
![Windows](https://img.shields.io/badge/windows-10%20%7C%2011-0078D4)
![License](https://img.shields.io/badge/license-AGPL--3.0--only-F99549)

[MoriTeahouse](https://moriteahouse.shizune.life) ·
[Mistinn: Exile](https://github.com/keeiv/mistinn-exile) ·
[Mistinn: Woodland](https://github.com/keeiv/mistinn-woodland) ·
[Download](https://github.com/keeiv/mistinn-launcher/releases/latest) ·
[Contributing](CONTRIBUTING.en.md)

</div>

> **Microsoft sign-in works** (from 0.2.0): you sign in on Microsoft's own page, and the launcher never sees your password. Offline accounts already in use work as before; a new one needs one sign-in first.

Press **出發** (Go) and it downloads the game, Java, Fabric, the Mistinn work you chose and a full set of performance mods, and tunes the settings to your computer.

![The launcher: a rail on the left with the bells of Gilded and Woodland, Gilded chosen; behind, a shore at dusk in the fog with a golden bell hung at the end of a stone pier and a lit lighthouse beyond, golden motes drifting; at the top right the account and the settings, minimise and close buttons, right of centre the Mistinn: Exile wordmark, what is new at the lower left, and the Go button and its menu at the lower right](images/launcher.png)

> **Frostsilver is no longer supported (2026-12-22)**: Mistinn: Exile - Frostsilver (NeoForge) stays at 1.2.9 and can no longer be downloaded, and the launcher has not offered it since 0.4.3. Its worlds are still in `.mistinn/instances/mistinn-frostsilver`, untouched; the [world converter](https://hydrogen.shizune.life/convert) turns them into Gilded ones.

The rail on the left switches between **Mistinn: Exile - Gilded** and **Mistinn: Woodland**. Each has its own picture: over Exile's the lights flicker, the bell's toll ripples out over the water and golden motes drift; under Woodland's trees there are fireflies and falling leaves. The game version, the ways to play and the accounts are under the gear at the top right, "Game settings".

The third bell on the rail is **[Mistinn: Woodland](https://github.com/keeiv/mistinn-woodland)** (霧宿：森語), playable since 0.4.0. It is another work set in the same fog, not a third edition of Exile: there is no fighting, only a valley, eight neighbours and fifty-six words to give back to the forest. Choose it and press **出發**. It has a game folder of its own (`instances/mistinn-woodland`), so its worlds are kept apart from Exile's. The first start needs GitHub to download the mod; after that, when GitHub cannot be reached, the copy downloaded last is used.

The launcher's own interface is in Traditional Chinese.

## Download

Get the latest from [Releases](https://github.com/keeiv/mistinn-launcher/releases):

- `MistinnLauncher_<version>_x64-setup.exe`: installer.
- `MistinnLauncher_<version>_portable.exe`: no install, just run it.

Each build carries a copy of the Mistinn: Exile mod; its version is in the release title and tag (for example `v0.1.0-mod.0.1.0`). When [the mod](https://github.com/keeiv/mistinn-exile) releases, a launcher with the new mod built in follows within the hour.

The launcher is not code-signed, so Windows may first show "Windows protected your PC": choose **More info** → **Run anyway**.

## Three ways to play

The launcher reads your memory, CPU threads and graphics card (dedicated video memory through DXGI on Windows), works out values for each way to play, and marks the one it recommends.

|                                 | 流暢 Smooth             | 普通 Normal             | 超高 Ultra                                                          |
| ------------------------------- | ----------------------- | ----------------------- | ------------------------------------------------------------------- |
| Memory                          | about 1/4, at most 4 GB | about 1/3, at most 6 GB | about 2/5, at most 8 GB                                             |
| View distance (weak/mid/strong) | 6 / 8 / 10              | 8 / 12 / 14             | 12 / 16 / 24                                                        |
| Graphics                        | Fast                    | Fancy                   | Fabulous (Fancy on weak cards)                                      |
| Particles, clouds               | minimal, off            | decreased, fast         | all, fancy                                                          |
| Shaders                         | off                     | off                     | Iris and Complementary Reimagined with 6 GB of video memory or more |

- At least 3 GB is left to the system, and the game gets at least 2 GB.
- Simulation distance is capped by the number of CPU threads.
- Only these display settings are changed; everything else you set in the game (keys, volume, field of view) is kept.
- They are starting points, not a promise of a frame rate.

## Mods

Chosen after the popular Fabric performance packs (Fabulously Optimized and others). Each launch fetches the files for the chosen version from Modrinth and checks them by SHA-1.

- **Always**: Fabric API, Sodium, Sodium Extra, Reese's Sodium Options, Lithium, FerriteCore, ImmediatelyFast, EntityCulling, Dynamic FPS, More Culling, AppleSkin, Mod Menu.
- **Ultra (strong cards)**: Iris and the [Complementary Reimagined](https://modrinth.com/shader/complementary-reimagined) shader pack, from Modrinth and checked against the SHA-1 it records; when it cannot be reached, the pack already downloaded is kept. Exile fits its own new blocks to the pack in the game, without changing the pack.
- **Other versions (plain play)**: Xaero's Minimap, Xaero's World Map, Jade and Mouse Tweaks as well.
- **Mistinn: Exile (26.3)**: no extra minimap or inventory mods, since the mod has its own minimap and grid inventory; and [e4mc](https://modrinth.com/mod/e4mc) (MIT licence), so playing with friends needs no router setup.
- **Mistinn: Woodland (26.3)**: the same set as the gilded edition. The valley draws its own mist and a shader pack would draw another over it, so Woodland plays without shaders.

A mod with no file for the chosen version is skipped and noted in the game log. The launcher only manages the mods it put there; files you put in `mods` yourself are never removed.

To play another version with a set of mods of your own, turn off “霧宿以外的版本，自動裝上效能與地圖模組” in the advanced settings: those versions then get Fabric alone, and the mods the launcher put there earlier are taken out. “開啟模組資料夾” in the menu opens the `mods` folder of the version chosen.

## Rust Anchor Kit

The launcher's own small mod (`anchorkit-<version>.jar`), built into the launcher: one file for Exile and Woodland alike, put in whenever you play either of them. It fixes only the rough edges of the game itself, and does nothing the mods above already do:

- **Languages switch at once**: choosing a language in the language screen swaps the text only, without reloading every resource, so the Mojang loading screen no longer comes up.
- **The window remembers its place**: the game's window opens where it was closed, at the same size, and maximised if it was. When that screen has been unplugged, it comes back in the middle of the main one.
- **The input method waits for a text box** (MC-311297): on Windows with OpenGL, vanilla lets a Chinese or Japanese input method take the keys in play with no text box chosen, and its candidate window pops up. Now an input method gets the keys only while a text box is in use.

Each fix can be turned off in the game folder's `config/anchorkit.properties`, by setting it to `false`.

The kit also does one thing for the launcher that has no switch. When a world is opened straight from the launcher, its folder name is handed to the game on the command line, and Java on Windows reads that in the system's code page: on a system set to English a Chinese name arrives as question marks and the game finds no such world. So a name with anything but plain ASCII in it is written as the hexadecimal of its UTF-8 bytes, and the kit turns it back. A game version without the kit starts at its title for such a name.

The launcher also sets a few options once in every game folder, and leaves them alone if you change them back: the narrator's Ctrl+B shortcut off (the narrator itself stays in the accessibility settings), no vanilla tutorial hints, no "press P for social interactions" hint, and no Realms news fetched at every start.

## Other versions

The version menu lists every full release. For anything other than 26.3 the launcher reminds you that **this version does not support Mistinn: Exile** and plays it plainly. Old versions Fabric does not support start as vanilla.

## Updates

At start the launcher asks GitHub for its latest release and compares it with the release and source commit it was built from. When a newer one is out, a small gold mark, **有新版本** (new version), appears by the version in the footer; it interrupts nothing. Clicking it opens the update window, which shows the current and the latest release and commit. **立即更新** (update now) downloads the new build, checks it against the SHA-256 GitHub records, replaces the running launcher and starts it again. Where the launcher's folder cannot be written (an install for every user), the new installer is started instead. No update runs while a game is starting.

Only builds downloaded from Releases look for updates; a build of your own never does. 0.1.0 does not have this yet: download 0.1.1 or later by hand once.

The mod updates itself too. Before each start the launcher looks for a full release of the mod newer than the one built in. It downloads it (only what the copy at hand does not hold already, most often a few megabytes), checks the whole of it against the SHA-256 GitHub records, and makes sure it is still made for this game version before using it. When GitHub cannot be reached, or the new mod asks for another game version, the newest copy already at hand is used. Fetched mods live in `.mistinn/mod-updates`, the newest one of each only. The next launcher release builds the new Exile mod in as well.

Woodland is not built into the launcher. It always comes from [its own releases](https://github.com/keeiv/mistinn-woodland/releases), checked in the same way, so a new version of it does not wait for a new launcher.

## Joining a friend

The host presses Esc in game and chooses **World & Multiplayer → Open Room** to get an invite code starting with `MIST-`. Friends paste it into **加入好友** (join a friend) on the main page and press **加入** (join): the launcher starts Mistinn: Exile and goes straight into the host's room, offline accounts included.

- The room is opened to the internet through e4mc's public relay, so neither side forwards a port. The relay is run by e4mc's author, and the game's connection passes through it.
- The invite records the mod version the host runs. When yours differs, the launcher fetches the newest mod once; if they still differ, it names both versions, and both sides need the latest.
- An account's skin is handed to the mod, which shows it to everyone in the room, and so is a signed-in account's cape (on other versions an offline account's skin is still applied as a resource pack).

## Accounts

Type a player name and press **加入離線帳號** (add offline account) to play, with a skin of your own if you like. A name is 3 to 16 letters, digits or underscores.

**An offline account needs one sign-in first** (from 0.2.2): this computer has to sign in with a Microsoft account once before an offline account can be added. After that it stays allowed, even with that account removed. Anyone already playing with an offline account is not affected: it goes on working, and can be carried on from after signing in.

Press **微軟帳號登入** (sign in with Microsoft): your browser opens Microsoft's sign-in page with the code already filled in, and you carry on from there. If the page has lost the code, type the one the launcher shows. It is the device code flow: the launcher never sees your password, and tokens are kept encrypted with Windows DPAPI. Released builds carry the launcher's approved application; a build made from the sources has none and needs its own: [microsoft-login.md](microsoft-login.md) (in Chinese).

Once signed in, **衣櫃** (wardrobe) beside the account shows your player, to turn round, and lets you change the skin and pick a cape (from 0.2.1). These are the Minecraft account's own skin and cape, so the change shows wherever you play; a cape can only be picked among the ones the account owns.

**Carrying on from an offline account**: signing in changes your name and your identity, so the worlds you played with an offline account, and your friends' rooms, would not know you. Choose **沿用離線帳號** in the wardrobe and 霧宿's worlds and rooms go on knowing you by that offline account, inventory and progress included, while everyone still sees the name you have now. With exactly one offline account in the list, the first sign-in carries on from it by itself. This needs mod 0.1.25 or later, for host and guest alike.

## Advanced settings and world backups

**進階設定與備份** (advanced settings and backups) in the footer opens:

- **Memory**: empty follows the way to play; a value of your own may be from 1024 MB up to the computer's memory less 1.5 GB, and the cards then mark it as your own.
- **Extra Java arguments**: placed after the launcher's own, so yours win where both set the same thing. Put an argument holding spaces in double quotes; each one starts with `-`.
- **Your own Java**: the full path of a `java.exe` or `javaw.exe`; no Java is downloaded then. The wrong version will not start the game.
- **World backups**: on by default. Before each start, each of the version's worlds is kept as a zip, and a world nobody has played since keeps the one it has; every backup brings back all the worlds of its time. The newest 5 are kept, though once together they pass 6 GB the oldest go first (the newest always stays); nothing is copied when no world has changed. Any backup in the list can be put back, and the worlds there now are backed up first, so a restore can be undone too. Not while the game is running.

## When the game crashes

When the game does not close normally, the main page says whether it left a crash report, shows its last lines of output, and can open the report.

**匯出問題回報** (export a problem report), in the crash panel and the footer, packs the launcher version, hardware, advanced settings, mod list, the last game's output, `latest.log` and the newest crash report into one zip and selects it in File Explorer. Attach that file when you report a problem. Account tokens, and anything shaped like one, are taken out first, and your user folder's path becomes `%USERPROFILE%`.

## Play time and what is new

Above the version picker: how long that version has been played and when it was last started. At the bottom left, the latest release notes of the work you have chosen, marking the version you will play. Nothing is shown when GitHub cannot be reached.

## Where things are kept

Everything lives in a `.mistinn` folder in your Windows roaming application data folder: `versions`, `libraries`, `assets`, `runtimes` (Java), `instances` (one game folder per version), `backups` (world backups), `reports` (exported problem reports) and `playtime.json` (play time).

## Building

To work on the launcher, read the [contributing guide](CONTRIBUTING.en.md) and the [Mistinn Code Style](CODE_STYLE.en.md) shared by every Mistinn project first.

You need Rust (the MSVC toolchain), Node.js, a Java 25 JDK and the Visual Studio Build Tools. Run `npm ci` once to install the Tauri CLI.

```powershell
.\build.ps1 test      # unit tests
.\build.ps1 dev       # development mode
.\build.ps1 build     # the installer (NSIS)
```

On the first build, `build.ps1` runs `scripts/fetch-mod.ps1`, which downloads the jar to embed from the mod's latest release (checked against the SHA-256 GitHub records for it) into `src-tauri/resources/mods`. That folder is not under version control. To embed a given version: `.\scripts\fetch-mod.ps1 -Version 0.1.0`.

Rust Anchor Kit's sources are in `kit/`. Every build, `build.ps1` builds it with `scripts/build-kit.ps1` (which needs a Java 25 JDK) into the same folder; when nothing in `kit/` changed, Gradle skips the work. `.\scripts\build-kit.ps1 -Selftest` first starts a hidden, silent game and checks each of the kit's fixes in it.

The background and icons come from the mod's title-screen art.

Self-test: `mistinn-launcher.exe --selftest <version> <smooth|normal|ultra> <player name> [mod jar]` installs and starts one game without opening the window (with the environment variable `MISTINN_EDITION` set to `woodland`, Woodland instead); `--selftest-update` looks for, downloads, checks and swaps in the latest release without the window (and without restarting).

## License and thanks

- Pixel font: [Fusion Pixel Font](https://github.com/TakWolf/fusion-pixel-font), SIL Open Font License 1.1 (`src/assets/fonts/Fusion-Pixel-LICENSE.txt`).
- The mods are published on Modrinth by their authors; the launcher only downloads them on the player's computer and does not redistribute them.
- Shader pack: [Complementary Reimagined](https://modrinth.com/shader/complementary-reimagined) (EminGT), downloaded from Modrinth; the launcher neither ships nor changes it.
- The launcher is licensed under the [GNU AGPL-3.0](../LICENSE), like the Mistinn: Exile mod.

<div align="center">

**EN** | [繁中](../CODE_STYLE.md)

</div>

# Mistinn Code Style

The code style shared by every Mistinn project ([霧宿：追放 / Mistinn: Exile](https://github.com/keeiv/mistinn-exile), the [Mistinn Launcher](https://github.com/keeiv/mistinn-launcher), and every one after them).

- Part one is the **common rules**, for every language.
- The parts after it are the **language rules**, which add to or tighten the common rules and never overturn them.

Every rule a tool can check is checked by CI; what no tool can see (whether a comment says _why_, for one) is read against this document in review. If a rule is unclear, or you think one should change, open an issue.

| Rule                                                                       | Mistinn: Exile                            | Mistinn Launcher                     |
| -------------------------------------------------------------------------- | ----------------------------------------- | ------------------------------------ |
| Indenting, line ends, control characters                                   | Checkstyle, `config/names/check_names.py` | `scripts/check_names.py`             |
| Formatting                                                                 | Checkstyle                                | rustfmt, Prettier                    |
| Comments: spacing, TODO, `/* */`, doc comments                             | Checkstyle                                | `scripts/check_comments.py`, Clippy  |
| Comments: no full stop on line comments, British spelling, no first person | Checkstyle                                | `scripts/check_comments.py`          |
| Locked names                                                               | `config/names/locked.json`                | `scripts/locked-names.json`          |
| AI disclosure, co-authors, art review                                      | `.github/workflows/contribution.yml`      | `.github/workflows/contribution.yml` |

## Part one: common rules

### 1. Files

- UTF-8 throughout, stored with LF in the repository (`.gitattributes` converts). Windows batch files (`.bat`) are the exception and keep CRLF.
- A newline at the end of every file, no whitespace at the end of a line (Markdown aside: two spaces there are a line break).
- No invisible control characters (C0 characters other than tab and newline, and DEL). They look fine in the source and show their true face on GitHub.
- At most one blank line in a row; no blank line just after a `{` or just before a `}`.

### 2. Indenting and line width

**Hand-written source is indented with tabs, shown four wide.** Continuation lines are tabs too, never padded with spaces.

These are the only exceptions, each because the format or the tool that writes it will not take a tab:

| Files                                                                     | Indent     | Why                                                                                                                                                                         |
| ------------------------------------------------------------------------- | ---------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| YAML (`.yml`, `.yaml`)                                                    | 2 spaces   | the YAML specification forbids tab indentation                                                                                                                              |
| JSON data and language files, `package.json`                              | 2 spaces   | the game's data files and npm write them this way; generated files are not edited by hand (the mod's own `fabric.mod.json` and mixin configs are hand-written and use tabs) |
| Lock files (`package-lock.json`, `Cargo.lock`) and anything a tool writes | as written | written by tools, never by hand                                                                                                                                             |
| Markdown                                                                  | spaces     | lists and code blocks line up on spaces                                                                                                                                     |
| Python, PowerShell                                                        | 4 spaces   | each community's own convention                                                                                                                                             |

The line width for each language is in its part (200 columns for Java, 140 for the rest). A tab counts as four columns.

### 3. Names

- Identifiers are plain English.
- **Use the world's own words.** The code is written after the story: `fallen`, `walker`, `hunter`, `salt` and `bell` each stand for something in the world; do not trade them for neutral words such as `deaths` or `currentPlayer`. Each project's CONTRIBUTING has the glossary.
- Whatever saves, players' folders and the interface talk through by name (ids, commands, events, data file names) is locked by each project's name check; renaming one takes an explicit `--update`, committed with the change.

### 4. Comments

Comments are written in **English**, for whoever maintains the code next: they say **why** the code does what it does, or what it **means in the world**, rather than putting the code into English.

**Spelling is British**: colour, behaviour, centre, grey, armour, favourite, licence (the noun). American spelling only where an outside API name forces it (`box.center()`, CSS's `color`).

**Line comments (`//`)**:

- A fragment starting in lower case, **with no full stop** at its end: `// the stone rises once the body has turned to smoke`
- A capital only for a proper noun at the start (Terra, Udasru, Rust Anchor, Windows, GitHub).
- Never an imperative (not `// Keep the origin...`, not `// Make sure...`).
- A space after `//`.
- Above the code it explains, indented as that code is.

**Doc comments** (Java's `/** */`, Rust's `///` and `//!`, JavaScript's `/** */`):

- Prose sentences; the first ends with a full stop or a colon and is short, because it is the summary.
- Written from the world's side ("the hunter", "the ground", "the player"), not from the code's.
- No `@param` or `@return` tags; what a parameter means goes into the sentence.
- Every type has one. Each language's part says what else must.

**No comment ever**:

- speaks in the first person (we, our, us, I): say "the mod's", "the launcher's", or leave the subject out;
- is a `/* */` block comment (doc comments aside);
- keeps a TODO, FIXME, XXX or HACK: what is left to do goes in an issue, where someone will see it;
- keeps a conversation with a tool, an edit history, a tool's name or a local folder path.

### 5. Text players read

- Text players see is written in Traditional Chinese first; each project adds its other languages (the mod also writes Japanese and British English, see its CONTRIBUTING).
- An error message says what happened and what the player can do, not the engineer's word for it ("the game may still be open; close it before restoring", not "EBUSY").

### 6. Check messages

The failure messages of CI and every check have one voice: **dry, a little sarcastic, and always exact**.

- They always give the file, the line, what is wrong, what it would cause and how to fix it.
- The sarcasm is aimed at the line of code, never at whoever wrote it.
- For example: "A TODO left in a comment. Comments like this tend to outlive their authors. Do it now, or open an issue where someone will actually see it."

### 7. Commits and pull requests

- Commit messages and PR titles take a Conventional Commits prefix and a short description in Traditional Chinese: `feat:`, `fix:`, `docs:`, `style:`, `refactor:`, `test:`, `ci:`, `chore:`.
- Branch names start with the same type (`feat/...`, `fix/...`, `style/...`). Nothing is pushed straight to `main`, and no branch but `main` stays on the remote.
- One commit per PR is preferred, merged by rebase so the history stays a straight line.
- A co-author trailer names only a person's GitHub account. An AI tool is not a co-author.
- The PR description follows the template: what changed, the related issue, AI assistance, art, and what was verified. Verification lists only what was really run and really looked at.

## Part two: Java (Mistinn: Exile)

Checked by `config/checkstyle/checkstyle.xml`, which `./gradlew build` runs.

- **Layout**: tabs, at most 200 columns. Every block has braces, `{` at the end of the line, one statement per line, one variable per declaration. A wrapped line starts with its operator. Array brackets go on the type (`String[] args`).
- **Imports**: one class per line, no `*`, no unused imports. Writing the full class name inline (`life.shizune.mistinn.x.Y`) is fine too.
- **Types**: always explicit; never `var`.
- **final and this**: method and constructor parameters are always `final`; fields are always reached through `this.`.
- **Javadoc**: every class, interface, enum and record has one, its first sentence ending in a full stop or a colon. No `@param` or `@return`.
- **Output**: no `System.out` in the main or client code; log through a logger.
- **Sides**: server logic in `src/main`, screens and animation in `src/client`, and shared code never refers to a client class. A mixin only where no event will do, with the smallest injection point and a note on why it is needed.

## Part three: Rust (Mistinn Launcher)

Checked by `rustfmt.toml` (`cargo fmt --check`) and the `[lints]` in `Cargo.toml` (`cargo clippy -- -D warnings`); comments by `scripts/check_comments.py`, indenting by `scripts/check_names.py`.

- **Layout**: `hard_tabs = true`, at most 140 columns, left entirely to rustfmt.
- **Clippy**: the `all` and `pedantic` groups in full, every warning a failure. Where a rule truly has to give, `#[allow(...)]` goes on the smallest scope, with a line comment above it saying why.
- **Doc comments**: every file opens with `//!` saying what the module is. Every module-level function, struct, enum, constant and static, and every `pub fn` in an `impl`, has `///`. Test modules are exempt, but a test's name says what it checks (`backups_skip_unchanged_worlds_keep_five_and_restore`).
- **unsafe**: denied across the code; only the functions that call the Windows API opt in with `#[allow(unsafe_code)]`. Each `unsafe` block holds one unsafe operation, with `// SAFETY:` above it saying why it is sound. Nothing is leaked on purpose (`mem::forget` is denied).
- **Errors**: inside, `anyhow` with context (`.with_context(|| ...)`), in English, lower case, no full stop; errors shown straight to the player are in Traditional Chinese and end with a full stop.
- **Downloads and paths**: every download is checked by hash; file names and paths never use unchecked input; unpacking refuses paths that reach outside their folder.

## Part four: the web (HTML, CSS, JavaScript)

Checked by Prettier (`.prettierrc.json`), ESLint (`eslint.config.mjs`) and `scripts/check_comments.py`.

- **Layout**: tabs (`useTabs: true`), at most 140 columns, left to Prettier.
- **JavaScript**: `const` first, `let` only where a name is assigned again, never `var`. Text from outside goes in only through `textContent` or `createElement`, never into `innerHTML`.
- **Comments**: every file opens with `/** */` (in CSS `/* */`, continuation lines starting `*`) saying what the file is; every top-level function and module-level constant has a `/** */` doc comment. Notes inside a function are `//` fragments.
- **CSS**: the palette lives in variables on `:root`, and a colour used more than once is always a variable.

## Part five: scripts (Python, PowerShell)

- **Python**: four spaces, at most 140 columns. The file's docstring says what the script checks or makes, and how to run it.
- **PowerShell**: four spaces. A `.ps1` with Chinese in its paths or text is saved as **UTF-8 with a BOM**, or Windows PowerShell 5.1 reads it as mojibake.
- Text holding backslashes (Windows paths, regular expressions) is written through a file, never through a shell heredoc, `printf` or `python -c`, which turn sequences such as `\b` into control characters.

## Part six: editors

Every repository carries `.editorconfig`, `.gitattributes` and `.vscode/` settings, so opening the folder writes to this style without any setup. There is no `.clang-format`: it does not know these rules, and what it formats the checks then reject.

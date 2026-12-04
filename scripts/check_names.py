"""Name check, run by CI (see CONTRIBUTING.md). Prints every problem and exits 1 if any.

Every text file keeps .editorconfig (a newline at the end, no trailing spaces, tabs for source and spaces where the format
needs them; see CODE_STYLE.md).

The window (src/*.js) and the Rust side (src-tauri/src) only meet by name, and a name spelled two ways compiles fine
on both sides and fails only when a player clicks. So:
  - every command the page invokes is a #[tauri::command] registered in generate_handler!, and every registered
    command is invoked somewhere;
  - the arguments the page sends are the command's parameters (camelCase on the page, snake_case in Rust), and none
    the command needs is left out;
  - every event the page listens for is emitted by the Rust side, and every event emitted is listened for.

And what players' installs depend on stays put (scripts/locked-names.json): the app identifier and product name in
tauri.conf.json (a new identifier is a different app to Windows), the command and event names, and the data folder
and files in the players' data folder .mistinn (moving them loses every player's accounts and installs). A locked name may not disappear
or change; anything new is added. When a change is truly meant, run
    python scripts/check_names.py --update
and commit locked-names.json with it: the diff shows exactly what moved.
"""

from __future__ import annotations

import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
RUST = ROOT / "src-tauri" / "src"
PAGES = ROOT / "src"
LOCK = Path(__file__).with_name("locked-names.json")
# parameters Tauri fills in itself, never sent by the page
INJECTED = re.compile(r"(State<|AppHandle|Window\b|WebviewWindow|Webview\b|tauri::ipc::Request)")


def camel(name: str) -> str:
    head, *rest = name.split("_")
    return head + "".join(part.title() for part in rest)


def split_params(text: str) -> list[str]:
    """A parameter list split at its top-level commas (not those inside <...> or (...))."""
    parts, depth, start = [], 0, 0
    for index, char in enumerate(text):
        if char in "<(":
            depth += 1
        elif char in ">)":
            depth -= 1
        elif char == "," and depth == 0:
            parts.append(text[start:index])
            start = index + 1
    parts.append(text[start:])
    return parts


def rust_text() -> dict[str, str]:
    return {p.name: p.read_text(encoding="utf-8") for p in sorted(RUST.glob("*.rs"))}


def page_text() -> dict[str, str]:
    return {p.name: p.read_text(encoding="utf-8") for p in sorted(PAGES.glob("*.js"))}


def commands(rust: dict[str, str]) -> dict[str, list[tuple[str, bool]]]:
    """Each #[tauri::command]: its parameters the page must send, as (name, required)."""
    found = {}
    for text in rust.values():
        for match in re.finditer(r"#\[tauri::command\]\s*(?:pub\s+)?(?:async\s+)?fn\s+(\w+)\s*\(([^)]*)\)", text, re.S):
            params = []
            for raw in [p.strip() for p in split_params(match.group(2)) if p.strip()]:
                name, _, kind = raw.partition(":")
                if INJECTED.search(kind):
                    continue
                params.append((name.strip().removeprefix("mut ").strip(), not kind.strip().startswith("Option<")))
            found[match.group(1)] = params
    return found


def registered(rust: dict[str, str]) -> list[str]:
    match = re.search(r"generate_handler!\[([^\]]*)\]", rust.get("main.rs", ""))
    # a command from another module is registered by its path (library::worlds) and invoked by its own name
    return [name.strip().split("::")[-1] for name in match.group(1).split(",") if name.strip()] if match else []


def invokes(pages: dict[str, str]) -> list[tuple[str, int, str, set[str] | None]]:
    """Each invoke on the page: file, line, command, and the argument names it sends (None when they are not written
    out as an object right there, so cannot be checked)."""
    found = []
    for file, text in pages.items():
        for match in re.finditer(r"invoke\(\s*\"(\w+)\"\s*(\)|,\s*(\{[^{}]*\})\s*\)|,)", text):
            line = text.count("\n", 0, match.start()) + 1
            if match.group(2) == ")":
                keys: set[str] | None = set()
            elif match.group(3) is not None:
                keys = set(re.findall(r"(?:^|[{,])\s*([A-Za-z_$][\w$]*)\s*(?=[:,}])", match.group(3)))
            else:
                keys = None
            found.append((file, line, match.group(1), keys))
    return found


def emitted(rust: dict[str, str]) -> set[str]:
    names = set()
    for text in rust.values():
        names.update(re.findall(r"\.emit\(\s*\"([\w:-]+)\"", text))
        names.update(re.findall(r"\.emit_to\(\s*\"[\w:-]+\"\s*,\s*\"([\w:-]+)\"", text))
    return names


def listened(pages: dict[str, str]) -> dict[str, tuple[str, int]]:
    names = {}
    for file, text in pages.items():
        for match in re.finditer(r"listen\(\s*\"([\w:-]+)\"", text):
            names.setdefault(match.group(1), (file, text.count("\n", 0, match.start()) + 1))
    return names


def data_paths(rust: dict[str, str]) -> list[str]:
    text = rust.get("paths.rs", "")
    return sorted(set(re.findall(r"\.join\(\"([^\"]+)\"\)", text)))


def current() -> dict:
    rust = rust_text()
    pages = page_text()
    conf = json.loads((ROOT / "src-tauri" / "tauri.conf.json").read_text(encoding="utf-8"))
    return {
        "identifier": conf["identifier"],
        "product_name": conf["productName"],
        "commands": sorted(commands(rust)),
        "events": sorted(emitted(rust)),
        "data_paths": data_paths(rust),
    }


CONTROL = re.compile(r"[\x00-\x08\x0b\x0c\x0e-\x1f\x7f]")
TEXT = re.compile(r"\.(rs|js|mjs|css|html|json|toml|ya?ml|py|ps1|md|txt)$|(^|/)(\.gitignore|\.gitattributes|\.editorconfig|\.prettierignore)$")
# hand-written source, indented with tabs; every other text file takes spaces
TABBED = re.compile(r"\.(rs|js|mjs|css|html|toml)$")
# a line indented with spaces: any run of tabs, then a space that does not carry on a doc comment's column of asterisks
SPACE_INDENT = re.compile(r"^\t* (?!\*( |/|$))")


def tracked() -> list[str]:
    """The repository's files as git sees them (or every file under it, outside git)."""
    import subprocess

    try:
        out = subprocess.run(["git", "ls-files"], cwd=ROOT, capture_output=True, text=True, check=True).stdout
        return [line for line in out.splitlines() if line]
    except (OSError, subprocess.CalledProcessError):
        return [p.relative_to(ROOT).as_posix() for p in ROOT.rglob("*") if p.is_file() and ".git" not in p.parts]


def layout() -> list[str]:
    """What .editorconfig asks of every text file, so CI and the editor agree: a newline at the end, no trailing
    spaces (Markdown aside), tabs for indenting hand-written source and spaces where the format or its tool will not
    take a tab (Mistinn Code Style, section 2). rustfmt and Prettier judge the rest."""
    problems = []
    for name in tracked():
        if not TEXT.search(name):
            continue
        path = ROOT / name
        if not path.exists():
            continue
        text = path.read_bytes().decode("utf-8", "replace").replace("\r\n", "\n")
        if text and not text.endswith("\n"):
            problems.append(f"{name}: no newline at the end of the file. Every other file here manages it.")
        lines = text.split("\n")
        for number, line in enumerate(lines, 1):
            bad = CONTROL.search(line)
            if bad:
                problems.append(f"{name}:{number}: an invisible control character ({bad.group(0)!r}) in the text. It "
                                "usually means a backslash was eaten on the way in; it shows as a box or a question mark.")
                break
        if not name.endswith(".md"):
            for number, line in enumerate(lines, 1):
                if line != line.rstrip(" \t"):
                    problems.append(f"{name}:{number}: trailing whitespace. Nobody can see it, and it is still here.")
                    break
        tabbed = TABBED.search(name) is not None
        for number, line in enumerate(lines, 1):
            if tabbed and SPACE_INDENT.match(line):
                problems.append(f"{name}:{number}: indented with spaces. Source here indents with tabs and has not changed "
                                "its mind (CODE_STYLE.md, section 2).")
                break
            if not tabbed and line.startswith("\t"):
                problems.append(f"{name}:{number}: indented with a tab, in a file that takes spaces (YAML, JSON, Markdown, "
                                "Python, PowerShell). Its format or its tool will not have it (CODE_STYLE.md, section 2).")
                break
    return problems


def consistency() -> list[str]:
    rust = rust_text()
    pages = page_text()
    problems = layout()
    defined = commands(rust)
    handler = registered(rust)
    for name in sorted(set(defined) - set(handler)):
        problems.append(f"src-tauri: command {name} is a #[tauri::command] but not in generate_handler!. "
                        "The page can call it all day; nothing will answer.")
    for name in sorted(set(handler) - set(defined)):
        problems.append(f"src-tauri/src/main.rs: generate_handler! lists {name}, which is no #[tauri::command].")
    called = set()
    for file, line, name, keys in invokes(pages):
        called.add(name)
        if name not in handler:
            problems.append(f"src/{file}:{line}: invoke(\"{name}\") calls a command the Rust side does not have. "
                            "It compiles, it loads, and it fails the moment a player clicks.")
            continue
        if keys is None:
            continue
        wanted = {camel(p): required for p, required in defined.get(name, [])}
        for key in sorted(keys - set(wanted)):
            problems.append(f"src/{file}:{line}: invoke(\"{name}\") sends `{key}`, which {name} has no parameter for "
                            f"(it takes: {', '.join(sorted(wanted)) or 'nothing'}).")
        for key, required in sorted(wanted.items()):
            if required and key not in keys:
                problems.append(f"src/{file}:{line}: invoke(\"{name}\") leaves out `{key}`, which {name} needs. "
                                "Tauri will refuse the call, politely, at run time.")
    for name in sorted(set(handler) - called):
        problems.append(f"src-tauri: command {name} is registered and never invoked by any page. "
                        "Either something calls it, or it is only waiting.")
    sent = emitted(rust)
    heard = listened(pages)
    for name, (file, line) in sorted(heard.items()):
        if name not in sent:
            problems.append(f"src/{file}:{line}: listens for \"{name}\", which the Rust side never emits. "
                            "It will wait a long time.")
    for name in sorted(sent - set(heard)):
        problems.append(f"src-tauri: emits \"{name}\" and no page listens for it.")
    return problems


def locked(now: dict) -> list[str]:
    if not LOCK.exists():
        return ["scripts/locked-names.json is missing. Without it there is nothing to hold the names to: run with --update."]
    lock = json.loads(LOCK.read_text(encoding="utf-8"))
    problems = []
    for key in ("identifier", "product_name"):
        if lock.get(key) != now[key]:
            problems.append(f"src-tauri/tauri.conf.json: {key} changed from {lock.get(key)!r} to {now[key]!r}. "
                            "To Windows that is a different app, and players would find their launcher a stranger.")
    for key in ("commands", "events", "data_paths"):
        what = key[:-1].replace("_", " ")
        for name in sorted(set(lock.get(key, [])) - set(now[key])):
            note = (" Every player's accounts and installs live there." if key == "data_paths"
                    else " Something was counting on it.")
            problems.append(f"locked {what} {name!r}: removed or renamed.{note} If that is truly meant, run --update "
                            "and let the diff say so.")
        for name in sorted(set(now[key]) - set(lock.get(key, []))):
            problems.append(f"new {what} {name!r}: not in the lock yet. Run --update and commit locked-names.json with it.")
    return problems


def as_prettier(lock: dict) -> str:
    """The lock as Prettier lays JSON out here (printWidth 140): a list on one line when it fits, else one item a line."""
    lines = ["{"]
    keys = list(lock)
    for index, key in enumerate(keys):
        comma = "," if index < len(keys) - 1 else ""
        one = f"  {json.dumps(key)}: {json.dumps(lock[key], ensure_ascii=False, separators=(', ', ': '))}{comma}"
        if not isinstance(lock[key], list) or len(one) <= 140:
            lines.append(one)
            continue
        lines.append(f"  {json.dumps(key)}: [")
        for at, item in enumerate(lock[key]):
            lines.append(f"    {json.dumps(item, ensure_ascii=False)}{',' if at < len(lock[key]) - 1 else ''}")
        lines.append(f"  ]{comma}")
    lines.append("}")
    return "\n".join(lines) + "\n"


def main() -> None:
    sys.stdout.reconfigure(encoding="utf-8")
    now = current()
    if "--update" in sys.argv:
        LOCK.write_text(as_prettier(now), encoding="utf-8", newline="\n")
        print(f"wrote {LOCK.relative_to(ROOT).as_posix()}")
    problems = consistency() + locked(now)
    for problem in problems:
        print(problem)
    if problems:
        print(f"\n{len(problems)} problem{'' if len(problems) == 1 else 's'}, each with its place above. For new names, or a "
              "rename you truly mean: python scripts/check_names.py --update, then commit locked-names.json with the change.")
        sys.exit(1)
    print("names: ok")


if __name__ == "__main__":
    main()

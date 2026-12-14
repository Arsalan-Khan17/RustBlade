"""Writes the views and data: corpus.txt, the small cases in cases/*.txt, and the laravel.io
components the usage pages use.

corpus.txt holds whole files, each after a `=== <path>` line. A cases/<topic>.txt file holds many
small cases, each after a `=== <name> <data>` line, where <data> is an optional JSON object: the
case becomes the view `cases/<topic>--<name>` with that data. A `=== <path>` line whose name has
a `/` is a whole file, as in corpus.txt (a partial or a component the cases use). Lines before
the first `===` are comments.

Usage: python3 split.py <build dir> <corpus.txt> <cases dir> <laravel.io views>
"""
import json, os, re, shutil, sys

root, corpus, cases, lio = sys.argv[1:5]
HEADER = re.compile(r"^=== (\S+)(?: ([^\n]*))?\n(.*?)(?=^=== |\Z)", re.S | re.M)


def write(path, body):
    target = os.path.join(root, path)
    if os.path.exists(target):
        sys.exit(f"{path} is written twice")
    os.makedirs(os.path.dirname(target), exist_ok=True)
    open(target, "w", encoding="utf-8", newline="\n").write(body.rstrip("\n") + "\n")


for path, _, body in HEADER.findall(open(corpus, encoding="utf-8").read()):
    write(path, body)

count = 0
for file in sorted(os.listdir(cases)):
    if not file.endswith(".txt"):
        continue
    topic = file[:-4]
    for name, data, body in HEADER.findall(open(os.path.join(cases, file), encoding="utf-8").read()):
        if "/" in name:
            write(name, body)
            continue
        if not re.fullmatch(r"[a-z0-9]+(-[a-z0-9]+)*", name):
            sys.exit(f"{file}: case names are lowercase words joined by `-`: {name}")
        data = data.strip() or "{}"
        try:
            if not isinstance(json.loads(data), dict):
                raise ValueError("not an object")
        except ValueError as error:
            sys.exit(f"{file}: {name}: the data must be a JSON object: {error}")
        write(f"views/cases/{topic}--{name}.blade.php", body)
        write(f"data/{topic}--{name}.json", data)
        count += 1

for name in ["a", "accent-text", "buttons/arrow-button", "buttons/primary-cta",
             "buttons/danger-button", "buttons/dark-cta", "forms/error", "forms/success",
             "info", "info-banner", "info-panel", "number-block", "tables/table-data",
             "tables/table-head", "tooltip", "api-token", "ads/top-text"]:
    source = os.path.join(lio, "components", name + ".blade.php")
    target = os.path.join(root, "views", "components", name + ".blade.php")
    os.makedirs(os.path.dirname(target), exist_ok=True)
    shutil.copyfile(source, target)
print(f"ok: {count} small cases")

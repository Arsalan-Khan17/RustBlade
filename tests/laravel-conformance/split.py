"""Splits corpus.txt into files and copies the laravel.io components the usage pages use."""
import os, re, shutil, sys

root, corpus, lio = sys.argv[1], sys.argv[2], sys.argv[3]  # build dir, corpus.txt, laravel.io views
text = open(corpus, encoding="utf-8").read()
for path, body in re.findall(r"^=== (\S+)\n(.*?)(?=^=== |\Z)", text, re.S | re.M):
    target = os.path.join(root, path)
    os.makedirs(os.path.dirname(target), exist_ok=True)
    open(target, "w", encoding="utf-8", newline="\n").write(body.rstrip("\n") + "\n")

for name in ["a", "accent-text", "buttons/arrow-button", "buttons/primary-cta",
             "buttons/danger-button", "buttons/dark-cta", "forms/error", "forms/success",
             "info", "info-banner", "info-panel", "number-block", "tables/table-data",
             "tables/table-head", "tooltip", "api-token", "ads/top-text"]:
    source = os.path.join(lio, "components", name + ".blade.php")
    target = os.path.join(root, "views", "components", name + ".blade.php")
    os.makedirs(os.path.dirname(target), exist_ok=True)
    shutil.copyfile(source, target)
print("ok")

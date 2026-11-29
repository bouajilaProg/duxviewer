"""Collect dependency license notices for binary distribution, using Cargo metadata."""
import json
import pathlib
import shutil
import sys

metadata = json.loads(pathlib.Path(sys.argv[1]).read_text(encoding="utf-8"))
destination = pathlib.Path(sys.argv[2])
summary = []
for package in metadata["packages"]:
    summary.append({key: package.get(key) for key in ("name", "version", "license", "repository", "source")})
    root = pathlib.Path(package["manifest_path"]).parent
    notices = []
    for directory in (root, root.parent, root.parent.parent):
        notices = [file for file in directory.iterdir() if file.is_file() and file.name.upper().startswith(("LICENSE", "LICENCE", "COPYING", "NOTICE", "COPYRIGHT"))]
        if notices:
            break
    if notices:
        target = destination / f'{package["name"]}-{package["version"]}'
        target.mkdir(parents=True, exist_ok=True)
        for file in notices:
            shutil.copyfile(file, target / file.name)
(destination / "dependencies.json").write_text(json.dumps(summary, indent=2) + "\n")

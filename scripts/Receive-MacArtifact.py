"""Receive one immutable Actions artifact before a release runner uses its contents."""
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import stat
import subprocess
import sys
import tempfile
import zipfile


def unpack(archive, digest, destination):
    archive.seek(0)
    checksum = hashlib.sha256()
    for block in iter(lambda: archive.read(1024 * 1024), b""):
        checksum.update(block)
    if checksum.hexdigest() != digest:
        raise ValueError("Artifact SHA-256 mismatch")
    # The build runner controls archive contents. Create regular files only, in
    # a new directory outside the checkout. Never restore links or permissions.
    destination.mkdir(mode=0o700)
    with zipfile.ZipFile(archive) as package:
        entries = package.infolist()
        if not entries or len(entries) > 10000 or sum(e.file_size for e in entries) > 1024**3:
            raise ValueError("Unexpected artifact size")
        for entry in entries:
            name = entry.filename.removesuffix("/")
            parts = name.split("/")
            kind = stat.S_IFMT(entry.external_attr >> 16)
            if (set(parts) & {"", ".", ".."} or "\\" in name or ":" in name
                    or any(ord(c) < 32 for c in name)
                    or kind not in (0, stat.S_IFDIR if entry.is_dir() else stat.S_IFREG)):
                raise ValueError("Unsafe artifact entry")
            path = destination.joinpath(*parts)
            if entry.is_dir():
                path.mkdir(parents=True, exist_ok=True)
            else:
                path.parent.mkdir(parents=True, exist_ok=True)
                with package.open(entry) as source, path.open("xb") as target:
                    shutil.copyfileobj(source, target)


def receive(name, destination):
    env = os.environ
    artifact_id, digest = env["ARTIFACT_ID"], env["ARTIFACT_DIGEST"]
    if not re.fullmatch(r"[1-9][0-9]*", artifact_id) or not re.fullmatch(r"[0-9a-f]{64}", digest):
        raise ValueError("Missing artifact ID or SHA-256 from the previous job")
    api = "repos/" + env["GITHUB_REPOSITORY"] + "/actions/artifacts/" + artifact_id
    info = json.loads(subprocess.check_output(["gh", "api", api]))
    if (info["expired"] or info["name"] != name or info["digest"] != "sha256:" + digest
            or str(info["workflow_run"]["id"]) != env["GITHUB_RUN_ID"]
            or info["workflow_run"]["head_sha"] != env["GITHUB_SHA"]):
        raise ValueError("Artifact identity does not match this release run")
    with tempfile.TemporaryFile() as archive:
        subprocess.run(["gh", "api", api + "/zip"], stdout=archive, check=True)
        unpack(archive, digest, Path(destination))


if __name__ == "__main__":
    receive(*sys.argv[1:])

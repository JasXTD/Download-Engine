"""Exercise the signing runner's artifact boundary with temporary local ZIPs."""
import hashlib
import io
import json
import os
from pathlib import Path
import runpy
import stat
import subprocess
import tempfile
import unittest
from unittest.mock import patch
import zipfile


receiver = runpy.run_path(str(Path(__file__).with_name("Receive-MacArtifact.py")))


class MacArtifactTests(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.destination = Path(temporary.name) / "received"

    def archive(self, name="build-record/binaries.sha256", mode=stat.S_IFREG | 0o755):
        data = io.BytesIO()
        with zipfile.ZipFile(data, "w") as package:
            entry = zipfile.ZipInfo(name)
            entry.external_attr = mode << 16
            package.writestr(entry, b"fixture")
        return data, hashlib.sha256(data.getvalue()).hexdigest()

    def test_verified_payload_extracted_as_data(self):
        archive, digest = self.archive()
        receiver["unpack"](archive, digest, self.destination)
        record = self.destination / "build-record/binaries.sha256"
        self.assertEqual(record.read_bytes(), b"fixture")
        if os.name == "posix":
            self.assertFalse(record.stat().st_mode & 0o111)
        with self.assertRaises(FileExistsError):
            receiver["unpack"](archive, digest, self.destination)

    def test_digest_checked_before_creating_destination(self):
        archive, _ = self.archive()
        with self.assertRaisesRegex(ValueError, "SHA-256 mismatch"):
            receiver["unpack"](archive, "0" * 64, self.destination)
        self.assertFalse(self.destination.exists())

    def test_only_regular_files_inside_destination(self):
        for index, (name, mode) in enumerate([
            ("../outside", stat.S_IFREG), ("/outside", stat.S_IFREG),
            ("helper", stat.S_IFLNK), ("device", stat.S_IFCHR),
        ]):
            with self.subTest(name=name, mode=mode):
                archive, digest = self.archive(name, mode)
                with self.assertRaisesRegex(ValueError, "Unsafe artifact entry"):
                    receiver["unpack"](archive, digest, self.destination.with_name(str(index)))
        self.assertFalse((self.destination.parent / "outside").exists())

    def test_download_bound_to_producing_job_and_run(self):
        archive, digest = self.archive()
        commit = "a" * 40
        run = {"id": 42, "head_sha": commit}
        response = {"name": "media-arm64", "digest": "sha256:" + digest, "expired": False, "workflow_run": run}
        env = {"ARTIFACT_ID": "12", "ARTIFACT_DIGEST": digest, "GITHUB_REPOSITORY": "owner/app",
               "GITHUB_RUN_ID": "42", "GITHUB_SHA": commit}
        def download(argv, stdout, check):
            self.assertEqual(argv, ["gh", "api", "repos/owner/app/actions/artifacts/12/zip"])
            self.assertTrue(check)
            stdout.write(archive.getvalue())
        with patch.dict(os.environ, env), patch.object(subprocess, "check_output") as metadata, patch.object(subprocess, "run", side_effect=download) as fetch:
            for change in [{"name": "media-x64"}, {"digest": "sha256:" + "0" * 64}, {"expired": True},
                           {"workflow_run": dict(run, id=43)}, {"workflow_run": dict(run, head_sha="b" * 40)}]:
                with self.subTest(change=change):
                    metadata.return_value = json.dumps(dict(response, **change))
                    with self.assertRaisesRegex(ValueError, "identity"):
                        receiver["receive"]("media-arm64", self.destination)
            fetch.assert_not_called()
            metadata.return_value = json.dumps(response)
            receiver["receive"]("media-arm64", self.destination)
            metadata.assert_called_with(["gh", "api", "repos/owner/app/actions/artifacts/12"])
            fetch.assert_called_once()


if __name__ == "__main__":
    unittest.main()

"""Checks a release signature against "alpine-release-key" in alpine/custom.json (build pipeline).

Usage: check_release_key.py <message file> <signature file>
Passes with a note while no release key is built in yet.
"""
import base64
import json
import os
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
# DER header of an Ed25519 public key; the 32 key bytes follow.
SPKI = bytes.fromhex("302a300506032b6570032100")

with open(os.path.join(HERE, "custom.json"), encoding="utf-8") as f:
    keys = [k.strip() for k in json.load(f).get("alpine-release-key", "").split(",") if k.strip()]
if not keys:
    print("No alpine-release-key in custom.json yet: devices don't check the signature.")
    sys.exit(0)

for k in keys:
    with tempfile.NamedTemporaryFile(suffix=".der", delete=False) as t:
        t.write(SPKI + base64.b64decode(k))
    try:
        r = subprocess.run(
            ["openssl", "pkeyutl", "-verify", "-rawin", "-pubin", "-keyform", "DER", "-inkey", t.name, "-in", sys.argv[1], "-sigfile", sys.argv[2]],
            capture_output=True,
        )
    finally:
        os.unlink(t.name)
    if r.returncode == 0:
        print("Release signature OK.")
        sys.exit(0)
print("::error::ALPINE_RELEASE_KEY does not match alpine-release-key in alpine/custom.json.")
sys.exit(1)

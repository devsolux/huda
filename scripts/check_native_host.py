#!/usr/bin/env python3
"""Refuses Rosetta and a compiler of another architecture before `make ci` checks this computer."""
import subprocess
import sys

from package_desktop import TARGETS, native_host

if len(sys.argv) != 2:
    raise SystemExit("Provide exactly one Rust target triple")
triple = sys.argv[1]
targets = [name for name, target in TARGETS.items() if target.triple == triple]
if not targets:
    raise SystemExit(f"Huda is not released for {triple}")
try:
    native_host(targets[0])
except ValueError as error:
    raise SystemExit(f"error: {error}") from None
result = subprocess.run(["rustc", "-vV"], text=True, capture_output=True, check=True, timeout=20)
if f"host: {triple}\n" not in result.stdout:
    raise SystemExit(f"error: the selected Rust is not native {triple}: {result.stdout}")
print(f"This computer and its compiler match: {triple}")

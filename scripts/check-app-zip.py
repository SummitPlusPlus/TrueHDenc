#!/usr/bin/env python3
"""Check the app's release folder before it is zipped (app step C1).

  check-app-zip.py FOLDER [--system32 DIR]

1. Every file the readme and the licences promise is there.
2. Every .exe and .dll imports only DLLs that come with Windows itself or
   that sit next to it in the folder. A DLL that a clean Windows doesn't have
   (the Visual C++ runtime VCRUNTIME140.dll and MSVCP140.dll above all) would
   stop the program from starting with "The code execution cannot proceed
   because VCRUNTIME140.dll was not found". GitHub's Windows runners have the
   Visual C++ runtime installed, so starting the program there can't show
   this; reading the imports does. Normal and delay-loaded imports are both
   read. The app carries its own copy of the Visual C++ runtime next to the
   exe (app-local deployment, docs/research/app-c1-release.md).
   With --system32 (on Windows), each DLL must also exist there.

Pure Python, no packages: reads the PE import tables itself.
"""

import argparse
import pathlib
import re
import struct
import sys

REQUIRED = [
    "DTS2TrueHD.exe",
    "vcruntime140.dll",
    "vcruntime140_1.dll",
    "msvcp140.dll",
    "README.txt",
    "LICENSE.txt",
    "NOTICE.txt",
    "THIRD-PARTY-NOTICES.txt",
    "tools/ffmpeg.exe",
    "tools/ffprobe.exe",
    "tools/mkvmerge.exe",
    "tools/COPYING.LGPLv2.1.txt",
    "tools/README-FFmpeg.txt",
    "tools/COPYING-mkvmerge.txt",
    "tools/README-mkvmerge.txt",
]

# DLLs that are part of every Windows 10 and 11 installation. The api-ms-win-*
# and ext-ms-* API sets are resolved by Windows itself (the universal C runtime,
# api-ms-win-crt-*, is part of Windows 10 and later).
WINDOWS_DLLS = {
    "advapi32", "authz", "bcrypt", "bcryptprimitives", "cfgmgr32", "combase", "comctl32",
    "comdlg32", "crypt32", "d2d1", "d3d11", "d3d12", "d3dcompiler_47", "dbghelp", "dcomp",
    "dwmapi", "dwrite", "dxgi", "gdi32", "gdiplus", "hid", "imm32", "iphlpapi", "kernel32",
    "kernelbase", "msimg32", "msvcrt", "ncrypt", "netapi32", "ntdll", "ole32", "oleaut32",
    "opengl32", "powrprof", "propsys", "psapi", "rpcrt4", "secur32", "setupapi", "shcore",
    "shell32", "shlwapi", "sspicli", "ucrtbase", "uiautomationcore", "user32", "userenv",
    "usp10", "uxtheme", "version", "winhttp", "winmm", "winspool", "ws2_32", "wsock32",
    "wtsapi32", "xinput1_4",
}
API_SET = re.compile(r"^(api|ext)-ms-win-[a-z0-9-]+$")
# Never part of Windows, even where a runner has them in System32.
NOT_WINDOWS = re.compile(r"^(vcruntime|msvcp|concrt|vccorlib|vcomp|ucrtbased|libgcc|libstdc|libwinpthread)", re.I)


def imports(path):
    """Names of the DLLs a PE file imports (normal and delay-loaded)."""
    b = path.read_bytes()
    if b[:2] != b"MZ":
        raise ValueError("not a PE file")
    pe = struct.unpack_from("<I", b, 0x3C)[0]
    if b[pe : pe + 4] != b"PE\0\0":
        raise ValueError("not a PE file")
    nsec, opt_size = struct.unpack_from("<H", b, pe + 6)[0], struct.unpack_from("<H", b, pe + 20)[0]
    opt = pe + 24
    magic = struct.unpack_from("<H", b, opt)[0]
    dd = opt + (112 if magic == 0x20B else 96)
    secs = []
    for i in range(nsec):
        s = opt + opt_size + 40 * i
        vsize, va, rawsize, rawptr = struct.unpack_from("<IIII", b, s + 8)
        secs.append((va, max(vsize, rawsize), rawptr))

    def off(rva):
        for va, size, raw in secs:
            if va <= rva < va + size:
                return rva - va + raw
        raise ValueError(f"RVA {rva:#x} outside every section")

    def cstr(rva):
        o = off(rva)
        return b[o : b.index(b"\0", o)].decode("ascii")

    names = []
    imp_rva = struct.unpack_from("<I", b, dd + 8 * 1)[0]
    if imp_rva:
        o = off(imp_rva)
        while True:
            name_rva = struct.unpack_from("<I", b, o + 12)[0]
            if not name_rva:
                break
            names.append(cstr(name_rva))
            o += 20
    delay_rva = struct.unpack_from("<I", b, dd + 8 * 13)[0]
    if delay_rva:
        o = off(delay_rva)
        while True:
            attrs, name_rva = struct.unpack_from("<II", b, o)
            if not name_rva:
                break
            names.append(cstr(name_rva) + " (delay-loaded)")
            o += 32
    return names


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("folder", type=pathlib.Path)
    ap.add_argument("--system32", type=pathlib.Path)
    a = ap.parse_args()

    problems = []
    for f in REQUIRED:
        p = a.folder / f
        if not p.is_file() or p.stat().st_size == 0:
            problems.append(f"{f} is missing or empty")
    bins = sorted(p for p in a.folder.rglob("*") if p.suffix.lower() in (".exe", ".dll"))
    for exe in bins:
        rel = exe.relative_to(a.folder).as_posix()
        names = imports(exe)
        beside = {p.name.lower() for p in exe.parent.iterdir()}
        print(f"{rel}: {', '.join(names)}")
        for n in names:
            dll = n.split(" ")[0]
            stem = dll.lower().removesuffix(".dll")
            if dll.lower() in beside:
                continue  # shipped next to it
            if NOT_WINDOWS.match(stem):
                problems.append(f"{rel} needs {dll}, which Windows doesn't have (Visual C++ or GCC runtime)")
            elif not (stem in WINDOWS_DLLS or API_SET.match(stem)):
                problems.append(f"{rel} needs {dll}, which isn't on the list of DLLs that come with Windows")
            elif a.system32 and not API_SET.match(stem) and not (a.system32 / dll).exists():
                problems.append(f"{rel} needs {dll}, which isn't in {a.system32}")
    for p in problems:
        print("PROBLEM:", p, file=sys.stderr)
    print("OK" if not problems else f"{len(problems)} problems")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())

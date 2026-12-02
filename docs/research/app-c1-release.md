# App step C1: the first release

Step C1 of `docs/APP-PLAN.md`, 2026-12-02, pull request #6. Release
`app-v0.1.0`, published by `release.yml` when the pull request merged.

## 1. What the release holds

`DTS2TrueHD-<version>-windows-x64.zip`, unpacked as is:

| File | What it is |
|---|---|
| `DTS2TrueHD.exe` | The app |
| `vcruntime140.dll`, `vcruntime140_1.dll`, `msvcp140.dll` | Microsoft's Visual C++ runtime, app-local (section 2) |
| `README.txt` | `app/README-windows.txt` with the version filled in |
| `LICENSE.txt`, `NOTICE.txt` | Apache-2.0 (our code, `thdenc` in it); `app/NOTICE.txt`: truehdd credit, Slint's royalty-free licence, the Visual C++ runtime, trademarks |
| `THIRD-PARTY-NOTICES.txt` | `scripts/third-party-notices.py`: every Rust crate in the exe (303, normal dependencies on `x86_64-pc-windows-msvc`) with its licence files, identical texts once; then Skia and the 12 libraries of its DEPS that can be built into rust-skia's Windows binaries, each licence fetched from the library's repository at the commit Skia pins. Crates published without a licence file (15) get the standard text with their authors. Slint's crates: only the royalty-free licence text. |
| `tools\` | `ffmpeg.exe`, `ffprobe.exe` (ours, A2), `mkvmerge.exe` (official 102.0), their licences and readmes |

`DTS2TrueHD-<version>-tool-sources.zip`: the FFmpeg source at the pinned
commit (`git archive` of the submodule), `ffmpeg-build\` with `patches\` and
the build scripts, and `mkvtoolnix-102.0.tar.xz` (SHA-256 pinned in
`scripts/fetch-mkvmerge-windows.sh --source`). With it the release itself
meets LGPL 2.1 section 6 and GPL 2 section 3 instead of relying on
mkvtoolnix.download keeping old versions.

## 2. The Visual C++ runtime

The B2 and B3 zips imported `VCRUNTIME140.dll` and `MSVCP140.dll` (Skia is
C++). Windows doesn't include them; a PC without the Visual C++
Redistributable would refuse to start the app ("The code execution cannot
proceed because VCRUNTIME140.dll was not found"). GitHub's Windows runners
have the runtime installed, so starting the app on CI can't show it.

- Linking the runtime in (`-C target-feature=+crt-static`) was tried first:
  rust-skia publishes no `-static` Windows build of skia-bindings 0.157
  (`skia-binaries-…-x86_64-pc-windows-msvc-d3d-ganesh-gl-jpegd-jpege-pdf-static.tar.gz`
  is a 404) and its fallback, building Skia from source, failed on the
  runner (CI run 46845863333).
- So the three DLLs ship next to the exe (app-local deployment, which
  Microsoft supports for the Visual C++ runtime), taken from the runner's
  Visual Studio `VC\Redist\MSVC\<newest>\x64\Microsoft.VC*.CRT` folder
  (14.52 at the time). Windows looks in the exe's folder first.
- `scripts/check-app-zip.py` reads the import tables (normal and
  delay-loaded) of every `.exe` and `.dll` in the folder and fails on any DLL
  that is neither part of Windows nor shipped next to it; the Visual C++ and
  GCC runtimes never count as part of Windows. Runs in CI and again in the
  release job. `api-ms-win-crt-*` (the universal C runtime) is part of
  Windows 10 and later.

## 3. The clean-account check (CI "App (Windows)")

The zip folder is copied to `C:\CleanTest\app`, a new local account
`dtsclean` is made (standard user, checked not to be an administrator), the
PATH is cut to Windows' own folders and every `DTS2TRUEHD_*`, `SLINT_*`,
`RUST*` and `CARGO*` variable is removed. The app is started as that account
(`Start-Process -Credential -LoadUserProfile`, default renderer) with
`--add-tracks --start` on the test film. Checks: the new file exists and
belongs to `dtsclean`; the job's log is in `data\logs` next to the exe and
reports the bit-for-bit check; the log shows the tools were run from
`C:\CleanTest\app\tools`; ffprobe finds the new TrueHD track; nothing named
DTS2TrueHD or Slint appeared in the account's AppData. Picture and log are
the artifact `app-clean-account`.

Not covered by CI: a Windows without the Visual C++ runtime installed (the
import check stands in for it), SmartScreen and the downloaded-file mark
(the app is unsigned; README explains "More info", "Run anyway").

## 4. The real-movie Arc test and the fidelity check

Plan section 5.2 had the fidelity check on Chris's films done through Remote
Control. Chris doesn't want his PC accessed, so it is folded into the
real-movie Arc test kit he runs himself
(`/mnt/project-files/app-release/RESULT-SHEET.md`): Settings, "Also check
video, subtitles, chapters and attachments" makes the engine compare every
copied track packet by packet, plus chapters, attachments, tags and Dolby
Vision / HDR data (A3's `check_copies`), and the app's logs (text only) come
back with the sheet. The Plex checks are those of section 5.3.

# CI rules

One workflow, `.github/workflows/ci.yml`. Since 2026-12-01 the repository is
public, so GitHub's standard runners (Linux and Windows) cost nothing and have
no monthly limit. The rules below keep runs short and avoid repeats; they no
longer exist to save money.

## What runs when

| Event | What runs |
|---|---|
| Push to a work branch | Nothing. Open a pull request (a push would only run the same checks twice). |
| Pull request (opened, new commits) | Job **Rust (Linux)** always (format, Clippy, tests). The other jobs only when their files changed, see below. |
| Push to `main` (a merge) | Everything except the dispatch-only jobs. Also keeps `main`'s caches warm, which every branch can read. |
| Tag `thdenc-v*` | Everything, and the Windows release. |
| "Run workflow" | Everything; `full`, `long` and `soak` add the whole corpus, the two-hour stream and the 30-minute soak. |
| Changes to `docs/**` or `*.md` only | Nothing (except `docs/research/baseline-*`, which the harness reads). |

A new push to a pull request cancels that pull request's run still in progress.

### Groups

**Rust (Linux)** lists the pull request's files (`dorny/paths-filter`) and
sets three outputs the other jobs check:

- `encoder`: `encoder/`, `tools/thdcheck/`, `tests/*.py`, `tests/reference/`,
  the FFmpeg pin, `patches/`, the Linux FFmpeg and candidate build scripts,
  `scripts/same-bytes.py`, the baseline, the workflow. Runs the harness, both
  "Same bytes" jobs and the Windows build. thdenc has no crates.io
  dependencies, so `Cargo.lock` is not in this group; a change to `[profile]`
  in `Cargo.toml` needs "Run workflow".
- `app`: `app/`, `app-core/`, `tests/remux/`, `Cargo.toml`, `Cargo.lock`, the workflow.
- `tools`: the FFmpeg pin, `patches/`, `scripts/*ffmpeg*`,
  `scripts/fetch-mkvmerge-windows.sh`, the workflow.

The two "App engine" jobs run for `app` or `tools`: they test the engine with
the FFmpeg and mkvmerge the app ships.

On a push, a tag or "Run workflow" all three are `true`.

A job added to the workflow says which group it belongs to:

```yaml
  my-job:
    needs: [rust-linux]          # plus whatever else it needs
    if: needs.rust-linux.outputs.app == 'true'
```

and gets a `timeout-minutes`, so a hung step can't hold a runner for six hours.

## Caches

- Rust: `Swatinem/rust-cache` in every Rust job.
- FFmpeg (Linux build) and the comparison encoders: `actions/cache`, keyed on
  the pin and the build scripts; jobs that only read them use `cache/restore`.
- The test corpus goes from the Linux to the Windows job through the cache.

A pull request can read `main`'s caches but not another pull request's, which
is why merges to `main` still run.

## Measured cost before these rules (2026-11-30 to 2026-12-01)

While the repository was private, Actions refused jobs on 2026-12-01 at about
20:00 UTC: the 2,000 included minutes were used up. The 63 runs since the
repository was created billed about 2,540 minutes (each job rounded up to a
whole minute, Windows counted twice), 2,190 of them on 2026-12-01:

| Job | Runs | Billed minutes | Typical length |
|---|---:|---:|---|
| Harness (four encoders, quick sets) | 53 | 1,490 | 56 min when it completes |
| Windows build (thdenc, same bytes) | 55 | 390 | 10 min (×2) |
| Rust (Linux) | 61 | 156 | 3 to 6 min |
| Same bytes (Linux half) | 17 | 99 | 6 min |
| FFmpeg, comparison encoders (cache hit) | 61 + 61 | 158 | under 1 min, billed as 1 |
| Two-hour stream, soak (by hand) | 2 + 1 | 97 | 33 and 31 min |
| App and tool jobs of the open app pull requests | 21 | 150 | App (Windows) 22 min (×2) |

Half the runs were cancelled by a newer push; most of their minutes are in
the table too. If the repository is ever private again, the harness and the
Windows jobs are the ones to move behind a label or "Run workflow".

## Disc clips: not in CI

The clips in `tests/reference/` are excerpts of Chris's own discs. Since the
repository is public they are not in git, nor in its history (Chris,
2026-12-01; he chose to drop them from CI rather than keep a private copy CI
could fetch). Their copy is in the project's shared files under
`reference-clips/`; in a cloud session `scripts/get-reference-clips.sh`
copies them in and checks the SHA-256 list in `tests/reference/README.md`.

CI sets `DTS2TRUEHD_NO_CLIPS=1`. What that leaves out of CI, and so has to
run in a session (with the clips copied in) before a pull request that could
affect it is merged:

| Check | How to run it in a session |
|---|---|
| The checker's clip tests: Dolby's 7.1 and Atmos references pass clean, and every damage test built on them | `cargo test --release --manifest-path tools/thdcheck/Cargo.toml` (without `DTS2TRUEHD_NO_CLIPS`) |
| The harness's real-audio set (26 cases from the Dolby TrueHD, DTS-HD MA and DTS:X clips, including the size gate on Dolby's 7.1); the Windows same-bytes check used them too, so run `scripts/same-bytes.py` on them with the Linux build at least | `tests/gen_samples.py out/samples --set real`, then `tests/harness.py` and `tests/gate.py` as in the workflow |
| Both Dolby references through every strict check of the harness | the loop of the old "Dolby references pass every check" step: `ffmpeg -i tests/reference/<ref>.mka -map 0:a:0 -c copy -f truehd`, then `tests/harness.py --check-stream` |
| The two-hour 7.1 stream (gate of encoder step 6) | `scripts/long-stream.sh out/samples out/long 120` after the real set |
| The app engine on the disc clips: every source row of CONVERSIONS.md gives its new tracks bit for bit, and a damaged DTS-HD MA clip stops with its time (2 of the 8 engine tests; the other 6 use generated files and run in CI) | `cargo test --release -p app-core` with the tools set as in the "App engine (Linux)" job (without `DTS2TRUEHD_NO_CLIPS`) |

Paste the summary lines into the pull request. A test that needs a clip
checks `clips_present()` (Rust) or whether the clip exists (Python) and
skips only when `DTS2TRUEHD_NO_CLIPS=1`; anywhere else a missing clip is an
error, so a session can't skip them by accident. Jobs that decode a clip on
Windows (the tools' PCM check, the app engine) follow the same rule; their
Windows half has no session equivalent and is lost, which Chris accepted.

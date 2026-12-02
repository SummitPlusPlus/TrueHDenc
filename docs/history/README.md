# The move from DTS-To-TrueHD to TrueHDenc (2026-12-02)

Chris asked on 2026-12-02 to move all work from `SummitPlusPlus/DTS-To-TrueHD` to
`SummitPlusPlus/TrueHDenc` and to delete the old repository afterwards. This page
records what moved and how, so nothing has to be looked up in the old repository.

## What moved

- **Git history.** `main` of the old repository (tip `a6e348e`, PR #26) came over
  unchanged: every commit keeps its hash, author and date. It is joined to
  TrueHDenc's own first commit (`575db8c`, a two-line README) with a merge that
  keeps our files.
- **Branches.** The old repository had 23 branches. 21 of them were fully merged
  into `main`, so their commits are already in this history. The two that were not:
  - `claude/project-thread-djty6k` (old PR #27, open): `docs/research/cloud-tag-push.md`
    and the release item in `docs/TODO.md`. Cherry-picked.
  - `claude/project-thread-nyf34r` (old PR #15, closed without merge):
    `docs/research/german-atmos-fan-edits.md` (recommendation: not an app feature).
    Cherry-picked so the research isn't lost.
- **Pull requests.** All 27, with descriptions and every comment, in
  `DTS-To-TrueHD-pull-requests.md`. Each entry gives the merge commit as it exists
  in this history; GitHub's own record points at commits from before the history
  rewrite of 2026-12-01, which are not here.
- **Links.** References to the old repository (Cargo metadata, the encoder's
  NOTICE, the FFmpeg build script's provenance line, the step log in
  `docs/ENCODER-PLAN.md`) now point here or to the PR archive.

Left as they were, because they record a past run: the FFmpeg paths in
`docs/research/baseline-*/report.md` (`/home/runner/work/DTS-To-TrueHD/...`).

## What the old repository did not have

No issues, releases, tags, branch protection, review comments, Actions secrets
or variables used by the workflow (`ci.yml` only uses `GITHUB_TOKEN`), wiki or
Pages. Its settings were GitHub's defaults (public, merge commit, squash and
rebase all allowed, branches not deleted on merge).

## Never brought over

Nothing from before the history rewrite of 2026-12-01, in particular commit
`476f052` (the old merge of PR #19, which still holds the disc clips), and no
`refs/pull/*`. The disc clips stay out of git; see `tests/reference/README.md`.

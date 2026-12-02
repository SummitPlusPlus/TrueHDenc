# Why cloud sessions can't create the release tag

**Resolved 2026-12-02:** releases are published by `.github/workflows/release.yml`
when a merge into `main` raises a version (Chris: "GitHub does it", the way his
other project works). The workflow creates the tag with `GITHUB_TOKEN` on the
merge CI has just tested, so no session pushes a tag. How it works:
`docs/CI.md`, Releases. The first release, `thdenc-v0.1.0`, went out that way.
The research below explains why a session can't do it itself.

Research of 2026-12-02 for the tag `thdenc-v0.1.0` (first Windows release of
thdenc). Sources: the Claude Code docs (fetched 2026-12-02), safe probes from a
cloud session, and this repository's history and CI.

## Summary

Three routes were tried on 2026-12-01/02 and each was stopped by a different
layer. None of them is a GitHub setting of this repository: the session's token
has admin rights, the repository has no rulesets and no tag protection.

| Route | What stopped it | Can the project change it? |
|---|---|---|
| `git push origin <tag>` | The cloud session's GitHub proxy: it accepts pushes of branches only. | No. Documented, no setting. |
| `POST /repos/{o}/{r}/git/refs` (create the tag through the REST API) | Same proxy: HTTP 403 "Write access to this GitHub API path is not permitted through this proxy". | No. Not documented, but observed. |
| `gh release create` / `POST /releases` with a new tag | The session's auto-mode safety check (a classifier that reviews each action), before anything was sent. | Partly, see below. Would also create a tag the proxy is meant to refuse. |

## 1. git push of a tag

The docs page "Configure cloud environments", section *GitHub proxy*
(https://code.claude.com/docs/en/cloud-environments#github-proxy):

> In Anthropic-hosted environments, all GitHub operations go through a dedicated
> proxy that keeps your real GitHub credentials outside the session's VM,
> independent of the environment's access level.
>
> **Push restrictions**: the proxy rejects branch deletions and pushes of
> anything other than a branch, such as a tag. It doesn't limit which branches a
> push can update.

The rejection happens during the upload, after the connection is open, so git
reports it as a cut connection ("RPC failed", "unexpected disconnect"), which is
what the step 8 thread saw three times. `git push --dry-run` of the tag passes,
because a dry run never sends the upload. The network level of the environment
(None, Limited, Full) does not matter: GitHub always goes through this proxy.
There is no documented setting to allow tags.

## 2. Creating the ref through the REST API

The docs list only two REST restrictions (repositories not attached to the
session, and GraphQL). The proxy in practice also refuses some REST write paths:
`POST git/refs` got HTTP 403 "Write access to this GitHub API path is not
permitted through this proxy". It is the same rule as above, enforced on the
API: no new refs other than branches.

Probe 2026-12-02: starting and cancelling a workflow run
(`POST actions/workflows/ci.yml/dispatches`, `POST actions/runs/{id}/cancel`)
both go through.

## 3. gh release create

`gh release create` with a new tag (or `POST /releases` with `tag_name` and
`target_commitish`) makes GitHub create the tag on its side. In the step 8
thread the auto-mode classifier blocked it before it was sent. The docs
(https://code.claude.com/docs/en/permission-modes) say the classifier allows
pushes to any branch but say nothing about tags or releases, so it judges them
case by case; the request came from the coordinator, not from Chris's own
message, which counts against it. A narrow `permissions.allow` rule is checked
before the classifier, but it can't lift the proxy rule, and using the release
API to create a tag the proxy refuses as a git push is a way around that guard,
so this research does not recommend it.

## Why other sessions can do it

Sessions that run Claude Code on a PC (the desktop app or the terminal) use the
PC's own git and GitHub login. They don't go through the cloud proxy, so they
can push tags. Cloud sessions in any project have the same limit. This
repository has never had a tag (`git ls-remote --tags` is empty), so no cloud
session of this project has managed it.

## The tag must not go on 476f052

`476f052` is the merge of PR #19 *before* the history rewrite of 2026-12-01 that
took the disc clips out of git. It is no longer on `main` (GitHub: "No common
ancestor between main and 476f052") and its tree still holds all 17 clips under
`tests/reference/`. A tag on it would make those clips reachable again in the
public repository and undo the purge. The same merge on the rewritten `main` is
`7884ef0`.

`7884ef0` is not a good target either: its `ci.yml` still decodes the disc clips
(the `real` corpus set in "Same bytes (Linux half)", which the Windows build
needs), so CI would fail before publishing the release.

Tag current `main` instead. Nothing under `encoder/` has changed since `7884ef0`
(`git log 7884ef0..main -- encoder` is empty; `tools/thdcheck` only gained a
test), so thdenc is the same code, and `main`'s CI runs without the clips.

## Ways to get it done, least effort first

1. **Chris pushes the tag from his PC** (one minute, needs Chris every release):
   ```
   git fetch origin
   git tag thdenc-v0.1.0 origin/main   # in a clone of SummitPlusPlus/TrueHDenc
   git push origin thdenc-v0.1.0
   ```
   CI then builds, checks the same bytes and publishes the release. Use a fresh clone of
   `SummitPlusPlus/TrueHDenc` (the project moved there on 2026-12-02); an old
   clone of DTS-To-TrueHD from before the history rewrite still holds `476f052`.
2. **A "Release" workflow** (chosen 2026-12-02, in the form "runs on the merge"
   rather than "started by hand"; see the note at the top). The original idea:
   a `workflow_dispatch` workflow with a version input that only runs on `main`,
   creates the tag with `GITHUB_TOKEN`, builds and publishes the release in the
   same run. A tag pushed with `GITHUB_TOKEN` starts no other workflow, so it must
   do the build itself (calling the existing jobs through `workflow_call`).
   Chris can start it from the Actions tab, and a cloud session can start it
   through the API (proven above). Each release still needs Chris's approval,
   like any outward step.
3. **Ask Anthropic to allow tags** through the proxy (`/feedback`). No timeline.

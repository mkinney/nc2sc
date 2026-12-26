## #198 - The built page as a signed file on a release

**Decided.** Each push to `main` whose page build and tests pass puts the built page as one file, `nc2sc-page-<commit>.tar.gz`, on the release `page`. Before that, GitHub signs a statement (an attestation) of which repository, workflow, branch and commit made the file. https://labs.craftydevs.org takes the newest one and checks that statement. The page on GitHub Pages stays as it is ([23-web-page.md](23-web-page.md)).

- **What goes public.** The same files that GitHub Pages serves already, nothing else.
- **Rights.** Only the job `publish` can write: the release files and the statement. It runs no code of this repository. No token or secret goes to or comes from another repository.
- **One commit, one file.** A file is never replaced, because Labs lets browsers keep the scripts of a commit for a year. The newest five stay, so that Labs has an older one when the newest is broken.
- **Not a version.** The release is a pre-release and never "latest".

**Why.** Labs builds its whole site again at each change, so it needs the page at any time.

**Dropped.**
- A workflow artifact alone: it ends after 90 days at most. A quiet quarter would leave Labs with no page.
- A push from here to Labs or to its host: it needs a token of the other side.
- Building the page again in Labs: a second build that nobody tested, with the tools of two repositories in one job.

**Cost to change.** One job in `pages.yml`. The names of the release and of the files are also in CamCraftLabs, `scripts/site/tool_pages.py`.

# Updating GitHub and publishing a release

These steps bring `asrivastava-curatorial-ws/universal-transliterator` to 2.1.0 (from 2.0.0, or
straight from 1.2.0) and let GitHub Actions build and publish the Windows and Linux installers. They use git and the GitHub CLI
(`gh`) on Linux; the same commands work in Git Bash on Windows.

## 0. Once per computer

```bash
sudo apt install -y git gh          # Windows: winget install Git.Git, then winget install GitHub.cli
gh auth login                       # GitHub.com → HTTPS → log in with a browser
```

Commits should carry your name; set it for this repository (step 1) or for every repository:

```bash
git config --global user.name  "a.srivastava2"
git config --global user.email "a.srivastava@ncsm.gov.in"
```

## 1. Put 2.1.0 into the repository

Use a patch (keeps history: one commit per version) or the source archive.

### A. With the patch (recommended)

```bash
cd ~/universal-transliterator                       # your clone; or: gh repo clone asrivastava-curatorial-ws/universal-transliterator
git config user.name  "a.srivastava2"
git config user.email "a.srivastava@ncsm.gov.in"
git checkout main
git pull --ff-only
git log -1 --format=%s                              # which version the clone is at
```

If it says **Universal Transliterator 2.0.0: Windows, translation, Setup** (2.0.0 is pushed):

```bash
git am ~/Downloads/universal-transliterator-2.1.0.patch
```

If it is still **1.2.0** (2.0.0 was never pushed), apply both versions in one go:

```bash
git am ~/Downloads/universal-transliterator-1.2.0-to-2.1.0.patch
```

Then:

```bash
git log --oneline -3                                # "Universal Transliterator 2.1.0: spelling and grammar" on top
```

If `git am` stops (the clone has other changes), run `git am --abort` and use B.

### B. With the source archive

```bash
cd ~/universal-transliterator
git checkout main && git pull --ff-only
git rm -r -q --cached . && find . -mindepth 1 -maxdepth 1 ! -name .git -exec rm -rf {} +
tar -xzf ~/Downloads/universal-transliterator-2.1.0-source.tar.gz --strip-components=1
git add -A
git commit -m "Universal Transliterator 2.1.0: spelling and grammar"
```

## 2. Check it builds (optional)

The pushes below run the same checks on GitHub (Linux and Windows), so this step is optional.

```bash
pnpm install --frozen-lockfile
pnpm typecheck && pnpm test
cargo test --workspace --locked
pnpm tauri build --bundles appimage        # Linux; on Windows: pnpm tauri build
```

## 3. Push, then tag the release

```bash
git push origin main
gh run list --workflow ci.yml --limit 1             # CI: checks and tests on Linux and Windows
sleep 15 && gh run watch "$(gh run list --workflow ci.yml --limit 1 --json databaseId --jq '.[0].databaseId')"

git tag -a v2.1.0 -m "Universal Transliterator 2.1.0"
git push origin v2.1.0
sleep 15 && gh run watch "$(gh run list --workflow release.yml --limit 1 --json databaseId --jq '.[0].databaseId')"
```

The **Release** workflow builds the installers (Linux on Ubuntu 22.04: `.AppImage`, `.deb`,
`.rpm`; Windows: `.exe` and `.msi`) and attaches them to a draft release. Its last job checks that
all five are there, adds the source archive and `SHA256SUMS`, and publishes the release. It takes
about 20–30 minutes. Then:

```bash
gh release view v2.1.0
gh release view v2.1.0 --web
```

### If something goes wrong

* **The release job fails with HTTP 403** (*Resource not accessible by integration*): the
  repository lets workflows only read. Allow writing, then run the workflow again:

  ```bash
  gh api -X PUT repos/asrivastava-curatorial-ws/universal-transliterator/actions/permissions/workflow \
    -f default_workflow_permissions=write
  gh workflow run release.yml -f tag=v2.1.0 -f platform=all
  ```

  (Or on the website: *Settings → Actions → General → Workflow permissions → Read and write*.)
* **One platform failed**: fix it, push, then rebuild only that platform; the draft keeps the
  other installers. Publish with the `all` run (or `gh release edit v2.1.0 --draft=false`) once
  every installer is attached:

  ```bash
  gh workflow run release.yml -f tag=v2.1.0 -f platform=windows
  ```

* **A tag must point at a fixed commit**: move it and build again.

  ```bash
  git tag -fa v2.1.0 -m "Universal Transliterator 2.1.0" && git push -f origin v2.1.0
  ```

* **Earlier releases** stay as they are; 2.1.0 becomes *Latest*. Installing 2.1.0 over 2.0.0 keeps
  the settings, the session and the downloaded models.

## 4. Describe the repository (once)

```bash
gh repo edit asrivastava-curatorial-ws/universal-transliterator \
  --description "Offline transliteration (42 languages), translation, spelling and grammar for Windows and Linux: IndicXlit, IndicTrans2, Hunspell, LanguageTool" \
  --add-topic transliteration,translation,indic,indictrans2,input-method,spellcheck,languagetool,tauri,rust,offline
```

## Later releases

1. Update the version in `package.json` (the app, the installers and `Cargo.toml` follow it; also
   bump `version` in the root `Cargo.toml`) and add a section to `CHANGELOG.md`.
2. `git commit -am "Universal Transliterator X.Y.Z" && git push origin main`
3. `git tag -a vX.Y.Z -m "Universal Transliterator X.Y.Z" && git push origin vX.Y.Z`

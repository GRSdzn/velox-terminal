# Contributing to Velox Terminal

Reports, translations, documentation fixes and code changes are welcome. You can write in English, Russian or Spanish.

## Report a problem or suggest a feature

[Search existing issues](https://github.com/GRSdzn/velox-terminal/issues) or [open a new one](https://github.com/GRSdzn/velox-terminal/issues/new/choose). For a bug, a short sequence of keystrokes or clicks helps us reproduce it. For a feature, describe the task you want to finish.

Issues and pull requests are public. Replace private paths, hostnames and credentials in examples. Check screenshots for sensitive tab titles and command output. Workspace and session files can contain local paths.

## Run a development build

Use Windows x64, stable Rust, the MSVC C++ build tools and the Windows SDK. Open PowerShell in the repository root to build and launch Velox.

```powershell
cargo build --release --locked
.\target\release\velox.exe
```

Velox stores preferences beside the executable, so the build in `target\release` has its own settings.

For a project on drive D, the optional [GNU setup](setup.cmd) installs Rust under `.tools` in the repository. Run `.\setup.cmd` from PowerShell, then use `. .\rust-env.ps1` in each new development shell to load the local toolchain.

## Find the relevant code

| Area | Start here |
| --- | --- |
| Tabs and split panes | [Window controls](src/app/chrome.rs) and [layouts](src/app/workspace.rs) |
| Shell input and output | [Key encoding](src/input.rs), [ConPTY sessions](src/session.rs) and [rendering](src/view.rs) |
| Local suggestions | [Prompt and command matching](src/hints.rs), [flags](src/hints/catalog.rs), [project detection](src/project.rs) and [completion menu](src/app/panels/launcher.rs) |
| Settings and language | [Preferences](src/config.rs) and [translations](src/i18n.rs) |
| Colors and themes | [Color editor](src/app/panels/colors.rs), [terminal palettes](src/palette.rs) and [interface themes](src/ui.rs) |

For new interface text, use English keys and add Russian and Spanish translations. Try long labels in a narrow window.

## Check a change

The [Windows workflow](.github/workflows/windows.yml) runs these checks alongside the build.

```powershell
cargo fmt --check
cargo clippy --release --locked --all-targets -- -D warnings
cargo test --release --locked
```

Some tests start temporary CMD and Windows PowerShell sessions. For UI regressions, [interaction tests](src/app/interaction_tests.rs) show how to check the frame that handles a click.

Keep the pull request focused. Describe what changed for the user and how you checked it. A small regression test or a before-and-after screenshot can make a fix easier to review.

## Package a release

1. Update the version in `Cargo.toml`, `Cargo.lock` and [the installer](installer/velox.nsi). Put a `# Velox Terminal vX.Y.Z` section at the top of [CHANGELOG.md](CHANGELOG.md) and keep the [README](README.md) download links on the published release until the new files are available.
2. Run the checks and build the release binary. With NSIS 3 on PATH, run `.\scripts\package.ps1`. The [packaging script](scripts/package.ps1) writes the installer, portable ZIP, checksums and release notes to `dist\vX.Y.Z`.
3. Check both downloads and the hashes in `SHA256SUMS.txt`. After the Windows build passes, tag the tested commit. Use `RELEASE_NOTES.md` for the release description. Attach the installer, ZIP and checksums with the generated names so the in-app updater can find them.
4. Verify the downloads on GitHub, then update the installer, ZIP and checksum links in the README and remove the source-only version notice.

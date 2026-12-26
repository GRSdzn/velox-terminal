# Velox Terminal v0.1.0

The first Windows x64 release of Velox brings live shell sessions, tab groups and local completions into one Rust application.

## Choose a download

- **Windows x64 Setup** lets you choose English, Russian or Spanish, select an installation folder and optionally add **Open with Velox** to File Explorer. The context menu works on folders, drives and empty space inside a folder.
- **Portable ZIP** includes `velox.exe`, the Aurora palette, documentation and the MIT license. Extract it to a writable folder and run the executable.
- **SHA256SUMS.txt** contains checksums for both downloads. Run `Get-FileHash .\velox-terminal-0.1.0-windows-x64-setup.exe` to check the installer.

## Try it in a minute

1. Open a second tab with **Ctrl+Shift+T** and drag it to the edge of the window.
2. Use **Ctrl+Shift+G** to switch between a stack, columns, rows and a grid.
3. In PowerShell or CMD, press **Ctrl+Alt+H** to enable local suggestions. Type `git st`, then press **Right** to complete the command. Press **Enter** to run it.
4. Open **Ctrl+Shift+K** to find actions. In **Settings**, choose a font, import `aurora.json`, remap shortcuts or adjust background transparency.

## Before you install

These builds are unsigned. Windows may show a publisher warning. The installer runs for the current user. The portable build does not register Explorer actions.

Project and Git detection work with standard PowerShell and CMD prompts. Git Bash and WSL use the built-in suggestion dictionary. Blur depends on Windows settings. Tab groups are not restored after closing the application.

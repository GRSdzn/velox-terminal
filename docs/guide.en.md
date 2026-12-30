# Velox Terminal user guide

[Overview](../README.md) · [Русский](guide.ru.md) · [Español](guide.es.md) · [Downloads](https://github.com/GRSdzn/velox-terminal/releases/latest)

## Get started

Choose the **installer** for a Start menu shortcut and optional **Open with Velox** integration in File Explorer. Choose the **portable ZIP** to run `velox.exe` directly from a writable folder. Both builds run on Windows x64 with ConPTY and OpenGL. Rust is only required for development.

The installer lets you choose English, Russian or Spanish and the installation directory. Change the UI language later under **Settings → General**. The language of your shell and its output is controlled by the shell itself.

Start Velox in a particular folder from PowerShell with this command.

```powershell
.\velox.exe --directory "D:\My projects"
```

## Files and Git

Starting with 0.5.0 Velox Terminal includes the file browser and editor. Check **Git graph and branches** in Setup for Git integration. **Velox Max** selects all optional components including the File Explorer shortcut. You can toggle Git later in **Settings → General → Optional features**, including in the portable build. The selection lives beside the executable in `velox.tools`.

- **Ctrl+Alt+E** opens the file tree. Use arrows or **h j k l** to navigate and expand folders, **Enter** to open, **Backspace** for the parent and **~/** for the shell directory. **Ctrl+C** copies the selected path. **Ctrl+N** creates a file in the selected directory.
- **/** filters visible names. **Ctrl+P** searches relative paths in subfolders. Match letters in order, skipping any in between. Search stops at 5,000 files and skips folders such as `.git`, `target` and `node_modules`.
- **Ctrl+B** switches focus between tree and editor. **F11** expands the panel. Wide panels show both side by side. **Ctrl+Tab** and **Ctrl+Shift+Tab** switch files. **Ctrl+W** closes the current file. **Esc** dismisses search or returns input to the shell.
- In the editor, **Ctrl+Left/Right** moves by word. Add **Shift** to select. **Ctrl+Backspace** and **Ctrl+Delete** delete backward and forward by word. **Tab** and **Shift+Tab** indent and outdent selected lines. **Ctrl+F** finds text, **F3** and **Shift+F3** cycle matches, and **Ctrl+G** jumps to a line.
- **Ctrl+S** saves the active file. Open up to 24 local UTF-8 files of up to 512 KiB each. Velox preserves the BOM and LF or CRLF line endings. Mixed endings are unsupported. If the file changed on disk, copy your edits before reopening it.
- **Ctrl+V** prefers clipboard text. In a regular shell, pasting a picture shows a preview card. Queue up to eight images. Press **Tab** or **Enter** to insert the paths without running a command, **Backspace** to remove the last card or **Esc** to cancel. Click a preview to copy its path. Inserted and copied PNGs stay in `pastes` beside `velox.exe`. Cancelling removes unused temporary copies.
- In compatible Windows builds of Codex CLI running under PowerShell or CMD, a pasted picture becomes an attachment such as `[Image #1]`. Hover to see the image, dimensions and path, then click to copy the path. Previews require an unambiguous match to a Velox paste in the same session.
- In supported Codex chat views, one wheel notch scrolls three lines. Hold **Shift** to scroll the terminal buffer. Command highlighting uses the current ANSI palette for requests, elapsed time and tool activity.
- At standard CMD, Windows PowerShell and Codex prompts, **Ctrl+←/→** moves by word and **Ctrl+Shift+←/→** selects within one input row. Use **Ctrl+C** to copy, delete the selection or type to replace it.
- In the editor, images go into `assets` beside the document. Velox inserts a Markdown image link or a relative path in other formats. Undoing the insertion keeps the PNG on disk.
- **Ctrl+Alt+G** opens Git. Install Git for Windows on PATH. Click one of the latest 250 commits across all refs to inspect its patch, or right-click to copy its hash. Under **Branches**, click a local branch or enter a new name and click **+**, then confirm the switch. Click a remote branch to copy its name.
- **Changes** lists file status and offers separate working tree and staged diffs. Click a changed text file to open it in the editor. Untracked files only appear in the list. Refresh after shell commands and choose **Load repository** after changing directories.

Drag the left edge to resize. Use the same shortcut again to hide the panel. Standard PowerShell and CMD prompts track local Windows folders. Other shells use the last known Windows directory. Open trusted repositories because Git may run configured filters and hooks.

## Build problems, checkpoints and keyboard links

- **Ctrl+Alt+B** or the status count opens diagnostics from the last recognized command in the active pane. Click a message or press **F8** or **Shift+F8** to edit the file. Save, press **Esc** and rerun the command in the shell. Complete consecutive runs of the same recognized command in the same folder are compared by location and message. Velox recognizes common Rust, GCC/Clang, TypeScript and MSVC formats, up to 200 locations in the last 1500 terminal rows. Diagnostics stay in memory.
- **Ctrl+Shift+O** marks visible URLs, local paths and hashes. Type the letters to open, hold **Ctrl** to copy or **Shift** to insert without Enter. **Esc** cancels. Hashes are copied unless the current Git repository is already loaded.
- **Ctrl+Alt+L** opens local history for the current folder. Save your files first, name a checkpoint and click **Create**. Click its name to compare it with disk. Select a changed or deleted file, preview the first difference and use **Restore in editor**. Only **Ctrl+S** writes to disk. The parent folder must exist. New files are left untouched.

Manual checkpoints include up to 3000 saved UTF-8 files of up to 512 KiB each and 24 MiB total. Hidden entries, links, common build folders and some sensitive files such as `.env` are skipped. Files are compressed **without encryption**. Git ignore rules do not apply. Avoid folders with private data.

**History → Storage** shows usage across projects. The default is `%LOCALAPPDATA%\Velox-History-v1`, 256 MiB and up to 500 checkpoints. Choose an existing local parent folder and a limit of 16–4096 MiB. Switching folders leaves previous checkpoints in place. Switch back to access or delete them. At capacity Velox stops creating checkpoints. Confirm deletion of a single checkpoint with **×** or use **Clear all projects** in the current storage folder.

## Keyboard shortcuts

| What you want to do | Default shortcut |
| --- | --- |
| Open a tab | `Ctrl+Shift+T` |
| Open a tab in the current group | `Ctrl+Alt+N` |
| Duplicate the tab or group in new shells | `Ctrl+Alt+D` |
| Move a tab left or right | `Ctrl+Shift+PageUp` / `Ctrl+Shift+PageDown` |
| Switch tabs | `Ctrl+Tab` / `Ctrl+Shift+Tab` |
| Find a tab by name, number or folder | `Ctrl+Shift+A` |
| Find any action | `Ctrl+Shift+K` |
| Save or reopen a workspace | `Ctrl+Shift+S` |
| Reopen a closed pane or tab in a fresh shell | `Ctrl+Shift+R` |
| Zoom the active pane or restore the split | `Ctrl+Shift+Enter` |
| Jump to one of the first nine tabs | `Ctrl+1` through `Ctrl+9` |
| Search output, with optional case sensitivity and regex | `Ctrl+Shift+F` |
| Open PowerShell, CMD, Git Bash or WSL when installed | `Ctrl+Shift+P` |
| Add a pane on the right or below | `Ctrl+Shift+D` / `Alt+Shift+D` |
| Change the group layout | `Ctrl+Shift+G` |
| Move between panes | `Alt+Arrow` |
| Detach or close a pane | `Ctrl+Shift+U` / `Ctrl+Shift+W` |
| Toggle local suggestions | `Ctrl+Alt+H` |
| List and filter completions when suggestions are enabled | `Ctrl+Space` |
| Open the settings tab | `Ctrl+,` |
| Change theme, font size and transparency over the live terminal | `Ctrl+Shift+,` |
| Pin or unpin the current tab | `Ctrl+Alt+P` |
| Focus on one pane and hide the window controls | `Ctrl+Shift+F11` |
| Toggle the drop-down terminal | `Ctrl+Alt+Space` |
| Copy the last command's output | `Ctrl+Alt+C` |

## Arrange tabs and panes

Press **Ctrl+Shift+N** to open a second window. Drag a terminal tab or group onto the other window’s tab bar and release at the insertion line. Drop it on the terminal area to append it. You can also right-click a tab and choose **Move to new window**. The shell, running commands and scrollback move with it. Moving the last tab closes the empty window.

Both windows must come from the same copy of Velox and run with the same Windows privileges. Close extra windows before updating.

Click the [tab count](tabs-en.png) or press **Ctrl+Shift+A** to search open tabs by name, number or folder. Use the arrow keys to select a result and press **Enter** to switch. Scroll over the tab bar to cycle through tabs. Arrows next to the count appear when space allows and some tabs are hidden. With three or more shell tabs, Velox uses folder names to distinguish identical shell profiles in different directories. Your custom tab names always take priority.

Open **…** for actions such as search, split and focus mode. Wider windows also show shortcuts in the status bar. Click the terminal dimensions there to pick a layout.

In **Settings → General**, choose **Accordion** to expand the active group in the tab bar. Click the group count to keep it open when you switch away. Choose **Vertical** for a sidebar on either side. Drag its inner edge to resize it or double-click the edge to reset its width.

![Expanded Atlas group](accordion-en.png)

- Ctrl-click individual tabs or Shift-click a range, then drag the selection together or right-click to group, tile, pin or close it. Esc clears the selection. **Ctrl+Shift+G** lets you name and color a group. Drag a member to reorder it.
- **Ctrl+Tab** and **Ctrl+Shift+A** reach individual sessions inside groups. **Shift + wheel** scrolls the horizontal strip without changing the active shell. General settings include cycling by recent use, opening next to the active tab, returning to the previous tab on close, a stacking delay and optional terminal previews. Leave previews off when sharing sensitive output.
- Ctrl-drag a tab or group to the insertion line to place a copy there. **Ctrl+Alt+D** puts the copy next to the original.
- Right-click to close tabs on either side or all other tabs. Bulk close skips pins and asks for confirmation. **Recently closed** keeps up to ten entries per window. Duplicate and restore launch fresh shells with the saved profiles and folders. Running processes and terminal history stay with the original shells.

Drag a tab to the left, right, top or bottom edge of the terminal. The highlighted area shows where the pane will land. To split off a pane, drag its header into empty space in the tab bar. Drop one tab on another to create a stack.

![Detach a pane and drag its tab back to the right edge](split-panes.gif)

Right-click a tab for pinning and layout actions. A pin keeps the tab at the front and protects it against accidental closure. In compact mode, click the group count to pick a pane. With tabs on the left, use the chevron to collapse a group. **Esc** returns from focus mode.

The drop-down shortcut works inside Velox by default. In **Settings → Window**, enable the global shortcut to bring the running terminal above other apps. Press it again while Velox is active to restore the previous window placement.

Double-click a pane header to zoom it or a divider to balance a split. Drop files or folders in a pane to insert quoted paths. Hold **Ctrl** to underline a visible path, web address or label followed by a target in parentheses. **Ctrl+click** opens text files in Velox, folders in Explorer and websites in the default browser. Use `D:/project/main.rs:42:7` or `file:///D:/project/README.md#L42` to jump to a location. Quote paths containing spaces or put them in parentheses. **Ctrl+right-click** copies the target. **Ctrl+Shift+click** shows the file in Explorer. In mouse-aware console applications, hold **Shift** to select text. In search, use **Enter** for older matches and **Shift+Enter** for newer ones.

## Follow a command

The time in the status bar doubles as a button to copy the last result. Velox recognizes ordinary PowerShell and CMD prompts and common Bash prompts ending in `$ `. It shows an exit code only if a shell reports one via OSC 133 or 633. Custom prompts, wrapped input, resizing the terminal and lines evicted from scrollback can make output unavailable. The optional alert for tasks lasting at least ten seconds takes you back to the pane that finished.

## Check for updates

Open [Settings → Updates](updates.png) and select **Check for updates**. Velox contacts GitHub only when you press the button. A small dot marks the section when a newer stable release is available. Read the release notes before updating.

Starting with 0.5.0, save your work and select **Update and restart**. Running commands stop. Velox checks the archive against the SHA-256 digest from GitHub, replaces only `velox.exe` and reopens your tabs and folders in fresh shells before closing the original window. Select **Cancel download** or leave the page to cancel the download.

On 0.4.0 or earlier, or if the digest is unavailable, download the installer or ZIP in your browser. Save your work and close Velox. Install into the existing folder or, for a portable copy, replace only `velox.exe`.

## Return to a project

Open the folder button or press **Ctrl+Shift+S**. Name the layout and save it. A workspace remembers up to 32 shell profiles and local folders, group names, pane titles, split ratios and focus. Reopening it adds tabs to the current window. Velox starts fresh shells and never replays commands. **Restore session on launch** is optional. Opening a folder from Explorer always starts in that folder and leaves the saved session alone.

Workspaces live in `velox.workspaces.json` beside the executable. Session restore uses `velox.session.json` in the same folder. Both files can contain private paths. Standard PowerShell and CMD prompts let Velox follow directory changes. With other shells or custom prompts, expect the last recognized Windows directory, usually the launch folder.

## Work in context

Suggestions are off by default. Press **Ctrl+Alt+H** to turn them on. Type `git st` and press **Right** to complete `git status`. Press **Enter** to run it. When enabled, Velox reads the visible prompt and checks local project markers, paths and Git refs in the background. The completion engine keeps no command history and makes no network requests.

In v0.4.0, use **Ctrl+Right** for one word or **Esc** to dismiss. Try `cargo test --rel` or `git status --sh`. A suggestion that would run past the right edge appears next to the cursor. Press **Ctrl+Space** to [browse completions](completions.png). Filter by command or description, use the arrows to select a match and press **Tab** or **Enter** to insert it. Outside the menu, **Tab** still goes to your shell.

With standard PowerShell and CMD prompts, try `git switch fe` for local branches, `git add README.md sr` for another path or `npm run ` for script names from a local `package.json`. The latter also works with pnpm, Yarn and Bun. Velox reads script names without running them. For paths with spaces, start the argument with a double quote. PowerShell also supports single quotes and escaped spaces.

Git Bash and WSL support the built-in command dictionary. Custom prompts and commands that wrap off the screen may prevent suggestions.

| [Four-pane grid](grid.png) | [General settings and language](appearance.png) |
| --- | --- |
| ![Four panes](grid.png) | ![General settings](appearance.png) |

## Make it yours

Maximized, full-screen and snapped windows use square corners. On Windows 10 version 1903 and later, try **Win+Left** or **Win+Right**. Detach the window to restore your **Settings → Window → Rounded corners** preference.

Press **Ctrl+,** to open Settings at the end of the tab bar. Drag it to a new position, including in the sidebar. **Ctrl+1…9** follows the order in **Ctrl+Shift+A**. Closing Settings resets its position. Switch to a shell with **Ctrl+Tab** and come back without losing your settings search. Use **General** to export or import a JSON file with preferences, colors and shortcuts. The UI language, custom font path, global shortcut activation and session restoration stay local. Importing requires confirmation.

On first launch, builds from source use [Mono](mono.png). Paths and commands use shades of gray, with muted ANSI colors for diagnostics. To switch an existing profile, choose **Terminal area → Mono** and click **Use Mono for interface too**. Edits to other palettes are preserved.

In **Settings → Colors**, choose **Terminal area** for the shell or **Velox interface** for tabs, menus and controls. Click a command, the cursor or the background in the sample to select that color. The editor names the element and explains where the color appears. Pick a swatch, paste a hex value such as `#201A31` or change the RGB values. **Reset** affects only the selected color.

![Interactive command line sample and terminal color editor](colors-en.png)

Under **Terminal area**, **Links and highlights** controls links, search matches and the current line. **Interface accent** applies to buttons, switches and the active tab indicator. Changing a terminal palette preserves the interface theme and its colors. The [quick appearance menu](quick.png) leaves the terminal visible. In **Colors**, edit the colors of commands, options, arguments and operators independently. The renderer preserves explicit shell colors. In **Terminal**, toggle the current line highlight, command separators and syntax highlighting. In **Font and cursor**, adjust cursor opacity and blinking. Disabling smooth transitions also stops the blink.

Import [Aurora](../themes/aurora.json) in **Settings → Colors → Terminal area**, choose a monospaced TTF or OTF font, or remap shortcuts. Adjust background transparency with **Ctrl+Shift+Wheel**. Blur depends on Windows composition settings. Preferences are stored in `velox.ini` and `velox.lang` beside the executable.

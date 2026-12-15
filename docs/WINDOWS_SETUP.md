# PrivaClean on Windows 10 / 11

All files are on the [Releases](https://github.com/TNFX1/PrivaClean/releases) page.

## Install

### Installer (recommended)

Download `PrivaClean_<version>_x64-setup.exe` and run it.

* Installs for your account only: **no administrator rights** needed.
* Adds a Start-menu entry, an uninstaller, and **Remove hidden info** (Turkish: *Gizli bilgileri
  temizle*) to the right-click menu of JPEG, PNG, WebP, HEIC, AVIF, MP4, MOV, PDF, Word, Excel and PowerPoint files and of
  folders. It does not change which app opens those files.
* The installer speaks English and Turkish.

On Windows 11 the item is under **Show more options** (or **Shift + right-click**), like most
non-Microsoft entries.

### Portable

Download `PrivaClean-Portable-<version>.exe` and run it; nothing is installed. Settings are still
stored in `%APPDATA%\PrivaClean` (not next to the exe). The portable exe adds no right-click menu.

### SmartScreen warning

The installer is not code-signed yet, so Windows may show *Windows protected your PC*. Choose
**More info → Run anyway**. You can compare the file with the one on the Releases page first.

### WebView2

PrivaClean draws its window with Microsoft Edge WebView2, which is part of Windows 11 and of
up-to-date Windows 10. If it is missing, the installer downloads Microsoft's official installer for
it. The portable exe needs it to be installed already
([download](https://developer.microsoft.com/microsoft-edge/webview2/)).

### Updating

Run the newer installer; it replaces the old version and keeps your settings.

## Where things are

| What | Path |
| --- | --- |
| Cleaned files | next to the original as `name.clean.ext` (default), in a folder you pick, or over the original, as chosen in the window |
| Settings | `%APPDATA%\PrivaClean\settings.json` |
| Program (installer) | `%LOCALAPPDATA%\PrivaClean\` |
| Web engine data | `%LOCALAPPDATA%\com.privaclean.app\`: created by WebView2. Holds no file contents or names. |
| Logs, history, recent files | none are written |

## Uninstall

Uninstalling removes the program only. **Your files and the `.clean` copies PrivaClean wrote are never
touched.**

### 1. Remove the program

* **Installer version:** *Settings → Apps → Installed apps*, find **PrivaClean**, choose
  **⋯ → Uninstall** (Windows 10: *Settings → Apps → Apps & features → PrivaClean → Uninstall*). This
  removes the program, the Start-menu entry and the right-click items.
* **Portable version:** close PrivaClean and delete `PrivaClean-Portable-….exe`.

WebView2 is part of Windows and is shared with other apps; it is not removed and shouldn't be.

### 2. Remove your settings (optional)

Press **Win + R**, paste each line and press Enter, then delete the folder that opens:
```
%APPDATA%\PrivaClean
%LOCALAPPDATA%\com.privaclean.app
```
Or in PowerShell:
```powershell
Remove-Item -Recurse -Force "$env:APPDATA\PrivaClean", "$env:LOCALAPPDATA\com.privaclean.app" -ErrorAction SilentlyContinue
```

## Notes

* The command line (`privaclean scan`, `privaclean clean`) is documented for Linux; on Windows use the
  window or the right-click menu.
* Cleaned copies inherit the permissions of the folder you save into.

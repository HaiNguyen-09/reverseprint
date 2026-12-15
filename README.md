# Reverse Print

A lightweight native Windows system-tray utility that reverses printed page order while preserving 100% of the source application's formatting, margins, fonts, and layout, then forwards the reversed job to your selected physical printer.

Created using AI - Gemini 4 Neon and Gemini 4 Hydrogen

Note that make sure dont set this as a default printer! can be configured in windows setting > device > printer

---

## Why This Exists

Many office suites and PDF viewers either lack a reliable one-click **Reverse Print** option or require manual page-range workarounds, i feel it kinda complicate so i created this solution hope it helped some.

**Reverse Print** solves this at the Windows print-spooler level: you print normally to the **`Reverse Print`** virtual printer from **any** Windows application (WPS Office, Microsoft Word, Edge, PDF readers, etc.), and it automatically reverses the page order before sending the job to your physical printer.

---

## What It Does

- **Tray-Only Background App:** Runs silently in the Windows notification area with no main window.
- **Minimal Native Context Menu:** Right-clicking the tray icon shows only:
  - **Select Printer** — choose any installed physical printer (saved persistently to `%APPDATA%\ReversePrint\config.ini`).
- **100% Formatting Preservation:** Never re-opens or re-renders `.docx` or `.pdf` files. Page dimensions, orientation, margins, scaling, and fonts remain untouched.
- **Windows Toast Notifications:** Emits `Reverse in process` when a print job is captured and `Reverse complete` right before dispatching to the target printer. (Can be turned off)

---

## How It Works

```text
Any Windows App (WPS Office / Word / PDF / Browser)
   │
   ▼  Print to "Reverse Print"
Windows Print Spooler (Microsoft Software Printer Driver)
   │
   ▼  OpenXPS (.oxps) stream over TCP 127.0.0.1:19100 (ReversePrintPort)
reverse-print.exe (Resident Tray + TCP Listener)
   │  Streams to %TEMP%\reverse-print\job-*.oxps (64 KB buffer)
   │  Shows toast: "Reverse in process"
   ▼
reverse-print.exe --worker (Short-Lived COM XPS Worker)
   │  1. Opens .oxps via IXpsOMObjectFactory1
   │  2. Reverses document & page order (IXpsOMPageReference)
   │  3. Shows toast: "Reverse complete"
   │  4. Dispatches via IPrintDocumentPackageTargetFactory -> Target Printer
   │  5. Deletes temp .oxps file and exits (OS reclaims 100% of worker RAM)
   ▼
Selected Physical Printer (e.g., Canon LBP2900)
```

---

## Performance & Memory

Built in pure native **Rust** using direct Win32 and COM XPS APIs—no Electron, WebView2, or heavy runtime:

- **Binary Size:** ~`421.5 KB` (`reverse-print.exe`)
- **Idle RAM:** ~`1.7 MB` Private Memory / ~`0.3–2.4 MB` Working Set
- **Job Processing:** Incoming print streams are buffered in `64 KB` chunks to disk, and page reversal runs in a short-lived worker process that exits immediately after dispatch—preventing memory leaks and keeping resident RAM under `10 MB`.

---

## How to Install

### Option 1: Windows Installer (Recommended)
1. Run `dist\ReversePrintSetup.exe`.
2. The installer:
   - Installs `reverse-print.exe`
   - Registers the **`Reverse Print`** virtual printer and **`ReversePrintPort`** (`127.0.0.1:19100`)
   - Launches **Reverse Print** in the system tray
3. Right-click the **Reverse Print** tray icon → **Select Printer** → choose your physical printer (e.g., `Canon LBP2900`).
4. In any application, print to **`Reverse Print`**.

### Option 2: Build & Install from Source
Requirements:
- [Rust](https://www.rust-lang.org/) (`stable-x86_64-pc-windows-gnu` toolchain with `w64devkit` / `windres`)
- [Python 3](https://www.python.org/) with `Pillow` (`pip install pillow`)
- [Inno Setup 6](https://jrsoftware.org/isinfo.php) (`ISCC.exe`)

Steps:
```powershell
git clone https://github.com/HaiNguyen-09/reverseprint.git
cd reverseprint
powershell -NoProfile -ExecutionPolicy Bypass -File .\build.ps1
.\dist\ReversePrintSetup.exe
```
`build.ps1` compiles `target\release\reverse-print.exe` and packages the Windows installer at `dist\ReversePrintSetup.exe`. Running the installer registers the `Reverse Print` virtual printer and launches the tray utility.

<p align="center">
  <img src="docs/assets/banner-en.png" alt="Voice Bridge — local dictation for Windows, Russian and English" width="100%">
</p>

<p align="center">
  <a href="README.md">Русский</a> · <b>English</b>
</p>

<p align="center">
  <a href="https://github.com/ddyakovlev1/voice-bridge/releases/latest"><img src="https://img.shields.io/badge/Windows-v1.2.0-ff7a1a?style=flat-square" alt="Latest Windows release"></a>
  <a href="https://github.com/ddyakovlev1/voice-bridge/releases/tag/android-v1.0.3"><img src="https://img.shields.io/badge/Android-v1.0.3-3DDC84?style=flat-square&logo=android&logoColor=white" alt="Android v1.0.3"></a>
  <img src="https://img.shields.io/badge/Windows-10%20%2F%2011%20x64-0078D6?style=flat-square&logo=windows&logoColor=white" alt="Windows 10/11 x64">
  <img src="https://img.shields.io/badge/Rust-2024-000000?style=flat-square&logo=rust&logoColor=white" alt="Rust 2024">
  <a href="LICENSE"><img src="https://img.shields.io/github/license/ddyakovlev1/voice-bridge?style=flat-square&color=3dd16a" alt="MIT"></a>
</p>

<p align="center">
  <a href="#windows"><b>Windows</b></a> ·
  <a href="#android"><b>Android</b></a> ·
  <a href="https://github.com/ddyakovlev1/voice-bridge/releases/latest">Download for Windows</a> ·
  <a href="#quick-start">Quick start</a> ·
  <a href="#features">Features</a> ·
  <a href="#privacy">Privacy</a> ·
  <a href="#limitations">Limitations</a>
</p>

**Voice Bridge** is a small Windows tray app for dictating into any text field: editor, chat, browser, terminal. No cloud, no subscription, no graphics card. While you hold the hotkey, it records from the microphone. When you release it, the speech is recognized by the **GigaAM-v4** model right on your computer, cleaned of filler sounds and repeats, and typed where the cursor is.

There is also an [Android app](#android): a floating button over the text field, recognition by the same model right on the phone, offline. It has its own version numbers.

> **Languages:** Voice Bridge recognizes **Russian and English** speech, and its interface is available in both. The removal of filler words works for Russian. The interface starts in Russian: open the tray menu and choose **Язык (Language) → English**.

Your voice is never sent anywhere. The app itself contains no network code: you need the internet only once, to download the model and ONNX Runtime.

# Windows

## What it looks like

<p align="center">
  <img src="docs/assets/tray-menu-en.png" alt="Tray menu with the microphone submenu" width="600">
</p>

<p align="center"><sub>Tray menu: item numbers on the left, digit and Enter selection, Settings with dictation and menu keys.</sub></p>

| Recording | Recognizing | Text in clipboard |
|:---:|:---:|:---:|
| <img src="docs/assets/pill-recording.png" alt="Recording indicator" width="163"> | <img src="docs/assets/pill-processing-en.png" alt="Recognition indicator" width="201"> | <img src="docs/assets/pill-copied-en.png" alt="Text copied to clipboard" width="206"> |
| Microphone level | “Recognizing…” | Nowhere to type: text is in the clipboard |

## Features

- **Hold to talk, not toggle.** Hold a key, a key combination, a mouse button or the wheel, speak, release. Side mouse buttons start recording immediately. A single typing key or the left, right or middle mouse button has a short delay, so that normal typing, clicking and dragging keep working.
- **Recognition entirely on the CPU.** GigaAM-v4 e2e RNN-T in int8: Russian and English text with punctuation and capitals, about 0.34–0.46 s for a 9 s phrase (i5-12450H).
- **Cleanup without a second neural network.** Rules remove hesitation sounds, filler words and repeats, and fix commas, spaces and capitalization. The meaning is not rewritten.
- **Types into any field.** Unicode via `SendInput`, so emoji and Cyrillic survive. A space follows the text, so you can dictate the next phrase right away. If no text field has focus (on the desktop, for example), the window runs as administrator or input is blocked, the text goes to the clipboard and a “Copied, Ctrl+V” pill appears.
- **Custom menu and indicator.** Dark theme, own windows, DPI-aware. Animations are turned off together with Windows animations.
- **Numbered menu with keyboard control.** Each item has a number on the left: press a digit to highlight it, Enter or the same digit again to choose. Applying a setting, ticking a checkbox or opening a submenu keeps the menu open; it closes on a second click on the tray icon, a click outside, Esc in the root or pressing the menu key again.
- **Your own menu key.** Settings holds "Dictation key…" and "Menu key…" (a key or combination; not set by default). The menu can also be opened from the keyboard: Win+B → Enter on the tray icon.
- **Ignoring key presses.** The tray menu has an "Ignore key presses" item: ticking "Ignore" disables the dictation hotkey until the computer restarts, and "In apps…" opens a small window with a list of programs and checkboxes — the hotkey does nothing in the checked apps. The app list is stored in `settings.json`.
- **Memory mode.** “Keep the model loaded” gives a fast start and takes about 300 MB of RAM. “Unload when idle” leaves about 40 MB after 10 minutes without dictation.
- **Command line.** `voice-bridge.exe --transcribe file.wav` recognizes a recording and prints the cleaned text.

## Quick start

### Ready-made release

1. Download the archive from [**Releases**](https://github.com/ddyakovlev1/voice-bridge/releases/latest).
2. Unpack it into any folder.
3. Run `install.cmd` (or `powershell -ExecutionPolicy Bypass -File setup.ps1 -Target .`).
   The script downloads the model (~235 MB) and `onnxruntime.dll` (~20 MB) next to the program, once.
4. Run `voice-bridge.exe`. Its icon appears in the notification area.
5. Hold **Right Ctrl**, say a phrase and release.

> The build is not signed with a paid certificate, so SmartScreen may warn you on the first run. The source is open, so you can build the exe yourself.

**Requirements:** Windows 10/11 x64, a microphone, about 260 MB of disk space for the model and runtime. Internet only during installation.

### From source

You need [Rust](https://rustup.rs/) 1.85+ (edition 2024). The build is tested on `stable-x86_64-pc-windows-gnu`.

```powershell
git clone https://github.com/ddyakovlev1/voice-bridge.git
cd voice-bridge

# once: the model and onnxruntime.dll into dist\
powershell -ExecutionPolicy Bypass -File setup.ps1

# release build, the exe is copied into dist\
powershell -ExecutionPolicy Bypass -File build.ps1

.\dist\voice-bridge.exe
```

`setup.ps1` puts the files into `dist\` by default. Use `-Target <folder>` to put them elsewhere, which is how the portable release is made.

## First run

On the first run, `settings.json` is created next to the exe with the defaults:

- dictation key — **Right Ctrl**;
- menu key — **not set**;
- microphone — **system default**;
- memory mode — **keep the model loaded**;
- start with Windows — off.

If the file is deleted or damaged, the app does not crash: it uses the defaults on the next run.

## Tray settings

Each menu item has a number on the left: press a digit to highlight it, `Enter` or the same digit again to choose it (a submenu item opens it; `Esc` steps back). Two-digit numbers are typed as two digits within a second. Applying a setting or ticking a checkbox keeps the menu open.

| Menu item | What it does |
|---|---|
| **Microphone** | System default or any connected device. The list refreshes in the background, so the menu opens at once. If the chosen microphone is disconnected, the system one is used and the indicator says so. |
| **Memory mode** | Keep the model loaded, or unload it after 10 idle minutes. |
| **Start with Windows** | Adds or removes an entry in `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`. |
| **Language** | Russian or English interface, applied at once. |
| **Settings** | "Dictation key…" and "Menu key…" — capture a key or combination: hold and release; `Esc` cancels, `Delete` clears the menu key. A key already used for dictation is not saved. |
| **Ignore key presses** | "Ignore" disables the dictation hotkey until the computer restarts. "In apps…" opens a window with a list of programs and checkboxes: the hotkey does nothing in the checked apps. The selection is stored in `settings.json`. |
| **Exit** | Closes the app. |

Settings are stored in `settings.json` next to the exe, along with the chosen microphone, memory mode and ignored apps.

## Command line

```powershell
Start-Process -Wait -NoNewWindow -RedirectStandardOutput out.txt `
  -FilePath .\dist\voice-bridge.exe -ArgumentList '--transcribe','file.wav'
Get-Content out.txt
```

`--transcribe` reads a WAV file (16 kHz mono, other formats are converted), runs the same recognition and cleanup and prints the text to stdout. The GUI app has no console, so the output must be redirected.

## How it works

1. A **hook** catches the keyboard and mouse and does only light work in the callback.
2. A **gesture recognizer** decides when to start, stop or cancel recording. It knows nothing about Win32 and is tested separately.
3. **Recording** runs at 16 kHz mono. The model loads while you are still speaking.
4. **GigaAM-v4** splits the recording at pauses, computes mel features, runs the encoder and a greedy RNN-T decoder.
5. **Cleanup** removes hesitations and repeats and fixes punctuation.
6. **Input** waits until all hotkey keys are released, asks UI Automation whether there is somewhere to type, and types the text via Unicode `SendInput`. Otherwise, or if typing fails, the text goes to the clipboard.

More (in Russian): [architecture](docs/architecture.md), [decision records](docs/adr/), [glossary](CONTEXT.md).

<details>
<summary><b>Code layout</b></summary>

| Path | Purpose |
|---|---|
| `src/app/` | dispatcher window, events, timers, recording; `worker.rs` is the model thread |
| `src/hook/` | low-level keyboard and mouse hooks |
| `src/hotkey/` | pure gesture and capture logic, no Win32 |
| `src/asr/` | ONNX Runtime, mel features, chunking, GigaAM encoder and decoder |
| `src/cleanup.rs` | rule-based text cleanup |
| `src/inject/` | `SendInput` and clipboard |
| `src/audio/` | microphone via `cpal` |
| `src/ignore/` | key-press ignore rules, until-reboot flag and program catalog |
| `src/tray/`, `src/overlay/`, `src/theme/`, `src/icons/` | custom drawing of the menu, app picker, indicator and icon |
| `src/config.rs` | `settings.json` format |
| `src/autostart/` | the `Run` registry key |
| `tests/` | gesture, cleanup, config, end-to-end recognition, windows and pictures |

</details>

## Development

```powershell
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

- `tests/transcribe.rs` needs `dist\model` and `dist\onnxruntime.dll`, so run `setup.ps1` first.
- `cargo test --test screens` refreshes the pictures in `tests/screens/`.
- `cargo test --test windows` drives only its own windows; no other windows or synthetic input are touched.
- The icon, menu and indicator are drawn in code, without resource files. Colors live only in `src/theme`.

## Privacy

- The app has no network code: no telemetry, no downloads, no cloud recognition.
- Audio and text stay on your computer.
- `setup.ps1` is the only place that goes online: it downloads the model from Hugging Face and ONNX Runtime from GitHub. Files are checked by expected size; SHA-256 is not verified yet.
- `settings.json` and the model sit next to the exe and are not sent anywhere.

## Limitations

- **Mixed speech.** English words inside a Russian phrase may come out in Cyrillic or with mistakes.
- **Elevated windows.** Without administrator rights the app cannot see the hotkey there or type into them, so the text goes to the clipboard.
- **Lost key release.** After UAC or locking the screen (`Win+L`) the hook may swallow input for up to 10 seconds.
- **Long second dictation.** If a second recording lasts more than 30 seconds, the text of the first one may go to the clipboard.
- **Removed hook.** If Windows removes the hook on timeout, or the screen locks during recording, the key may stay silent until the app is restarted.
- **Left, right or middle button and typing keys.** As a hotkey they start recording after a short hold, otherwise the app would eat normal clicks, dragging and typing. Side mouse buttons start at once.
- **Unsigned exe.** SmartScreen may warn on the first run.

# Android

The same dictation on a phone: put the cursor in a field of any app and a rounded-square button appears next to it. Hold it and speak (volume bars run on the button), release — a circle spins, then a checkmark appears; tap it and the text lands at the cursor. Recognition runs on the phone, offline (the app has no network permission), with the same GigaAM-v4 model. The Android app has its own version numbers.

## What it looks like

| Settings | Button over a field | Recording | Ready to insert |
|:---:|:---:|:---:|:---:|
| <img src="docs/assets/android-settings-en.png" alt="Voice Bridge settings screen" width="190"> | <img src="docs/assets/android-button-idle.png" alt="Dictation button over a text field" width="190"> | <img src="docs/assets/android-button-recording.png" alt="Recording: volume bars and waves" width="190"> | <img src="docs/assets/android-button-confirm-en.png" alt="Recognized text and checkmark" width="190"> |
| Two permission steps, insert mode, language, memory and vibration | Microphone on the button when a field is focused | Orange frame, volume bars and waves around the button | Text recognized: tap the checkmark to insert |

## Install

1. Download `voice-bridge-android-1.0.3.apk` from the [Android release page](https://github.com/ddyakovlev1/voice-bridge/releases/tag/android-v1.0.3) and open the file on the phone. Android 8 or newer, 64-bit phone. If the system asks, allow installing from that source.
2. Open Voice Bridge. The screen shows two steps:
   - **Microphone** — tap "Turn on" and allow audio recording.
   - **Accessibility service** — tap "Turn on", pick "Voice Bridge" in the list and switch it on. This is how the button is drawn over other apps and the text is inserted into fields. On Android 13 and newer, if the switch is grey: Settings → Apps → Voice Bridge → ⋮ menu → "Allow restricted settings", then try again.
3. Put the cursor in a field (the "Try it" field on the settings screen works too) and the button appears. Drag it anywhere; it remembers the place.

## Using and settings

- **Recording starts on touch.** Recording starts the instant you touch the button, and waves spread around it in time with your voice; if you start dragging right away, the button simply moves. Moving your finger far from the button while recording cancels it.
- **Checkmark or direct.** By default a checkmark appears after recognition: tap it to insert; without a tap it resets after 10 seconds or when you leave the field. In settings you can switch to "Direct" to insert right away. On the checkmark a tap inserts and holding for 300 ms starts a new recording.
- **Offline.** The app has no network permission; the GigaAM-v4 model ships inside the APK and runs on the phone.
- **Settings:** insert mode (with a checkmark by default, or direct), interface language, unloading the model from memory after 10 idle minutes, vibration on press (off by default: a firm "click" on touch and a light "tick" on release).
- **Password fields and clipboard.** There is no button in password fields. If a field refuses the insert, the text is copied to the clipboard.

## Building the APK

To build the APK yourself: `powershell -ExecutionPolicy Bypass -File build-android.ps1` (after `setup.ps1`); the result is `dist\voice-bridge.apk`. The Android sources live in `android/`, with JVM tests there too: `cd android; .\gradlew.bat test`.

---

## License

The code is released under the [MIT](LICENSE) license.

The [GigaAM-v4](https://github.com/salute-developers/GigaAM) model is by SberDevices / Salute Developers, MIT. ONNX conversion: [istupakov/gigaam-v4-onnx](https://huggingface.co/istupakov/gigaam-v4-onnx). [ONNX Runtime](https://github.com/microsoft/onnxruntime) by Microsoft, MIT. Icons: [Lucide](https://lucide.dev), ISC. Design: Apricot · Black Oranje.

---

<p align="center">
  <sub>Made for myself and for those who don't want to send their voice to the cloud.</sub>
</p>

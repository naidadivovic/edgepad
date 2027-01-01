# EdgePad

EdgePad turns the edges of your laptop touchpad into quick controls for volume, screen brightness, window switching, and media seeking.

## Features

Slide a single finger along the edges of your touchpad:

| Edge | Action |
| :--- | :--- |
| **Right edge** | Volume up / down |
| **Left edge** | Screen brightness up / down |
| **Top edge** | Switch windows (`Alt + Tab` / `Shift + Alt + Tab`) |
| **Bottom edge** | Seek / arrow keys (`Left` / `Right`) |

---

## Download & Installation

Prebuilt binaries for **Windows**, **macOS**, and **Linux** are available on the [Releases](https://github.com/naidadivovic/edgepad/releases) page.

| Platform | File |
| :--- | :--- |
| **Windows (64-bit)** | `edgepad-windows-x86_64.exe` |
| **macOS (Apple Silicon — M1/M2/M3/M4)** | `edgepad-macos-arm64` |
| **macOS (Intel)** | `edgepad-macos-x86_64` |
| **Linux (64-bit)** | `edgepad-linux-x86_64` |

### Windows
1. Download `edgepad-windows-x86_64.exe` from the latest Release.
2. Double-click the file to run it. A terminal window will stay open while EdgePad is running (press `Ctrl+C` or close the window to exit).
3. Requires a **Windows Precision Touchpad**.

### macOS
1. Download the binary for your Mac (`arm64` for Apple Silicon, `x86_64` for Intel).
2. Open Terminal in the folder where the file was downloaded and make it executable:
   ```bash
   chmod +x edgepad-macos-arm64
   ./edgepad-macos-arm64
   ```
   *(Replace `arm64` with `x86_64` on Intel Macs.)*
3. Grant **Accessibility** permissions when prompted (**System Settings → Privacy & Security → Accessibility**).

### Linux
1. Download `edgepad-linux-x86_64`.
2. Make it executable and run it:
   ```bash
   chmod +x edgepad-linux-x86_64
   ./edgepad-linux-x86_64
   ```
3. If you get a permission error accessing `/dev/input/*`, add your user to the `input` group and log out/back in:
   ```bash
   sudo usermod -aG input $USER
   ```

---

## Security Warnings & Troubleshooting

Because EdgePad is an open-source project built without paid code-signing certificates, your operating system or browser may show a warning when downloading or running it.

### Windows SmartScreen ("Windows protected your PC")
1. Click **More info** on the warning popup.
2. Click **Run anyway**.

### Browser & Antivirus Warnings
* Chrome, Edge, or Windows Defender may flag new, unsigned `.exe` files as *"uncommon"* or *"not commonly downloaded"*.
* You can always inspect the source code in this repository or [build it from source](#build-from-source) yourself.

### macOS Gatekeeper ("cannot be opened because the developer cannot be verified")
Run this command in Terminal before launching EdgePad:
```bash
xattr -d com.apple.quarantine ./edgepad-macos-arm64
```
*(Or right-click the file → **Open** → **Open**.)*

### Windows Brightness Control Not Working
* Brightness control uses **WMI (`WmiMonitorBrightnessMethods`)** via PowerShell.
* It works on built-in laptop displays. External desktop monitors usually do not support WMI brightness control.

---

## Build from Source

If you prefer to compile EdgePad yourself, install [Rust](https://rustup.rs/) and run:

```bash
git clone https://github.com/naidadivovic/edgepad.git
cd edgepad
cargo build --release
```

The compiled binary will be located at `target/release/edgepad` (or `edgepad.exe` on Windows).

---

## License

This project is licensed under the [MIT License](LICENSE).
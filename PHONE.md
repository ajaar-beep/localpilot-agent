# Offline PCs: download on the phone, move by USB

Download with the phone browser. Each file is a single link.

## Windows 10

| Need | Link | Size |
|---|---|---|
| **1. App** | https://github.com/ajaar-beep/localpilot-agent/releases/download/v0.16.1/LocalPilot-windows-x64.zip | 85 MB |
| **2. Training kit** (Python, libraries, base model, VC++ runtime) | https://github.com/ajaar-beep/localpilot-agent/releases/download/v0.16.1/LocalPilot-train-windows.zip | 360 MB |
| 3. Source (for development) | https://github.com/ajaar-beep/localpilot-agent/releases/download/v0.16.1/LocalPilot-source-offline.zip | 61 MB |
| 3. Rust | https://static.rust-lang.org/dist/rust-1.100.1-x86_64-pc-windows-gnu.msi | 383 MB |
| 3. C compiler | https://github.com/skeeto/w64devkit/releases/download/v2.12.1/w64devkit-x64-2.12.1.7z.exe | 70 MB |

## secureblue (Linux)

| Need | Link | Size |
|---|---|---|
| **1. App** (download again if you got it before this file: fixed) | https://github.com/ajaar-beep/localpilot-agent/releases/download/v0.16.1/LocalPilot-linux-x64.tar.gz | 57 MB |
| **2. Training kit** | https://github.com/ajaar-beep/localpilot-agent/releases/download/v0.16.1/LocalPilot-train-linux.tar | 634 MB |
| 3. Build kit (Rust, compiler, source) | https://github.com/ajaar-beep/localpilot-agent/releases/download/v0.16.1/LocalPilot-build-linux.tar | 369 MB |

## Optional spare picker models

- 37 MB: https://huggingface.co/CompendiumLabs/bge-small-en-v1.5-gguf/resolve/main/bge-small-en-v1.5-q8_0.gguf
- 639 MB: https://huggingface.co/Qwen/Qwen3-Embedding-0.6B-GGUF/resolve/main/Qwen3-Embedding-0.6B-Q8_0.gguf

Checksums (`SHA256-*.txt`) are on https://github.com/ajaar-beep/localpilot-agent/releases/tag/v0.16.1 . Check with `sha256sum <file>` (Linux) or `certutil -hashfile <file> SHA256` (Windows).

## Move the files

USB cable; on the phone choose **File transfer**. Copy the files onto the PC before using them. If secureblue does not see the phone, USBGuard may be blocking it: `usbguard list-devices`, then `usbguard allow-device <number>`.

You also need a chat model (`.gguf`) already on the PC.

## Windows

1. App: unzip to `C:\LocalPilot`, put your model in `models\`, run `.\localpilot.exe --selftest`.
2. Training: unzip the kit to `C:\kit\train`. Install `python-3.13.17-amd64.exe`, then `vc_redist.x64.exe` (both inside). In `cmd`:

```bat
C:\kit\train\run-train.cmd C:\LocalPilot\localpilot-data\train
```

3. Building: `OFFLINE.md` section 2.

## secureblue

```bash
mkdir -p ~/LocalPilot ~/kit/train ~/kit/build
tar xzf LocalPilot-linux-x64.tar.gz -C ~/LocalPilot
cd ~/LocalPilot && ./localpilot --selftest      # model goes in ~/LocalPilot/models
```

```bash
tar xf LocalPilot-train-linux.tar -C ~/kit/train
bash ~/kit/train/run-train.sh ~/LocalPilot/localpilot-data/train
```

```bash
tar xf LocalPilot-build-linux.tar -C ~/kit/build
bash ~/kit/build/build.sh     # result: ~/kit/build/source/target/release/localpilot
```

The folder given to `run-train` holds your own examples; leave it out if you have none. The result is `tuned-picker.gguf`: compare it before using it (`MODELS.md` section 1). In our test, fine-tuning was worse on the risk check.

Both training kits also hold the guides and `localpilot-repo.bundle`, the whole repository with every branch (`git clone localpilot-repo.bundle`).

## What was tested

- Linux app and both Linux kits: in Fedora containers with no network (app: Fedora 44 and 45).
- Windows training kit: on GitHub's Windows machine with package downloads blocked.
- **Not tested:** your PCs, secureblue's hardening, CPUs older than the test machines.

# Building from source

Potluck is built with Tauri 2: a Rust core and a plain HTML, CSS and JavaScript window.

## What you need

Rust (stable), Node 20 or later, CMake and a C/C++ compiler.

```
git clone https://github.com/tools-plus/potluck
cd potluck
npm install
npm run dev      # run the app from source
npm run build    # installers in src-tauri/target/release/bundle
```

## Windows

Also install the Visual Studio Build Tools with the C++ workload, and LLVM:

```
winget install LLVM.LLVM
```

Whisper runs on the processor on Windows by default. For an NVIDIA graphics card, add `features = ["cuda"]` to the non-macOS `whisper-rs` line in `src-tauri/Cargo.toml` and build with the CUDA toolkit installed.

## Tests

```
cd src-tauri
cargo test
```

## Layout

| Path | Contents |
| --- | --- |
| `src-tauri/src/` | Recording, transcription, speaker separation, notes, import and export (Rust) |
| `ui/` | The app window: plain HTML, CSS and JavaScript |
| `scripts/` | Build helpers: the licence notices, the update index and these documentation pages |
| `design/` | Icon sources |
| `docs/` | This site, the logo, screenshots and release notes |

Audio capture uses a Core Audio tap on macOS and WASAPI loopback on Windows. Transcription uses [whisper.cpp](https://github.com/ggml-org/whisper.cpp), ONNX Runtime for Parakeet, and [tinyasr](https://github.com/dkaraush/tinyasr).

## Contributing

Read [CONTRIBUTING.md](https://github.com/tools-plus/potluck/blob/main/CONTRIBUTING.md) first: pull requests need signed commits and an accepted [contributor agreement](https://github.com/tools-plus/potluck/blob/main/CLA.md). To report a security problem, read [SECURITY.md](https://github.com/tools-plus/potluck/blob/main/SECURITY.md).

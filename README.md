# Kangaroo

## Build from source

Install full Xcode and Rust via `rustup`. The repository pins the Rust toolchain in
[`rust-toolchain.toml`](rust-toolchain.toml). The app targets macOS 14 or later.

From the repository root, run:

```sh
make build
```

If Xcode is installed outside `/Applications/Xcode.app`, pass its developer directory:

```sh
make build DEVELOPER_DIR="/path/to/Xcode.app/Contents/Developer"
```

The build packages the SwiftUI app and its Rust helper in `target/debug/Kangaroo.app`.

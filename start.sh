#!/usr/bin/env sh
# Build and run the game (Linux / macOS).
cd "$(dirname "$0")" || exit 1

if ! command -v cargo >/dev/null 2>&1; then
    [ -x "$HOME/.cargo/bin/cargo" ] || {
        echo "Rust is not installed. Installing it with rustup..."
        curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y || exit 1
    }
    PATH="$HOME/.cargo/bin:$PATH"
fi

echo "Building and starting the game. The first build takes a few minutes..."
# On Linux, macroquad needs the ALSA, X11 and OpenGL dev packages, e.g. on Debian/Ubuntu:
#   sudo apt install libasound2-dev libx11-dev libxi-dev libgl1-mesa-dev
cargo run --release

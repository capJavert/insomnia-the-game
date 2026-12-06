# Native Insomnia

The Rust workspace contains the game and the original Vita feasibility spike.

Vita and macOS builds have been validated, including a complete Vita
playthrough. Linux and Windows are intended desktop targets with the setup
below, but have not been built or tested.

## Prerequisites

- Rust installs the pinned nightly and rust-src from rust-toolchain.toml.
- Desktop builds need SDL2, SDL2_image, SDL2_mixer (with MP3), SDL2_ttf, and pkg-config.
  Set PKG_CONFIG_PATH in your local shell to your SDL installation's lib/pkgconfig directory.
- Vita builds need VitaSDK on PATH, VITASDK pointing to its installation, and cargo-vita 0.2.2.

## Desktop setup

On macOS, install SDL2 and its image, mixer and TTF libraries, plus pkg-config.
Point PKG_CONFIG_PATH at their pkg-config files if they are outside the default
search path.

For a custom SDL installation, set this once in the terminal before using Cargo
(replace the example prefix with your installation):

~~~sh
export PKG_CONFIG_PATH="/path/to/sdl/install/lib/pkgconfig${PKG_CONFIG_PATH:+:$PKG_CONFIG_PATH}"
~~~

Add the export to ~/.zshrc to persist it for new zsh terminals. This is a local
machine setting; keep it out of the repository. cargo-vita configures its own
Vita SDK library lookup and does not need this desktop setting.

On Debian/Ubuntu Linux (untested):

~~~sh
sudo apt install build-essential pkg-config libsdl2-dev libsdl2-image-dev libsdl2-mixer-dev libsdl2-ttf-dev
~~~

On Windows (untested), use the [MSYS2 UCRT64 shell](https://www.msys2.org/)
and Rust's GNU toolchain. Install the matching SDL2 libraries and compiler:

~~~sh
pacman -S --needed mingw-w64-ucrt-x86_64-gcc mingw-w64-ucrt-x86_64-pkgconf mingw-w64-ucrt-x86_64-SDL2 mingw-w64-ucrt-x86_64-SDL2_image mingw-w64-ucrt-x86_64-SDL2_mixer mingw-w64-ucrt-x86_64-SDL2_ttf
rustup toolchain install nightly-2026-12-05-x86_64-pc-windows-gnu --profile minimal --component rust-src
export RUSTUP_TOOLCHAIN=nightly-2026-12-05-x86_64-pc-windows-gnu
export CARGO_BUILD_RUSTC_WRAPPER=scripts/rustc-wrapper.cmd
~~~

Run the Cargo commands below from that shell, with rustup on PATH. Keep
/ucrt64/bin on PATH when running so SDL2 and its codec DLLs can be loaded.
Run desktop builds from the checkout; standalone desktop application packaging
is not provided.

## Commands

Run these commands from native/.

~~~sh
cargo run --locked --offline -p insomnia --features dev
cargo test --locked --offline --workspace --all-features
cargo run --release --locked --offline -p insomnia --features dev
cargo vita build vpk -- --release --locked --offline -p insomnia --features dev
~~~

Omit --offline for the initial dependency download. Omit --features dev for a
release without the Triangle/F3 performance overlay. The game package is
target/armv7-sony-vita-newlibeabihf/release/insomnia.vpk.

Install the VPK over the existing Insomnia application through VitaShell.
For USB transfer, copy it to a folder such as VPK/ on the mounted Vita, safely
eject the volume, leave USB mode, then select the package in VitaShell to install.

## Development checks

--scene main --level N starts a level directly. --input left,right,up injects
one update of each action after loading. --shot SECONDS writes a PNG to stdout.

Pass game arguments after Cargo's -- separator, for example:

~~~sh
cargo run --locked --offline -p insomnia --features dev -- --scene main --level 1
cargo run --locked --offline -p insomnia --features dev -- --scene menu --input confirm,confirm
~~~

Screenshot output is intended for Unix desktops. After changing compiler path
remapping, run cargo clean before rebuilding.

The font and p2 notices under assets/ apply to those third-party components.

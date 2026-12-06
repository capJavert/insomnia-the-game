# Native Insomnia

The Rust workspace contains the game and the original Vita feasibility spike.

Vita and macOS builds have been validated. Linux and Windows are intended
desktop targets with the setup below, but have not been built or tested.

## Prerequisites

- Rust installs the pinned nightly and rust-src from rust-toolchain.toml.
- Desktop builds need SDL2, SDL2_image, SDL2_mixer (with MP3), SDL2_ttf, and pkg-config.
  Set PKG_CONFIG_PATH in your local shell to your SDL installation's lib/pkgconfig directory.
- Vita builds need VitaSDK on PATH, VITASDK pointing to its installation, and cargo-vita 0.2.2.

Dependencies are pinned and Cargo.lock is committed. Cargo enforces a 14-day
publication cooldown when resolving new versions.

## Desktop setup

On macOS, install SDL2 and its image, mixer and TTF libraries, plus pkg-config.
Point PKG_CONFIG_PATH at their pkg-config files if they are outside the default
search path.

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

Run the Cargo commands below from that shell, with rustup on PATH. The Windows
wrapper replaces the Unix wrapper configured in .cargo/config.toml. Keep
/ucrt64/bin on PATH when running so SDL2 and its codec DLLs can be loaded.
Desktop commands run from the checkout and use staged assets under target/;
standalone desktop application packaging is not provided.

## Commands

Run these commands from native/.

~~~sh
cargo run --locked --offline -p insomnia --features dev
cargo test --locked --offline --workspace --all-features
cargo vita build vpk -- --release --locked --offline -p insomnia --features dev
~~~

Omit --offline for the initial dependency download. Omit --features dev for a
release without the Triangle/F3 performance overlay. The game package is
target/armv7-sony-vita-newlibeabihf/release/insomnia.vpk.

--scene main --level N starts a level directly. --input left,right,up injects
one update of each action after loading. --shot SECONDS writes a PNG to stdout.

The compiler wrapper remaps checkout, Cargo, Rustup and home paths in generated
binaries. After changing remapping, use cargo clean before rebuilding existing
artifacts so dependencies and the Vita standard library are rebuilt too.

The font and p2 notices under assets/ apply to those third-party components.

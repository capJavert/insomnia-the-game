# Native Insomnia

The Rust workspace contains the game and the original Vita feasibility spike.

## Prerequisites

- Rust installs the pinned nightly and rust-src from rust-toolchain.toml.
- Desktop builds need SDL2, SDL2_image, SDL2_mixer (with MP3), SDL2_ttf, and pkg-config.
  Set PKG_CONFIG_PATH in your local shell to your SDL installation's lib/pkgconfig directory.
- Vita builds need VitaSDK on PATH, VITASDK pointing to its installation, and cargo-vita 0.2.2.

Dependencies are pinned and Cargo.lock is committed. Cargo enforces a 14-day
publication cooldown when resolving new versions.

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

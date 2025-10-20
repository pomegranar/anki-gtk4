# Anki®

[![Build status](https://badge.buildkite.com/c9edf020a4aec976f9835e54751cc5409d843adbb66d043bd3.svg?branch=main)](https://buildkite.com/ankitects/anki-ci)

This repo contains the source code for the computer version of
[Anki](https://apps.ankiweb.net).

# About

Anki is a spaced repetition program. Please see the [website](https://apps.ankiweb.net) to learn more.

# Getting Started

### Anki Betas

If you'd like to try development builds of Anki but don't feel comfortable
building the code, please see [Anki betas](https://betas.ankiweb.net/)

### Developing

For more information on building and developing, please see [Development](./docs/development.md).

## GTK4 Desktop Client

This fork includes a native GTK4 interface that follows GNOME's Human Interface Guidelines while keeping Anki's learning flow intact. The application lives in [`gtk/app`](./gtk/app) and is implemented entirely in Rust on top of the `gtk4` and `libadwaita` crates. The UI exposes deck browsing, reviews with native answer buttons, note search, quick note creation, statistics and sync state awareness in a layout optimised for GNOME desktops.

### Running locally

```
cargo run -p anki-gtk4-app
```

On first launch choose an existing `collection.anki2` file to load your decks. The application stores no additional configuration files and works with your existing profile data.

### Packaging

The crate ships metadata for both Debian/Ubuntu (`cargo-deb`) and RPM based (`cargo-generate-rpm`) packaging. After producing an optimised build you can create installable packages with:

```
cargo build -p anki-gtk4-app --release
cargo deb    -p anki-gtk4-app
cargo generate-rpm -p anki-gtk4-app
```

The resulting `.deb` or `.rpm` files place the `anki-gtk4` binary in `/usr/bin`, install a desktop entry at `/usr/share/applications/net.anki.AnkiGtk4.desktop`, and add a scalable icon under `/usr/share/icons/hicolor/scalable/apps/` so the application integrates with the GNOME shell launcher out of the box.

### Contributing

Want to contribute to Anki? Check out the [Contribution Guidelines](./docs/contributing.md).

### Anki Contributors

[CONTRIBUTORS](./CONTRIBUTORS)

# License

Anki's license: [LICENSE](./LICENSE)

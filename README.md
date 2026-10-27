# kopuz-gpui

A [GPUI](https://gpui.rs) frontend for the [Kopuz](https://github.com/Kopuz-org/kopuz)
music daemon, built with [gpui-kit](https://github.com/longbridge/gpui-kit).

Kopuz is split into a daemon that owns the library, the media sources and
playback, and a frontend that talks to it over a socket. This is a second
frontend for that daemon, native rather than webview-based.

## Installing

Each [release](https://github.com/Kopuz-org/kopuz-gpui/releases) carries an
AppImage for x86_64 and aarch64 Linux with the daemon inside it. Download it,
make it executable and open it; the daemon it brings starts with the window
unless one is already running.

## Running

Start a daemon, then the app:

```sh
kopuzd --socket $XDG_RUNTIME_DIR/kopuzd.sock
nix develop --command cargo run
```

The app finds the daemon at the standard socket path. `KOPUZ_SOCKET` points it
at another one, and `KOPUZ_DAEMON_ADDR=host:port` attaches to a daemon started
with `--listen`.

## Status

Early. The daemon seam, the shared models and the window shell work; the pages
are being ported against `docs/PARITY.md`.

## License

EUPL-1.2, as Kopuz is.

# kopuz

A [GPUI](https://gpui.rs) frontend for the [Kopuz](https://github.com/Kopuz-org/kopuz)
music daemon, built with [gpui-kit](https://github.com/longbridge/gpui-kit).

Kopuz is split into a daemon that owns the library, the media sources and
playback, and a frontend that talks to it over a socket. This is a second
frontend for that daemon, native rather than webview-based.

## Running

This repo builds against a [kopuz](https://github.com/Kopuz-org/kopuz) checkout:
the daemon, the crates that make up its contract, the dev shell and the version
all come from there. With kopuz checked out beside this repo (or `KOPUZ_DIR`
naming it), `just run` builds both and starts them together. Inside kopuz, where
this repo is the `apps/kopuz` submodule, it is `just gpui run` from kopuz's root.

`just use-kopuz <dir>` points the build at another kopuz checkout, and
`scripts/use-kopuz.sh --clear` back at kopuz master. By hand, start a daemon,
then the app:

```sh
kopuzd --socket $XDG_RUNTIME_DIR/kopuzd.sock
nix develop ../kopuz --command cargo run -p kopuz
```

Releases are cut from kopuz, which ships this app with the daemon it is built
against.

The app finds the daemon at the standard socket path. `KOPUZ_SOCKET` points it
at another one, and `KOPUZ_DAEMON_ADDR=host:port` attaches to a daemon started
with `--listen`.

## Status

Early. The daemon seam, the shared models and the window shell work; the pages
are being ported against `docs/PARITY.md`.

## License

EUPL-1.2, as Kopuz is.

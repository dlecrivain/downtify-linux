# Contributing

Bug reports, ideas and pull requests are welcome.

## Where to report what

| Problem with | Report it to |
|---|---|
| The Linux app | [This repository](https://github.com/dlecrivain/downtify-linux/issues) |
| The Windows app, or a feature both share | [mrcool5556/downtify-windows](https://github.com/mrcool5556/downtify-windows/issues) |
| The server or its web page | [henriquesebastiao/downtify](https://github.com/henriquesebastiao/downtify/issues) |

Never include a server address, a pairing code or a password in a report.

## Pull requests

1. For a large change, open an issue first so we can agree on it.
2. Keep one topic per pull request, and start from `main`.
3. Keep the code shared with the Windows version working: put what is specific to Linux behind `isLinux` in `src/platform.ts`, or `cfg(windows)` / `cfg(not(windows))` in Rust. This makes it possible to keep taking new versions from the original project.
4. Run the tests:

   ```bash
   pnpm install --frozen-lockfile
   pnpm build
   node --test tests/*.test.mjs
   cd src-tauri && cargo test --locked
   ```

GitHub then runs the same tests, builds the package, installs it and starts the app. The package is attached to the run, so the change can be tried before it is merged.

By contributing, you agree that your work is published under the [AGPL-3.0](LICENSE), like the rest of the project.

## Publishing a version (maintainer)

The Linux version has its own numbers: `0.6.8`, then `0.6.9`. The first ones were the version of the original app plus a Linux number, up to `0.6.7-9`. Every new number must sort above the last one (`dpkg --compare-versions`), or the app does not offer it.

1. Set `version` in `src-tauri/tauri.linux.conf.json` and commit it to `main`.
2. Create the tag; its message becomes the release notes:

   ```bash
   git tag -a v0.6.8 -m "What changed"
   git push origin v0.6.8
   ```

GitHub builds the packages, publishes the Debian one in [Releases](https://github.com/dlecrivain/downtify-linux/releases) and sends the snap to the `edge` channel of the Snap Store. If the tests fail, nothing is published. To send only the snap again, use a tag like `snap-0.6.8-r2`. Once the snap has been tried, `snapcraft release downtify-desktop <revision> stable` makes it public.

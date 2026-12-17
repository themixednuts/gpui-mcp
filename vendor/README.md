# Vendored dependencies

This directory holds patched copies of GPUI. The patches add what the bridge
needs to observe and drive a running app. Each can be dropped once upstream
GPUI ships an equivalent.

| Directory | What it is | Used by |
| --- | --- | --- |
| `gpui/` | GPUI 0.2.2 from Zed commit `27bbbc1cc480a7500cec122f120e796d1fb8500c` | The `zed` backend |
| `gpui_wgpu/` | GPUI's wgpu renderer from the same Zed commit, built against the wgpu 30 release | The `zed` backend on Linux, FreeBSD and the web |
| `gpui_macos/` | GPUI's macOS platform from the same Zed commit, drawing without its Metal display link when the link stops answering | The `zed` backend on macOS |
| `gpui_windows/` | GPUI's Windows platform from the same Zed commit, compiling its shaders at startup when the build can't run fxc and keeping its composition target topmost | The `zed` backend on Windows |
| `gpui-pre/` | The crates.io `gpui-pre` 0.3.9 release (Zed commit `93d745668805029476e6d7fbb19652116fed51de`), as used by GPUI Kit 0.8.0 | The `gpui-pre` backend |
| `gpui-ce/` | The crates.io `gpui-ce` 0.2.2 release, the community fork of GPUI | The `gpui-ce` backend |
| `patches/<crate>/<version>/` | The patches for each supported `gpui-pre` and `gpui-ce` version | `gpui-pre/`, `gpui-ce/` and downstream apps |

Each copy keeps its Apache-2.0 license in `LICENSE-APACHE`.

## `gpui/`

The changes are listed in [`gpui/PATCHES.md`](gpui/PATCHES.md). They were
rebased onto Zed `main` on 2026-11-12 and were still unmerged upstream that
day. The Zed crates the `zed` backend builds against (`gpui_platform` and the
rest) come from the same commit.

## `gpui_wgpu/`

Zed's renderer takes wgpu from a gfx-rs commit after 30.0.1, so an app on the
wgpu 30 release would link two wgpus. This copy builds against the release;
[`gpui_wgpu/PATCHES.md`](gpui_wgpu/PATCHES.md) lists the two API differences
and the two wgpu fixes it goes without.

## `gpui_macos/`

Zed draws a macOS window only when its `CAMetalDisplayLink` calls back. On
GitHub's macOS runners the link sometimes stopped calling back, so the window
stopped drawing. When a wake goes unanswered, this copy draws the frame
without the link and attaches a new one;
[`gpui_macos/PATCHES.md`](gpui_macos/PATCHES.md) has the evidence.

## `gpui_windows/`

Zed's build script decides how to get shader bytecode from its own `cfg`s,
which describe the host, so a Windows app built from Linux shipped no shaders
and failed to create its renderer. This copy decides from the target. A build
that can't run fxc embeds the HLSL and compiles it at startup with
d3dcompiler_47. It also keeps GPUI on the window's topmost composition target,
as before Zed moved it, so an app can draw its own visual beneath GPUI.
[`gpui_windows/PATCHES.md`](gpui_windows/PATCHES.md) has the details.

## `gpui-pre/` and `gpui-ce/`

Both carry the same changes as `gpui/`, so all three backends behave the same
way. This includes the parts GPUI Kit depends on:

- Accessibility elements from other crates are observed.
- Clicks and other interactions are still detected through wrapper elements.
- Focusing a Kit input focuses the editor inside it.

The Kit demo's tests cover control states, focus, Unicode text replacement and
redaction.

Each copy is the published crate with three changes: the patches are applied,
source files use LF line endings, and the published `Cargo.lock` is removed.

### Supported versions

| Crate | Versions | Vendored here |
| --- | --- | --- |
| `gpui-pre` | 0.3.5, 0.3.6, 0.3.7, 0.3.8, 0.3.9 | 0.3.9 |
| `gpui-ce` | 0.2.2 | 0.2.2 |

Each version has its own folder in `patches/<crate>/<version>/` with three
patches, applied in this order:

1. `automation.patch`: everything the bridge needs.
2. `font-fallback.patch`: keeps the requested weight and style when a font
   falls back to another family. The bridge doesn't need it, so it can be
   skipped.
3. `grid.patch`: CSS grid track lists. Upstream GPUI only offers
   `grid_cols(n)` / `grid_rows(n)`, which always mean
   `repeat(n, minmax(0, 1fr))`, although taffy implements full CSS grid. This
   adds `GridTrack`, `GridTrackSize`, `GridTrackBreadth`, `GridRepetition` and
   `GridAutoFlow`, and the `Styled` builders `grid_template_columns`,
   `grid_template_rows`, `grid_auto_columns`, `grid_auto_rows`,
   `grid_auto_flow`, `grid_column` and `grid_row`. `gpui-mcp-html` needs it to
   render `grid-template-*`; the bridge doesn't, so it can be skipped. The Zed
   tree in `gpui/` carries the same change (see
   [`gpui/PATCHES.md`](gpui/PATCHES.md)).

The patches differ slightly between versions because the GPUI code they
change differs:

- `gpui-pre` 0.3.5, 0.3.6 and `gpui-ce` don't have the `is_enabled()` helper.
- In `gpui-pre` 0.3.5 and `gpui-ce`, the view-caching code hasn't been split
  into helper functions yet.
- `gpui-ce` has no touch gestures, so it has no touch changes, and it shows
  tooltips from a different spot in `div.rs`.

`gpui-pre.json` and `gpui-ce.json` list each version with its download
checksum, and say which version is vendored here. For `gpui-pre`, they also
record the Zed commit the release was cut from.

### Commands

Run these from a checkout of this repository. They only need Rust: `xtask` is
a small tool in this workspace that downloads the crate and applies the
patches itself. `--crate` defaults to `gpui-pre`, and `cargo xtask --help`
lists every option.

```console
# Check that a vendored copy matches the published crate plus the patches
cargo xtask vendor --crate gpui-pre --check
cargo xtask vendor --crate gpui-ce --check

# Rebuild a vendored copy from the published crate
cargo xtask vendor --crate gpui-ce

# Write a patched copy of any supported version somewhere else
cargo xtask vendor --crate gpui-pre --version 0.3.5 --output <dir>
cargo xtask vendor --crate gpui-pre --version 0.3.5 --output <dir> --without font-fallback
cargo xtask vendor --crate gpui-pre --version 0.3.5 --output <dir> --without font-fallback --without grid
```

The script verifies the download's checksum and changes nothing if a patch
fails to apply. It refuses to run if a crate's version requirement in the
workspace `Cargo.toml` doesn't match its `.json` file.

### What CI checks

- Both vendored copies match the published crate plus their patches.
- The bridge builds, passes its tests and passes Clippy on every OS against
  both vendored copies.
- On Linux it does the same against patched `gpui-pre` 0.3.5 to 0.3.8,
  against `gpui-pre` 0.3.9 and `gpui-ce` 0.2.2 without the font patch, and
  against `gpui-pre` 0.3.9 without the grid patch.
- `gpui-mcp-html` builds, passes its tests and passes Clippy against the
  vendored `gpui-pre` as well as the Zed tree.
- The Kit demo builds and passes its tests.
- The bridge builds and passes its tests on Rust 1.95, the oldest version it
  supports, on Linux. Zed's `gpui_macos` at the vendored commit calls
  `Option::map_or_default`, so the `zed` backend on macOS needs a newer Rust;
  the workspace builds with 1.98.1, the toolchain Zed pins.
- Fresh apps that install the bridge from the pushed Git commit build, one for
  GPUI Kit and one for `gpui-ce`. In each, the app's GPUI crates and the bridge
  must share a single patched GPUI.

To run that last check yourself against a pushed commit:

```console
cargo xtask check-consumer --backend gpui-kit --repository https://github.com/themixednuts/gpui-mcp --rev <full-commit-sha> --target-dir target
cargo xtask check-consumer --backend gpui-ce --repository https://github.com/themixednuts/gpui-mcp --rev <full-commit-sha> --target-dir target
```

The Kit demo is a separate workspace. Cargo would otherwise turn on both the
`zed` and `gpui-pre` features of the bridge at once, which is not allowed. For
the same reason, `--all-features` on the main workspace fails on purpose.

### Adding a new version

When GPUI Kit or `gpui-ce` moves to a new version:

1. Add the version to `<crate>.json` and make it the `vendored` one.
2. Copy the newest folder in `patches/<crate>/` to the new version and fix
   any patches that no longer apply.
3. Update the crate's version requirement in the workspace `Cargo.toml`. For
   `gpui-pre`, also update the Kit demo's pin.
4. Add the previous version to the `patch-series` job in
   `.github/workflows/ci.yml`.
5. Run `cargo xtask vendor --crate <crate>` and update the
   lockfiles.
6. Run the bridge's checks for that backend, for example:

   ```console
   cargo check -p gpui-mcp --no-default-features --features gpui-ce --locked
   cargo test -p gpui-mcp --no-default-features --features gpui-ce,test-support --locked
   ```

   For `gpui-pre`, also run
   `cargo test --manifest-path examples/gpui-kit/Cargo.toml --locked`.

To drop an old version, delete its folder, remove it from `<crate>.json` and
the CI job, and update the version requirement in `Cargo.toml`.

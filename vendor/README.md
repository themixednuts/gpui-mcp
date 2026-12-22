# Vendored dependencies

This directory holds patched copies of GPUI. The patches add what the bridge
needs to observe and drive a running app. Each can be dropped once upstream
GPUI ships an equivalent.

| Directory | What it is | Used by |
| --- | --- | --- |
| `gpui/` | The crates.io `gpui` 0.3.0 release from [zed-industries/gpui](https://github.com/zed-industries/gpui), as used by GPUI Kit 1.0 | The `zed` backend |
| `gpui_renderer_d3d11/` | The crates.io `gpui_renderer_d3d11` 0.3.0 release, GPUI's Windows renderer | The `zed` backend on Windows |
| `gpui-pre/` | The crates.io `gpui-pre` 0.3.9 release (Zed commit `93d745668805029476e6d7fbb19652116fed51de`), as used by GPUI Kit 0.8.0 | The `gpui-pre` backend |
| `gpui-ce/` | The crates.io `gpui-ce` 0.2.2 release, the community fork of GPUI | The `gpui-ce` backend |
| `patches/<crate>/<version>/` | The patches for each supported version | The copies above and downstream apps |

Each copy is the published crate with its patches applied, LF line endings in
its Rust sources, and no `Cargo.lock`. `cargo xtask vendor` writes and checks
all four the same way (see [Commands](#commands)). Each keeps its Apache-2.0
license in `LICENSE-APACHE`.

## `gpui/`

[`PATCHES.md`](PATCHES.md) lists the changes. The series is the same as for
`gpui-pre` and `gpui-ce`: `automation.patch`, `font-fallback.patch` and
`grid.patch` (see [Supported versions](#supported-versions)).

GPUI moved out of the Zed repository on 2026-12-09, and 0.3.0 was the first
release from its own repository. Its platform crates were split and renamed at
the same time (`gpui_macos` into `gpui_platform_macos` and
`gpui_platform_apple`, `gpui_windows` into `gpui_platform_windows` and
`gpui_renderer_d3d11`, `gpui_wgpu` into `gpui_renderer_wgpu`), and all of them
are published to crates.io, so the `zed` backend no longer needs a Git
dependency.

## `gpui_renderer_d3d11/`

Two patches, both small:

1. `topmost-composition.patch` creates GPUI's DirectComposition target with
   `CreateTargetForHwnd(hwnd, true)`, as Zed did until
   zed-industries/zed#66368 (2026-11-02) changed it to `false`. Windows allows
   one topmost and one non-topmost target per window
   ([`CreateTargetForHwnd`](https://learn.microsoft.com/en-us/windows/win32/api/dcomp/nf-dcomp-idcompositiondevice-createtargetforhwnd)).
   Upstream moved GPUI to the non-topmost one so child windows, such as a
   WebView2 hosted with wry's `build_as_child`, show above GPUI. A host that
   draws its own composition visual beneath GPUI's transparent window, such as
   a 3D viewport behind the UI, needs the non-topmost target itself; with
   upstream's choice its own `CreateTargetForHwnd(hwnd, false)` fails with
   `DCOMPOSITION_ERROR_WINDOW_ALREADY_COMPOSED` (`0x88980800`). The cost is
   upstream's bug again: a child window inside a GPUI window is covered by
   GPUI's content. Setting `GPUI_DISABLE_DIRECT_COMPOSITION=1` still shows
   child windows, but gives up transparent, blurred and Mica backgrounds.
   Drop this patch once zed-industries/gpui#640, which adds
   `WindowOptions::draw_above_child_windows`, is released.
2. `optional-debug-layer.patch`: debug builds request the DXGI and D3D11 debug
   layers. `D3D11CreateDevice` returns `DXGI_ERROR_SDK_COMPONENT_MISSING` when
   the D3D11 debug layer (the Graphics Tools optional feature) is missing or
   mismatched, even when the DXGI debug interface exists
   ([return values](https://learn.microsoft.com/en-us/windows/win32/api/d3d11/nf-d3d11-d3d11createdevice#return-value)).
   The patch retries factory and device creation once without the debug flag
   for that error only.

## Dropped copies

Upstream 0.3.0 covers what three earlier copies were for, so they are gone:

- `gpui_wgpu/` built Zed's renderer against the wgpu 30 release instead of a
  wgpu Git commit. `gpui_renderer_wgpu` 0.3.0 uses the wgpu 31.0.1 release.
- `gpui_macos/` drew a frame without the `CAMetalDisplayLink` when the link
  stopped calling back on GitHub's macOS runners. zed-industries/zed#67486
  replaced that link with `CADisplayLink`, which 0.3.0 uses. Remaining frame
  scheduling problems are tracked upstream in zed-industries/gpui#222 and
  zed-industries/gpui#682.
- `gpui_windows/` decided from the build machine, not the target, whether to
  compile shaders, so Windows builds made on Linux or macOS shipped none; it
  compiled them at startup instead. `gpui_renderer_d3d11`'s build script now
  reads the target. A cross-built debug binary gets placeholder shaders, and a
  release build needs `GPUI_SHADERS_DIR` pointing at the `.cso` files from a
  Windows build of the same crate version.

## Upstream status

Upstream's [contributing guide](https://github.com/zed-industries/gpui/blob/main/CONTRIBUTING.md)
asks for a discussion before any public API change, and takes bug fixes with
tests as pull requests.

| Change | Upstream |
| --- | --- |
| Frame observation, frame provenance hooks, programmatic text input, `request_frame` | Nothing yet; needs a feature discussion |
| `aria_hidden` and `aria_read_only` builders | Proposed in zed-industries/gpui discussion #562 |
| View-scoped redraws for interaction state | Discussed in zed-industries/gpui discussion #505; zed-industries/gpui#648 would replace the code it changes |
| Synthetic pointer ownership | Related: zed-industries/gpui#589 (stale `mouse_position` re-hovers) |
| Font fallback keeps weight, style and features | Related: zed-industries/gpui#111, #418, #463 |
| CSS grid track lists | Nothing yet; needs a feature discussion |
| Topmost composition target | zed-industries/gpui#640 |
| Optional DirectX debug layer | Nothing yet; a bug fix |

## `gpui-pre/` and `gpui-ce/`

Both carry the same changes as `gpui/`, so all three backends behave the same
way. This includes the parts GPUI Kit depends on:

- Accessibility elements from other crates are observed.
- An ID stays in the tree when its element is wrapped by one without a role,
  as a Kit input's frame is.
- Clicks and other interactions are still detected through wrapper elements.
- Focusing a Kit input focuses the editor inside it.

The Kit demo's tests cover control states, focus, Unicode text replacement and
redaction.

`gpui-pre` also carries `local-macros.patch`, which builds it with its own
`gpui-pre-macros` release, copied unpatched into `gpui-pre/macros/` (its
checksum is in `gpui-pre.json`). Cargo locks every optional dependency of the
workspace's crates, and gpui-pre 0.3.9 pins `gpui-pre-macros` 0.3.9 while
GPUI Kit 1.0's `gpui-base`, which `gpui-mcp-html` uses for motion, pins
0.3.16. Two crates.io releases that close can't share a lockfile, but a path
copy is a different package to Cargo, so both resolve. The patch can't be
left out.

### Supported versions

| Crate | Versions | Vendored here |
| --- | --- | --- |
| `gpui` | 0.3.0 | 0.3.0 |
| `gpui_renderer_d3d11` | 0.3.0 | 0.3.0 |
| `gpui-pre` | 0.3.5, 0.3.6, 0.3.7, 0.3.8, 0.3.9 | 0.3.9 |
| `gpui-ce` | 0.2.2 | 0.2.2 |

Each version of `gpui`, `gpui-pre` and `gpui-ce` has its own folder in
`patches/<crate>/<version>/` with its patches, applied in this order:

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
   render `grid-template-*`; the bridge doesn't, so it can be skipped.
4. `local-macros.patch` (`gpui-pre` only): builds `gpui-pre` with the
   `gpui-pre-macros` copy in `macros/`; see above. It can't be skipped.

The patches differ slightly between versions because the GPUI code they
change differs:

- `gpui-pre` 0.3.5, 0.3.6 and `gpui-ce` don't have the `is_enabled()` helper.
- In `gpui-pre` 0.3.5 and `gpui-ce`, the view-caching code hasn't been split
  into helper functions yet.
- `gpui-ce` has no touch gestures, so it has no touch changes, and it shows
  tooltips from a different spot in `div.rs`.

`<crate>.json` lists each version with its download checksum and says which
version is vendored here. For `gpui-pre`, it also records the Zed commit the
release was cut from.

### Commands

Run these from a checkout of this repository. They only need Rust: `xtask` is
a small tool in this workspace that downloads the crate and applies the
patches itself. `--crate` defaults to `gpui-pre`, and `cargo xtask --help`
lists every option.

```console
# Check that a vendored copy matches the published crate plus the patches
cargo xtask vendor --crate gpui --check
cargo xtask vendor --crate gpui_renderer_d3d11 --check
cargo xtask vendor --crate gpui-pre --check
cargo xtask vendor --crate gpui-ce --check

# Rebuild a vendored copy from the published crate
cargo xtask vendor --crate gpui-ce

# Write a patched copy of any supported version somewhere else
cargo xtask vendor --crate gpui --output <dir>
cargo xtask vendor --crate gpui-pre --version 0.3.5 --output <dir>
cargo xtask vendor --crate gpui-pre --version 0.3.5 --output <dir> --without font-fallback
cargo xtask vendor --crate gpui-pre --version 0.3.5 --output <dir> --without font-fallback --without grid
```

The script verifies the download's checksum and changes nothing if a patch
fails to apply. It refuses to run if a crate's version requirement in the
workspace `Cargo.toml` doesn't match its `.json` file.

### What CI checks

- Every vendored copy matches the published crate plus its patches.
- The bridge builds, passes its tests and passes Clippy on every OS against
  the vendored `gpui`, `gpui-pre` and `gpui-ce`.
- On Linux it does the same against patched `gpui-pre` 0.3.5 to 0.3.8,
  against `gpui` 0.3.0, `gpui-pre` 0.3.9 and `gpui-ce` 0.2.2 without the font
  patch, and against `gpui` 0.3.0 and `gpui-pre` 0.3.9 without the grid patch.
- `gpui-mcp-html` builds, passes its tests and passes Clippy against the
  vendored `gpui` and `gpui-pre`.
- The Kit demo (GPUI Kit 1.1.0 on `gpui`) builds and passes its tests.
- The `gpui-pre` and `gpui-ce` backends build and pass their tests on Rust
  1.95, the oldest version the bridge supports, on Linux. GPUI 0.3.0 needs a
  newer Rust (its macros call `str::trim_prefix`), so the `zed` backend builds
  with the workspace toolchain, 1.100.0, the toolchain GPUI pins.
- Fresh apps that install the bridge from the pushed Git commit build: GPUI
  Kit 1.1 on `gpui`, GPUI Kit 0.8 on `gpui-pre`, and `gpui-ce`. In each, the
  app's GPUI crates and the bridge must share a single patched GPUI.

To run that last check yourself against a pushed commit:

```console
cargo xtask check-consumer --backend gpui-kit --repository https://github.com/themixednuts/gpui-mcp --rev <full-commit-sha> --target-dir target
cargo xtask check-consumer --backend gpui-kit-0.8 --repository https://github.com/themixednuts/gpui-mcp --rev <full-commit-sha> --target-dir target
cargo xtask check-consumer --backend gpui-ce --repository https://github.com/themixednuts/gpui-mcp --rev <full-commit-sha> --target-dir target
```

The Kit demo is a separate workspace, so GPUI Kit's components stay out of the
main workspace's lockfile and builds. It patches `gpui-pre` too, although it
doesn't use it: Cargo locks the bridge's optional backends as well, and only
the vendored `gpui-pre` can share a lockfile with GPUI Kit 1.x. GPUI Kit 0.8
is covered by its consumer check. `--all-features` on the main workspace fails
on purpose, because the bridge allows only one backend at a time.

### Adding a new version

When GPUI, GPUI Kit or `gpui-ce` moves to a new version:

1. Add the version to `<crate>.json` and make it the `vendored` one.
2. Copy the newest folder in `patches/<crate>/` to the new version and fix
   any patches that no longer apply.
3. Update the crate's version requirement in the workspace `Cargo.toml`. For
   `gpui`, also update the Kit demo's GPUI Kit pin.
4. Add the previous version to the `patch-series` job in
   `.github/workflows/ci.yml`.
5. Run `cargo xtask vendor --crate <crate>` and update the
   lockfiles.
6. Run the bridge's checks for that backend, for example:

   ```console
   cargo check -p gpui-mcp --no-default-features --features gpui-ce --locked
   cargo test -p gpui-mcp --no-default-features --features gpui-ce,test-support --locked
   ```

   For `gpui`, also run
   `cargo test --manifest-path examples/gpui-kit/Cargo.toml --locked`.

To drop an old version, delete its folder, remove it from `<crate>.json` and
the CI job, and update the version requirement in `Cargo.toml`.

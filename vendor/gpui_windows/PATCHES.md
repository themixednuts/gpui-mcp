# gpui_windows patch inventory

This directory is Zed's `gpui_windows` at commit
`27bbbc1cc480a7500cec122f120e796d1fb8500c`, the same commit as
[`../gpui/`](../gpui/PATCHES.md), with the changes below.

## Shaders for Windows builds made on another OS

Zed's `build.rs` picks the shader source with `#[cfg(target_os = "windows")]`
and `#[cfg(not(debug_assertions))]`. In a build script those describe the host
and the build script's own profile, not the crate being built. The renderer
then picks with `debug_assertions`:

- With debug assertions on, it compiles `shaders.hlsl` at startup with
  `D3DCompileFromFile`, from `CARGO_MANIFEST_DIR`. That path is on the build
  machine, so an app built on one machine and run on another fails with
  `Creating DirectX renderer`.
- With them off, it includes `$OUT_DIR/shaders_bytes.rs`, which `build.rs`
  writes only when the host is Windows. A build from Linux or macOS doesn't
  compile.

This copy decides from the target:

- `build.rs` reads `CARGO_CFG_TARGET_OS` and `PROFILE`. A `release` build on a
  Windows host still compiles every module with fxc (`GPUI_FXC_PATH` still
  overrides the search) and embeds the bytecode, as Zed does.
- Any other Windows build sets the `gpui_windows_runtime_shaders` cfg. The
  crate then embeds `shaders.hlsl` and `alpha_correction.hlsl` with
  `include_str!` and compiles each module when the renderer starts, with
  `D3DCompile` from d3dcompiler_47, which ships with Windows 10 and later.
  It uses `D3DCOMPILE_OPTIMIZATION_LEVEL3`, fxc's `/O3`, instead of Zed's
  `D3DCOMPILE_DEBUG | D3DCOMPILE_SKIP_OPTIMIZATION`. `D3DCompile` reads from
  memory and can't follow `#include`, so the one include is written out in
  place, with `#line` directives so errors name the original file and line.
  A compile error is logged with its message, as Zed logs it.

`debug_assertions` no longer chooses where shaders come from. It still
enables live-object reports and requests the DirectX debug layer.
Debug builds on Windows lose Zed's debug shader info and pick up edits to
`shaders.hlsl` on rebuild rather than on restart.

## GPUI's composition target is topmost again

`DirectComposition::new` creates GPUI's target with
`CreateTargetForHwnd(hwnd, true)`, as Zed did until
zed-industries/zed@bc6fc11 (#66368, 2026-11-02) changed it to `false`.

Windows composes a window bottom to top as the window's own content, the
non-topmost composition target, child windows, then the topmost target, and
allows one target of each kind per window
([`CreateTargetForHwnd`](https://learn.microsoft.com/en-us/windows/win32/api/dcomp/nf-dcomp-idcompositiondevice-createtargetforhwnd)).
Zed moved GPUI to the non-topmost target so child windows, such as a WebView2
hosted with wry's `build_as_child`, show above GPUI's content instead of under
it. Zed creates no child windows itself.

A host that draws its own composition visual beneath GPUI's transparent
window, such as a 3D viewport behind the UI, needs the non-topmost target for
that visual. With Zed's change both ask for it, and the host's
`CreateTargetForHwnd(hwnd, false)` fails with
`DCOMPOSITION_ERROR_WINDOW_ALREADY_COMPOSED` (`0x88980800`). This copy keeps
the arrangement GPUI had before that commit.

The cost is Zed's bug again: a child window inside a GPUI window is covered by
GPUI's content, including menus, popovers and tooltips. Setting
`GPUI_DISABLE_DIRECT_COMPOSITION=1` still shows child windows, but gives up
transparent, blurred and Mica backgrounds. Drop this change once GPUI lets an
app choose which target it takes.

## DirectX debug layers are optional

The DXGI debug interface and the D3D11 device debug layer are separate.
`D3D11CreateDevice` can return `DXGI_ERROR_SDK_COMPONENT_MISSING` if its
[debug layer is missing or mismatched](https://learn.microsoft.com/en-us/windows/win32/api/d3d11/nf-d3d11-d3d11createdevice#return-value).
Request the debug layers when debug assertions are enabled. If creating
the DXGI factory or D3D11 device returns that code, retry once without the
debug flag. Other failures keep their normal error handling.

As in `../gpui/`, `Cargo.toml` has Zed workspace inheritance unwound so the
crate builds outside the Zed workspace. Drop this change once Zed's build
script reads the target from Cargo's environment.

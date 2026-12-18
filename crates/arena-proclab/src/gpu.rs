//! Which graphics adapter the offscreen VFX lab draws on.
//!
//! In WSL2 the installed Vulkan drivers are software only (llvmpipe), so a
//! plain run draws on the CPU. The real card is reachable without
//! installing anything through OpenGL: Mesa's `d3d12` driver draws through
//! `/dev/dxg` on the Windows driver, and wgpu has an OpenGL backend. What
//! it needs, found 2026-12-17 with Mesa 25.2.8 and wgpu 30:
//!
//! - `WGPU_BACKEND=gl`, `GALLIUM_DRIVER=d3d12` and, with two cards,
//!   `MESA_D3D12_DEFAULT_ADAPTER_NAME` (the first match, else an
//!   integrated one);
//! - `WGPU_SETTINGS_PRIO=webgpu`: the limits the browser's WebGPU build
//!   has. With everything the driver claims, Bevy also builds ambient
//!   occlusion shaders that do not compile on it, and quits;
//! - `MESA_EXTENSION_OVERRIDE` naming two extensions: wgpu looks for
//!   `GL_ARB_color_buffer_float` before it lets bloom draw to its format
//!   (an OpenGL 4.6 driver always can, so it no longer lists it), and one
//!   point light shadow shader asks for `GL_EXT_texture_shadow_lod` (the
//!   game has no point light shadows).
//!
//! Mesa reads these as the process starts, so the lab runs itself again
//! with them set.
use std::path::Path;
use std::process::Command;

/// Set in the second run, so it does not start a third.
const RELAUNCHED: &str = "PITBORN_LAB_GPU";

/// Runs this command again on the graphics card asked for, and gives its
/// exit code; `None` to go on in this process. Unasked, an offscreen run
/// in WSL2 takes the NVIDIA card, and anything else is left alone: a
/// `WGPU_BACKEND` already chosen, another system, or a window.
pub fn relaunch(asked: Option<&str>, offscreen: bool) -> Option<i32> {
    if std::env::var_os(RELAUNCHED).is_some() {
        return None;
    }
    let in_wsl = Path::new("/dev/dxg").exists();
    let card = match asked {
        Some("software") => return None,
        Some("nvidia") => "NVIDIA",
        Some("amd") => "AMD",
        Some(other) => crate::usage(&format!("--gpu nvidia|amd|software, not `{other}`")),
        None if in_wsl && offscreen && std::env::var_os("WGPU_BACKEND").is_none() => "NVIDIA",
        None => return None,
    };
    if !in_wsl {
        crate::usage("--gpu picks a card in WSL2 only; here the system's own drivers are used");
    }
    let program = std::env::current_exe().ok()?;
    let status = Command::new(program)
        .args(std::env::args_os().skip(1))
        .env(RELAUNCHED, card)
        .env("WGPU_BACKEND", "gl")
        .env("WGPU_SETTINGS_PRIO", "webgpu")
        .env("GALLIUM_DRIVER", "d3d12")
        .env("MESA_D3D12_DEFAULT_ADAPTER_NAME", card)
        .env(
            "MESA_EXTENSION_OVERRIDE",
            "+GL_ARB_color_buffer_float +GL_EXT_texture_shadow_lod",
        )
        .status();
    match status {
        Ok(status) => Some(status.code().unwrap_or(1)),
        Err(error) => {
            eprintln!("could not run again on the graphics card ({error}); drawing in software");
            None
        }
    }
}

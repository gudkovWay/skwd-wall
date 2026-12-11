//! Handing the keyboard back when the picker exits.
//!
//! The picker is a layer surface with exclusive keyboard interactivity, so it takes the keyboard
//! while it is up. Hyprland does not always give it back to the window that had it, which leaves a
//! terminal silently unfocused after the picker closes. Remembering the active client at launch and
//! focusing it again on the way out fixes that.

use std::process::{Command, Stdio};
use std::sync::OnceLock;

static PREVIOUS: OnceLock<Option<String>> = OnceLock::new();

fn hyprland() -> bool {
    std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some()
}

/// Records the client that has the keyboard before the picker maps. No-op off Hyprland.
pub fn remember_active() {
    PREVIOUS.get_or_init(|| {
        if !hyprland() {
            return None;
        }
        let output = Command::new("hyprctl")
            .args(["-j", "activewindow"])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .ok()?;
        let json: serde_json::Value = serde_json::from_slice(&output.stdout).ok()?;
        let address = json.get("address")?.as_str()?.trim().to_owned();
        (!address.is_empty()).then_some(address)
    });
}

/// Focuses that client again. No-op when nothing was recorded.
pub fn restore_active() {
    let Some(Some(address)) = PREVIOUS.get() else {
        return;
    };
    if !hyprland() {
        return;
    }
    if dispatch(&format!("focuswindow address:{address}")) {
        return;
    }
    // Hyprland builds with a Lua config engine route `dispatch` through `hl.dispatch`, where the
    // plain dispatcher text is a syntax error and the call has to be a Lua expression.
    let lua = format!("hl.dsp.focus({{window='address:{address}'}})");
    if !dispatch(&lua) {
        log::warn!("focus was not handed back to {address}");
        return;
    }
    log::info!("focus handed back to {address}");
}

fn dispatch(command: &str) -> bool {
    let output = Command::new("hyprctl").args(["dispatch", command]).stdin(Stdio::null()).output();
    match output {
        Ok(output) => {
            let text = String::from_utf8_lossy(&output.stdout);
            let errors = String::from_utf8_lossy(&output.stderr);
            output.status.success() && !text.contains("error") && !errors.contains("error")
        }
        Err(_) => false,
    }
}

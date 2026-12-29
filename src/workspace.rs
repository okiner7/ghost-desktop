//! Optional Hyprland-aware motion and throttling. Other compositors still
//! control rendering through wl_surface.frame callbacks.
use serde_json::Value;
use std::{
    env,
    io::{BufRead, BufReader, Read, Write},
    os::unix::net::UnixStream,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};

#[derive(Clone, Copy, Default)]
pub struct View {
    pub fullscreen: bool,
    pub pan: f32,
}

pub struct Workspace(Arc<Mutex<View>>);

fn query(path: &Path, request: &str) -> Option<Value> {
    let mut socket = UnixStream::connect(path).ok()?;
    socket
        .set_read_timeout(Some(Duration::from_millis(500)))
        .ok()?;
    socket.write_all(request.as_bytes()).ok()?;
    let mut buf = Vec::new();
    socket.take(2 * 1024 * 1024).read_to_end(&mut buf).ok()?;
    serde_json::from_slice(&buf).ok()
}

fn select(output: &str, monitors: &Value, workspaces: &Value) -> Option<View> {
    let monitor = monitors.as_array()?.iter().find(|m| m["name"] == output)?;
    let id = monitor["activeWorkspace"]["id"].as_i64()?;
    let ws = workspaces.as_array()?.iter().find(|w| w["id"] == id)?;
    let special = monitor["specialWorkspace"]["id"].as_i64().unwrap_or(0) != 0;
    let fullscreen = ws["hasfullscreen"].as_bool().unwrap_or(false) && !special;
    Some(View {
        fullscreen,
        pan: 0.105 * ((id as f32 - 1.0) * 1.32).sin(),
    })
}

impl Workspace {
    pub fn watch(output: &str) -> Option<Self> {
        let path = PathBuf::from(env::var_os("XDG_RUNTIME_DIR")?)
            .join("hypr")
            .join(env::var_os("HYPRLAND_INSTANCE_SIGNATURE")?);
        let events = UnixStream::connect(path.join(".socket2.sock")).ok()?;
        let control = path.join(".socket.sock");
        let state = Arc::new(Mutex::new(View::default()));
        let view = state.clone();
        let name = output.to_owned();
        thread::spawn(move || {
            let refresh = || {
                let monitors = query(&control, "j/monitors")?;
                let spaces = query(&control, "j/workspaces")?;
                select(&name, &monitors, &spaces)
            };
            *view.lock().unwrap() = refresh().unwrap_or_default();
            for line in BufReader::new(events).lines().map_while(Result::ok) {
                let Some((kind, _)) = line.split_once(">>") else {
                    continue;
                };
                if matches!(
                    kind,
                    "workspace" | "fullscreen" | "moveworkspace" | "activespecial" | "focusedmon"
                ) {
                    let current = refresh().unwrap_or_default();
                    *view.lock().unwrap() = current;
                }
            }
            // A disconnected socket must never leave the wallpaper frozen.
            *view.lock().unwrap() = View::default();
        });
        Some(Self(state))
    }

    pub fn read(&self) -> View {
        *self.0.lock().unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn only_pause_the_covered_output() {
        let mut monitors = json!([
            {"name":"DP-1","activeWorkspace":{"id":1}},
            {"name":"DP-2","activeWorkspace":{"id":2}}
        ]);
        let spaces = json!([{"id":1,"hasfullscreen":false},{"id":2,"hasfullscreen":true}]);
        let left = select("DP-1", &monitors, &spaces).unwrap();
        let right = select("DP-2", &monitors, &spaces).unwrap();
        assert!(!left.fullscreen && right.fullscreen);
        assert_ne!(left.pan, right.pan);
        monitors[1]["specialWorkspace"] = json!({"id":-99});
        assert!(!select("DP-2", &monitors, &spaces).unwrap().fullscreen);
        assert!(select("missing", &monitors, &spaces).is_none());
    }
}

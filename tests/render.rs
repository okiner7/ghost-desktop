//! Exercise the real EGL and GLSL path without a running compositor.
use std::process::Command;

fn render(flags: &[&str]) -> Vec<u8> {
    let output = Command::new(env!("CARGO_BIN_EXE_ghost-desktop"))
        .args([
            "--stream", "--frames", "2", "--fps", "1", "--size", "160x90", "--hour", "21",
        ])
        .args(flags)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{flags:?} {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(output.stdout.len(), 2 * 160 * 90 * 4);
    output.stdout
}

#[test]
#[ignore = "requires Mesa surfaceless EGL"]
fn every_scene_animates() {
    for name in ["midnight", "void", "silk", "orbit", "sanctuary", "fluid"] {
        let data = render(&["--scene", name]);
        let (first, second) = data.split_at(data.len() / 2);
        let changed = first
            .iter()
            .zip(second)
            .filter(|(a, b)| a.abs_diff(**b) > 1)
            .count();
        assert!(changed > 20, "scene {name} has no visible motion");
        assert!(first.as_chunks::<4>().0.iter().all(|pixel| pixel[3] == 255));
    }
}

#[test]
#[ignore = "requires Mesa surfaceless EGL"]
fn weather_and_local_shaders() {
    let base = render(&["--scene", "midnight"]);
    assert_eq!(base, render(&["--shader", "shaders/midnight.glsl"]));
    for weather in ["fog", "rain", "snow"] {
        assert_ne!(base, render(&["--weather", weather]), "{weather}");
    }
}

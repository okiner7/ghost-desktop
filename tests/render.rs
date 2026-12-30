//! Test the CLI and the real EGL path without a running compositor.
use std::process::Command;

const ASCII: [&str; 4] = ["pulsar", "tide", "knot", "cascade"];
const CLASSIC: [&str; 4] = ["void", "orbit", "silk", "fluid"];

fn run(flags: &[&str]) -> Vec<u8> {
    let output = Command::new(env!("CARGO_BIN_EXE_ghost-desktop"))
        .env_remove("WAYLAND_DISPLAY")
        .args(flags)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{flags:?} {}",
        String::from_utf8_lossy(&output.stderr)
    );
    output.stdout
}

fn render(flags: &[&str]) -> Vec<u8> {
    let mut args = vec![
        "--stream", "--frames", "2", "--fps", "1", "--size", "320x180", "--hour", "21",
    ];
    args.extend(flags);
    let output = run(&args);
    assert_eq!(output.len(), 2 * 320 * 180 * 4);
    output
}

#[test]
fn ascii_is_printable_repeatable_and_sensitive_to_sound() {
    for name in ASCII {
        let options = [
            "--text", "--size", "720x360", "--scene", name, "--time", "0.125",
        ];
        let still = run(&options);
        assert!(still.iter().all(|c| (32..=126).contains(c) || *c == b'\n'));
        let lines: Vec<_> = still.split_inclusive(|c| *c == b'\n').collect();
        assert_eq!(lines.len(), 40);
        assert!(lines.iter().all(|l| l.len() == 121));
        assert!(
            still.iter().filter(|&&c| c > b' ').count() > 100,
            "{name} too sparse"
        );
        assert!(still == run(&options));
        let mut demo = options.to_vec();
        demo.push("--demo");
        assert!(still != run(&demo), "{name} ignores audio");
    }
}

#[test]
fn magnification_controls_the_number_of_characters() {
    for (size, scale, cols, rows) in [
        ("1440x720", "2", 120, 40),
        ("1279x719", "1", 213, 79),
        ("1x1", "6", 1, 1),
        ("1080x1920", "3", 60, 71),
    ] {
        let frame = run(&["--text", "--size", size, "--scale", scale]);
        assert_eq!(frame.len(), (cols + 1) * rows);
        assert_eq!(frame.iter().filter(|&&b| b == b'\n').count(), rows);
    }
}

#[test]
#[ignore = "requires Mesa surfaceless EGL"]
fn every_scene_animates() {
    for name in ASCII.into_iter().chain(CLASSIC) {
        let data = render(&["--scene", name]);
        let (first, second) = data.split_at(data.len() / 2);
        let changed = first
            .iter()
            .zip(second)
            .filter(|(a, b)| a.abs_diff(**b) > 1)
            .count();
        assert!(changed > 20, "scene {name} has no visible motion");
        assert!(data.as_chunks::<4>().0.iter().all(|pixel| pixel[3] == 255));
    }
}

#[test]
#[ignore = "requires Mesa surfaceless EGL"]
fn weather_palettes_and_local_shaders() {
    let base = render(&[]);
    assert!(base == render(&["--scene", "pulsar"]));
    assert!(render(&["--scene", "orbit"]) == render(&["--shader", "shaders/orbit.glsl"]));
    for example in ["examples/midnight.glsl", "examples/sanctuary.glsl"] {
        let data = render(&["--shader", example]);
        assert!(data != base && data.as_chunks::<4>().0.iter().any(|p| p[1] > 75));
    }
    for weather in ["fog", "rain", "snow"] {
        assert!(base != render(&["--weather", weather]), "{weather}");
    }
    let mono = render(&["--palette", "mono"]);
    assert!(mono != base);
    assert!(
        mono.as_chunks::<4>()
            .0
            .iter()
            .all(|p| p[0] == p[1] && p[1] == p[2])
    );
    assert!(render(&["--demo"]) != base);
}

#[test]
fn invalid_ascii_modes_fail_before_starting_a_display() {
    for options in [
        ["--text", "--scene", "void"],
        ["--text", "--audio-file", "missing.wav"],
        ["--text", "--scene", "midnight"],
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_ghost-desktop"))
            .args(options)
            .output()
            .unwrap();
        assert!(!output.status.success());
        assert!(output.stdout.is_empty());
    }
}

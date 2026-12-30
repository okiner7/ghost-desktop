# Ghost Desktop

[![Check](https://github.com/okiner7/ghost-desktop/actions/workflows/check.yml/badge.svg)](https://github.com/okiner7/ghost-desktop/actions/workflows/check.yml) · [На русском](docs/ru.md)

Audio-reactive ASCII wallpapers for Wayland. Rust computes a grid of colored characters. OpenGL ES draws them using an embedded bitmap alphabet. The same grid can be printed as plain text.

![Pulsar, Tide, Knot and Cascade rendered in Ghost Desktop](docs/scenes.webp)

## Try it on Arch Linux

Use stable Rust with `pkgconf`, `wayland`, `libglvnd`, `libxkbcommon` and an OpenGL ES 3 driver such as Mesa. For audio, install `libpulse` and use PulseAudio or PipeWire with `pipewire-pulse`.

```sh
git clone https://github.com/okiner7/ghost-desktop.git
cd ghost-desktop
cargo build --release --locked
./target/release/ghost-desktop --audio
```

Play something through your normal speakers or headphones. The window starts on Pulsar. Without `--audio`, scenes animate on their own. Use `--demo` for silent test pulses.

| Key | ASCII scene | Sound response | Classic scene |
| --- | --- | --- | --- |
| 1 | [Pulsar](src/ascii/pulsar.rs) | Bass sends a wave through the orbiting filaments | Void |
| 2 | [Tide](src/ascii/tide.rs) | A pulse travels along the folded sheet of text | Orbit |
| 3 | [Knot](src/ascii/knot.rs) | Bass expands a 3D trefoil and the treble lights its surface | Silk |
| 4 | [Cascade](src/ascii/cascade.rs) | High frequencies rewrite falling glyphs | Fluid |

**Tab** swaps the ASCII and classic sets. **P** cycles native, mono, amber and mint ink. Use **+ / −** to resize the glyphs, **W** for weather, **Space** to pause and **Esc** to quit. Shortcuts apply in the preview window only.

Midnight and Sanctuary are available as standalone examples. Run `./target/release/ghost-desktop --shader examples/midnight.glsl` or substitute [sanctuary.glsl](examples/sanctuary.glsl).

## Use it as wallpaper

Background mode needs a compositor with [wlr-layer-shell](https://wayland.app/protocols/wlr-layer-shell-unstable-v1), such as Hyprland or Sway.

```sh
./target/release/ghost-desktop --list-outputs
./target/release/ghost-desktop --wallpaper --scene pulsar --audio --fps 30
```

The first advertised output is used by default. Pass `--output DP-1` with a name from the list to select another one. Run one instance per display. If a separate wallpaper service covers that output, it can hide the scene.

The background accepts no keyboard or pointer input. **Ctrl+C** in the launching terminal stops it. Ghost leaves compositor configuration and startup files untouched.

The renderer waits for compositor frame callbacks and limits itself to 30 FPS by default. On Hyprland it also follows [workspace events](https://wiki.hypr.land/IPC/) for camera movement and pauses drawing on an output whose active workspace has a fullscreen window.

## Sound, weather and light

- **Audio** · `--audio` reads the playback monitor of the default output at launch through `pactl` and `parec` (Arch package `libpulse`). PulseAudio or PipeWire with `pipewire-pulse` is required. ASCII scenes use low-frequency attacks, bass, overall level and treble. Classic shaders receive bass and overall level. No audio files are created.
- **Light** · Classic palettes respond to the local clock. Pin an hour with `--hour 22` for repeatable renders.
- **Weather** · Choose `--weather clear`, `rain`, `snow` or `fog`. Add `--location 52.52,13.41` for live weather at explicit coordinates. Only this option sends coordinates to [Open-Meteo](https://open-meteo.com/en/docs) via curl every 15 minutes. Manual weather is the initial fallback. Live weather takes priority over W.

## Export a still or a clip

Plain text needs no display. Each character uses a 6 × 9 pixel cell at scale 1, so a 720 × 360 frame produces 120 columns and 40 lines. The default scale adapts to output height. Set `--scale` between 1 and 6 for fixed magnification.

```sh
./target/release/ghost-desktop --text --scene knot --size 720x360 --time 2 > knot.txt
./target/release/ghost-desktop --scene cascade --palette mint --scale 2 \
  --snapshot cascade.png --size 1920x1080 --time 2
```

PNG and RGBA exports use surfaceless EGL. For a music video, set `--audio-file` to a local track and feed the same track into FFmpeg. The renderer analyzes sound in 10 ms chunks. It writes only video frames to stdout. This example makes a 20-second clip at 30 FPS.

```sh
./target/release/ghost-desktop --scene tide --size 1280x720 --fps 30 \
  --frames 600 --stream --audio-file track.wav | \
  ffmpeg -f rawvideo -pixel_format rgba -video_size 1280x720 -framerate 30 \
  -i pipe:0 -i track.wav -map 0:v -map 1:a:0 -shortest -c:a aac \
  -c:v libx264 -pix_fmt yuv420p tide.mp4
```

Use `--time 5` to start the animation and analysis five seconds in. Put `-ss 5` before `-i track.wav` in FFmpeg to match. For a silent clip replace `--audio-file track.wav` with `--demo` and omit the second input and audio mapping.

## Write a scene

Pass a local file with `--shader path/to/scene.glsl`. Define a function returning RGB. The origin is at the center, with the top edge at y = 0.5. The engine adds [uniforms and helpers](shaders/common.glsl) before your function and [weather and final shading](shaders/finish.glsl) after it.

```glsl
vec3 scene(vec2 p) {
    float wave = 0.12 * sin(p.x * 6.0 + time);
    float line = exp(-40.0 * abs(p.y - wave));
    return vec3(0.25, 0.65, 1.0) * line * (0.6 + sound.x);
}
```

Available inputs include `resolution`, `time`, `daylight`, `sound` (bass, level), `pan` and `weather`. The built-in scene shortcuts apply when starting without a custom shader.

## Checks

```sh
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
LIBGL_ALWAYS_SOFTWARE=1 cargo test --locked -- --include-ignored
```

The last command includes the Mesa render tests. They check motion in every scene, the three weather overlays and loading a shader from disk.

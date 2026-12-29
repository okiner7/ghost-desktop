# Ghost Desktop

[![Check](https://github.com/okiner7/ghost-desktop/actions/workflows/check.yml/badge.svg)](https://github.com/okiner7/ghost-desktop/actions/workflows/check.yml) · [На русском](docs/ru.md)

Six animated wallpapers for Wayland, drawn in real time with Rust and OpenGL ES 3. Watch rain hit a neon waterfront, follow the lights around a planet, or let the bass move a ring of stardust.

![Six scenes rendered with Ghost Desktop, from Midnight through Fluid](docs/scenes.webp)

The demo was exported from the engine with `--stream`. Every scene lives in a [GLSL file](shaders). The binary embeds all six and runs offline by default.

## Try it on Arch Linux

Use a recent stable Rust toolchain, Wayland, EGL and an OpenGL ES 3 driver. The Arch packages for a Mesa setup are `rust`, `pkgconf`, `wayland`, `libglvnd` and `mesa`.

```sh
git clone https://github.com/okiner7/ghost-desktop.git
cd ghost-desktop
cargo build --release --locked
./target/release/ghost-desktop --scene midnight --weather rain
```

This opens an ordinary Wayland window. Use the number row to browse scenes, **W** to cycle weather, **Space** to pause and **Esc** to quit. The keys follow physical positions across keyboard layouts.

| Key | Scene | Motion |
| --- | --- | --- |
| 1 | [Midnight](shaders/midnight.glsl) | A neon skyline reflected in rippling water |
| 2 | [Void](shaders/void.glsl) | A rotating particle disk around a dark core |
| 3 | [Silk](shaders/silk.glsl) | Highlights travelling across soft folds |
| 4 | [Orbit](shaders/orbit.glsl) | Drifting clouds and lights on the night side |
| 5 | [Sanctuary](shaders/sanctuary.glsl) | Layers of mist, pines and fireflies |
| 6 | [Fluid](shaders/fluid.glsl) | Moving teal and rose flow fields |

## Use it as wallpaper

Background mode needs a compositor with [wlr-layer-shell](https://wayland.app/protocols/wlr-layer-shell-unstable-v1), such as Hyprland or Sway.

```sh
./target/release/ghost-desktop --list-outputs
./target/release/ghost-desktop --wallpaper --scene orbit --fps 30
```

The first advertised output is used by default. Pass `--output DP-1` with a name from the list to select another one. Run one instance per display. If a separate wallpaper service covers that output, it can hide the scene.

The background accepts no keyboard or pointer input. **Ctrl+C** in the launching terminal stops it. Ghost leaves compositor configuration and startup files untouched.

The renderer waits for compositor frame callbacks and limits itself to 30 FPS by default. On Hyprland it also follows [workspace events](https://wiki.hypr.land/IPC/) for camera movement and pauses drawing on an output whose active workspace has a fullscreen window.

## Sound, weather and light

- **Audio** · `--audio` reads the playback monitor of the default output at launch through `pactl` and `parec` (Arch package `libpulse`). PulseAudio or PipeWire with `pipewire-pulse` is required. Only bass and overall levels reach the shader. No audio files are created.
- **Light** · Scene palettes respond to the local clock. Pin an hour with `--hour 22` for repeatable renders.
- **Weather** · Choose `--weather clear`, `rain`, `snow` or `fog`. Add `--location 52.52,13.41` for live weather at explicit coordinates. Only this option sends coordinates to [Open-Meteo](https://open-meteo.com/en/docs) via curl every 15 minutes. Manual weather is the initial fallback. Live weather takes priority over W.

## Export a still or a clip

Both modes use a surfaceless EGL context and can run on Mesa without a desktop session. The stream contains uncompressed RGBA frames with a fixed time step. Choose the same size and frame rate on both sides of the pipe.

```sh
./target/release/ghost-desktop --scene sanctuary --hour 6 --weather fog \
  --snapshot forest.png --size 1920x1080 --time 2

./target/release/ghost-desktop --scene silk --hour 22 --size 1280x720 \
  --fps 30 --frames 150 --stream | \
  ffmpeg -f rawvideo -pixel_format rgba -video_size 1280x720 -framerate 30 \
  -i pipe:0 -an -c:v libx264 -pix_fmt yuv420p silk.mp4
```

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

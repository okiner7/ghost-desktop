use anyhow::{Context, Result, ensure};
use clap::ValueEnum;
use std::{
    io::Read,
    process::{Child, Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU8, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, PartialEq, Debug, Default, ValueEnum)]
#[repr(u8)]
pub enum Weather {
    #[default]
    Clear = 0,
    Rain = 1,
    Snow = 2,
    Fog = 3,
}

impl Weather {
    fn from_wmo(code: u64) -> Self {
        match code {
            45 | 48 => Self::Fog,
            71..=77 | 85 | 86 => Self::Snow,
            51..=67 | 80..=82 | 95..=99 => Self::Rain,
            _ => Self::Clear,
        }
    }

    pub fn next(self) -> Self {
        let options = Self::value_variants();
        options[(self as usize + 1) % options.len()]
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Location(f64, f64);

impl std::str::FromStr for Location {
    type Err = &'static str;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let (lat, lon) = s.split_once(',').ok_or("expected LAT,LON")?;
        let parse = |v: &str, limit: f64| {
            v.parse::<f64>()
                .ok()
                .filter(|n| n.abs() <= limit)
                .ok_or("invalid coordinates")
        };
        Ok(Self(parse(lat, 90.)?, parse(lon, 180.)?))
    }
}

fn current_weather(Location(lat, lon): Location) -> Result<Weather> {
    let output = Command::new("curl")
        .args(["-q","--fail","--silent","--max-time","8"])
        .arg(format!("https://api.open-meteo.com/v1/forecast?latitude={lat}&longitude={lon}&current=weather_code"))
        .output().context("live weather needs curl")?;
    ensure!(output.status.success(), "Open-Meteo request failed");
    let json: serde_json::Value = serde_json::from_slice(&output.stdout)?;
    let code = json["current"]["weather_code"]
        .as_u64()
        .context("missing weather_code")?;
    Ok(Weather::from_wmo(code))
}

pub struct Atmosphere(Arc<AtomicU8>);
impl Atmosphere {
    pub fn new(fallback: Weather, location: Option<Location>) -> Self {
        let value = Arc::new(AtomicU8::new(fallback as u8));
        if let Some(location) = location {
            eprintln!("Live weather data by Open-Meteo (https://open-meteo.com)");
            let current = value.clone();
            thread::spawn(move || {
                loop {
                    match current_weather(location) {
                        Ok(w) => current.store(w as u8, Ordering::Relaxed),
                        Err(e) => eprintln!("{e}, keeping current weather"),
                    }
                    thread::sleep(Duration::from_secs(900));
                }
            });
        }
        Self(value)
    }

    pub fn get(&self) -> Weather {
        Weather::value_variants()[self.0.load(Ordering::Relaxed) as usize]
    }
}

pub fn daylight(hour: Option<u8>) -> f32 {
    let h = hour.map_or_else(
        || {
            // SAFETY: localtime_r writes to the provided stack object and retains no references.
            unsafe {
                let time = libc::time(std::ptr::null_mut());
                let mut tm = std::mem::zeroed::<libc::tm>();
                if libc::localtime_r(&time, &mut tm).is_null() {
                    return 12.0;
                }
                tm.tm_hour as f32 + tm.tm_min as f32 / 60.0
            }
        },
        f32::from,
    );
    let x = ((7.0 - (h - 12.0).abs()) * 0.5).clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

#[derive(Debug, Clone, Copy)]
pub struct Levels {
    pub bass: f32,
    pub volume: f32,
    pub highs: f32,
    /// Seconds since the latest low-frequency attack.
    pub age: f32,
}

impl Default for Levels {
    fn default() -> Self {
        Self {
            bass: 0.,
            volume: 0.,
            highs: 0.,
            age: 10.,
        }
    }
}

impl Levels {
    /// A deterministic visual sound check. Never opens a device or plays audio.
    pub fn demo(time: f32) -> Self {
        let age = time.rem_euclid(0.75);
        let bass = (-age * 5.2).exp();
        let highs = (-((time + 0.125).rem_euclid(0.25)) * 21.).exp();
        Self {
            bass,
            volume: 0.21 + 0.53 * bass + 0.17 * highs,
            highs,
            age,
        }
    }
}

// Ten milliseconds of mono PCM at 24 kHz. Separate low and high bands with
// first-order filters. Smooth at the audio rate, independently of display FPS.
#[derive(Default)]
struct Meter {
    low: f32,
    mid: f32,
    envelopes: [f32; 3],
    floor: f32,
    age: Option<f32>,
}

impl Meter {
    fn update(&mut self, pcm: &[u8; 480]) -> Levels {
        let mut energy = [0.; 3];
        for pair in pcm.as_chunks::<2>().0 {
            let x = i16::from_le_bytes(*pair) as f32 / 32768.;
            self.low += 0.04 * (x - self.low);
            self.mid += 0.54 * (x - self.mid);
            energy[0] += self.low * self.low;
            energy[1] += x * x;
            energy[2] += (x - self.mid) * (x - self.mid);
        }
        let raw = energy.map(|power| (power / 240.).sqrt());
        let age = self.age.unwrap_or(10.) + 0.01;
        let attack = age >= 0.21 && raw[0] > self.floor * 1.65 + 0.018;
        self.age = Some(if attack { 0. } else { age.min(10.) });
        self.floor += 0.057 * (raw[0] - self.floor);
        for (i, level) in self.envelopes.iter_mut().enumerate() {
            let target = (raw[i] * [5.8, 3.8, 13.][i]).min(1.);
            let speed = if target > *level {
                0.42
            } else {
                [0.052, 0.07, 0.135][i]
            };
            *level += speed * (target - *level);
        }
        let [bass, volume, highs] = self.envelopes;
        Levels {
            bass,
            volume,
            highs,
            age: self.age.unwrap(),
        }
    }
}

pub struct Audio {
    child: Child,
    meter: Arc<Mutex<(Instant, Levels)>>,
}

impl Audio {
    pub fn start() -> Result<Self> {
        // Resolve an explicit output monitor. Never fall back to the default input.
        let sink = Command::new("pactl")
            .arg("get-default-sink")
            .output()
            .context("--audio needs pactl and a PulseAudio-compatible server")?;
        let name = std::str::from_utf8(&sink.stdout)?.trim();
        ensure!(
            sink.status.success() && !name.is_empty(),
            "no default audio output"
        );
        let mut child = Command::new("parec")
            .arg(format!("--device={name}.monitor"))
            .args([
                "--raw",
                "--format=s16le",
                "--rate=24000",
                "--channels=1",
                "--latency-msec=40",
            ])
            .stdout(Stdio::piped())
            .spawn()
            .context("--audio needs parec")?;
        let mut stream = child.stdout.take().unwrap();
        let meter = Arc::new(Mutex::new((Instant::now(), Levels::default())));
        let latest = meter.clone();
        thread::spawn(move || {
            let mut filter = Meter::default();
            let mut buf = [0u8; 480];
            while stream.read_exact(&mut buf).is_ok() {
                let levels = filter.update(&buf);
                *latest.lock().unwrap() = (Instant::now(), levels);
            }
            eprintln!("Audio monitor stopped, continuing silently");
        });
        Ok(Self { child, meter })
    }

    pub fn levels(&self) -> Levels {
        let (time, levels) = *self.meter.lock().unwrap();
        if time.elapsed() < Duration::from_millis(300) {
            levels
        } else {
            Levels::default()
        }
    }
}

impl Drop for Audio {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Offline analysis reads the same 10 ms chunks as the playback monitor.
/// FFmpeg is optional and is only started for an explicit local input file.
pub struct Track {
    decoder: Child,
    stream: std::io::BufReader<std::process::ChildStdout>,
    meter: Meter,
    levels: Levels,
    elapsed: u64,
    ended: bool,
    start: u64,
}

// Quantize absolute timestamps before subtracting the seek offset.
// Otherwise 3.05 - 1.0 rounds just below the next 10 ms block.
fn block_at(seconds: f64) -> u64 {
    (seconds * 1_000_000.).round() as u64 / 10_000
}

impl Track {
    pub fn open(path: &std::path::Path, offset: f64) -> Result<Self> {
        ensure!(
            path.is_file(),
            "--audio-file needs a local file: {}",
            path.display()
        );
        // Warm the envelope filters before exporting a clip in the middle.
        let start = block_at(offset).saturating_sub(200);
        let mut decoder = Command::new("ffmpeg")
            .args([
                "-nostdin",
                "-v",
                "error",
                "-protocol_whitelist",
                "file,pipe",
                "-ss",
            ])
            .arg(format!("{}.{:02}", start / 100, start % 100))
            .arg("-i")
            .arg(path.canonicalize()?)
            .args([
                "-map", "0:a:0", "-vn", "-ac", "1", "-ar", "24000", "-f", "s16le", "pipe:1",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .spawn()
            .context("--audio-file requires FFmpeg")?;
        let stream = std::io::BufReader::new(decoder.stdout.take().unwrap());
        Ok(Self {
            decoder,
            stream,
            meter: Meter::default(),
            levels: Levels::default(),
            elapsed: 0,
            ended: false,
            start,
        })
    }

    pub fn at(&mut self, time: f64) -> Result<Levels> {
        let target = block_at(time).saturating_sub(self.start);
        while self.elapsed <= target {
            let mut chunk = [0; 480];
            if !self.ended {
                let mut n = 0;
                while n < chunk.len() {
                    let bytes = self.stream.read(&mut chunk[n..])?;
                    if bytes == 0 {
                        self.ended = true;
                        ensure!(
                            self.decoder.wait()?.success(),
                            "FFmpeg could not decode the audio track"
                        );
                        ensure!(
                            self.elapsed > 0 || n > 0,
                            "audio track is empty or the start offset is past its end"
                        );
                        break;
                    }
                    n += bytes;
                }
            }
            // Feed silence after the last sample so the final pulse can decay.
            self.levels = self.meter.update(&chunk);
            self.elapsed += 1;
        }
        Ok(self.levels)
    }
}

impl Drop for Track {
    fn drop(&mut self) {
        if !self.ended {
            let _ = self.decoder.kill();
            let _ = self.decoder.wait();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn seek_uses_the_same_10ms_blocks_as_continuous_export() {
        assert_eq!(block_at(3.05) - block_at(1.), 205);
        assert_eq!(block_at(3. + 1. / 30.), 303);
    }
    #[test]
    fn daylight_transitions() {
        assert_eq!(daylight(Some(0)), 0.);
        assert_eq!(daylight(Some(6)), 0.5);
        assert_eq!(daylight(Some(12)), 1.);
        assert_eq!(daylight(Some(18)), 0.5);
        assert_eq!(daylight(Some(22)), 0.);
    }
    #[test]
    fn weather_mapping() {
        for (code, kind) in [
            (0, Weather::Clear),
            (45, Weather::Fog),
            (63, Weather::Rain),
            (86, Weather::Snow),
            (95, Weather::Rain),
        ] {
            assert_eq!(Weather::from_wmo(code), kind);
        }
        assert!("NaN,0".parse::<Location>().is_err());
    }
    #[test]
    fn audio_attack_and_release() {
        let mut meter = Meter::default();
        assert_eq!(meter.update(&[0; 480]).volume, 0.);
        let mut high = [0u8; 480];
        for (i, pair) in high.as_chunks_mut::<2>().0.iter_mut().enumerate() {
            let sample: i16 = if i % 2 == 0 { 8192 } else { -8192 };
            pair.copy_from_slice(&sample.to_le_bytes());
        }
        let treble = meter.update(&high);
        assert!(treble.volume > 0.3 && treble.bass < 0.05 && treble.highs > 0.3);
        assert!(treble.age > 1.);
        for _ in 0..150 {
            meter.update(&[0; 480]);
        }
        assert!(meter.envelopes[1] < 0.001);
        let mut low = [0u8; 480];
        for (i, pair) in low.as_chunks_mut::<2>().0.iter_mut().enumerate() {
            let sample = (12000. * (std::f32::consts::TAU * i as f32 / 240.).sin()) as i16;
            pair.copy_from_slice(&sample.to_le_bytes());
        }
        let onset = meter.update(&low);
        assert_eq!(onset.age, 0.);
        assert!(onset.bass > 0.3 && onset.highs < 0.05);
        for _ in 0..60 {
            meter.update(&low);
        }
        assert!(
            meter.update(&low).age > 0.5,
            "sustained bass must not retrigger"
        );
    }
}

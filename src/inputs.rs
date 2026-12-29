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

// 10 ms chunks of mono PCM at 24 kHz. A one-pole low-pass isolates bass.
// The result has a fast attack and a slower release, independent of display FPS.
#[derive(Default)]
struct Meter {
    low: f32,
    levels: [f32; 2],
}

impl Meter {
    fn update(&mut self, pcm: &[u8; 480]) -> [f32; 2] {
        let mut energy = [0.0; 2];
        for pair in pcm.as_chunks::<2>().0 {
            let x = i16::from_le_bytes(*pair) as f32 / 32768.0;
            self.low += 0.04 * (x - self.low);
            energy[0] += self.low * self.low;
            energy[1] += x * x;
        }
        for (i, power) in energy.into_iter().enumerate() {
            let rms = ((power / 240.0).sqrt() * [6.0, 3.8][i]).min(1.0);
            let k = if rms > self.levels[i] { 0.4 } else { 0.055 };
            self.levels[i] += k * (rms - self.levels[i]);
        }
        self.levels
    }
}

pub struct Audio {
    child: Child,
    meter: Arc<Mutex<(Instant, [f32; 2])>>,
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
        let meter = Arc::new(Mutex::new((Instant::now(), [0.0; 2])));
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

    pub fn levels(&self) -> [f32; 2] {
        let (time, levels) = *self.meter.lock().unwrap();
        if time.elapsed() < Duration::from_millis(300) {
            levels
        } else {
            [0.0; 2]
        }
    }
}

impl Drop for Audio {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
        assert_eq!(meter.update(&[0; 480]), [0., 0.]);
        let mut high = [0u8; 480];
        for (i, pair) in high.as_chunks_mut::<2>().0.iter_mut().enumerate() {
            let sample: i16 = if i % 2 == 0 { 8192 } else { -8192 };
            pair.copy_from_slice(&sample.to_le_bytes());
        }
        let [bass, level] = meter.update(&high);
        assert!(level > 0.3 && bass < 0.05);
        for _ in 0..150 {
            meter.update(&[0; 480]);
        }
        assert!(meter.levels[1] < 0.001);
    }
}

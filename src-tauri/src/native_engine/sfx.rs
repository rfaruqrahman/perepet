use std::sync::OnceLock;

const SAMPLE_RATE: u32 = 22_050;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SfxKind {
    Pet = 0,
    Jump = 1,
    Catch = 2,
    Greet = 3,
    Bounce = 4,
    FocusDone = 5,
    Whistle = 6,
}

static WAV_CACHE: OnceLock<[Vec<u8>; 7]> = OnceLock::new();

fn wav_bank() -> &'static [Vec<u8>; 7] {
    WAV_CACHE.get_or_init(|| {
        [
            // Pet: warm rising cozy chirp (C5 -> E5)
            synth_wav(&[(523.25, 587.33, 65), (659.25, 659.25, 85)], 0.14),
            // Jump: soft retro upward boing (G4 -> D5)
            synth_wav(&[(392.0, 587.33, 95)], 0.13),
            // Catch: happy 3-note snack chime (E5 -> G5 -> C6)
            synth_wav(&[(659.25, 659.25, 55), (783.99, 783.99, 55), (1046.5, 1046.5, 110)], 0.14),
            // Greet: gentle heart bell (A5 -> C6)
            synth_wav(&[(880.0, 880.0, 55), (1046.5, 1046.5, 95)], 0.11),
            // Bounce: soft playful tap
            synth_wav(&[(310.0, 210.0, 45)], 0.10),
            // FocusDone: joyful RPG victory arpeggio (C5 -> E5 -> G5 -> C6)
            synth_wav(
                &[
                    (523.25, 523.25, 85),
                    (659.25, 659.25, 85),
                    (783.99, 783.99, 85),
                    (1046.5, 1046.5, 220),
                ],
                0.17,
            ),
            // Whistle: bright two-step call-all-pets rally chime (G5 -> C6 -> E6)
            synth_wav(
                &[(783.99, 987.77, 70), (1046.5, 1318.5, 110)],
                0.15,
            ),
        ]
    })
}

/// Synthesizes soft retro triangle+sine chiptune tones into a standard 16-bit mono PCM WAV buffer.
fn synth_wav(notes: &[(f64, f64, u32)], volume: f64) -> Vec<u8> {
    let mut pcm: Vec<i16> = Vec::with_capacity(4096);
    for &(f0, f1, dur_ms) in notes {
        let count = ((SAMPLE_RATE as u64 * dur_ms as u64) / 1000).max(1) as usize;
        let mut phase = 0.0f64;
        for i in 0..count {
            let t = i as f64 / count as f64;
            let freq = f0 + (f1 - f0) * t;
            phase += freq / SAMPLE_RATE as f64;
            let frac = phase.fract();
            // Warm cozy blend: 65% retro triangle wave + 35% soft sine wave
            let tri = 4.0 * (frac - 0.5).abs() - 1.0;
            let sine = (frac * std::f64::consts::TAU).sin();
            let wave = 0.65 * tri + 0.35 * sine;

            // Smooth attack & decay envelope (zero clicks/pops!)
            let attack = (t / 0.08).min(1.0);
            let decay = ((1.0 - t) / 0.35).min(1.0);
            let sample = (wave * attack * decay * volume * 32767.0).clamp(-32767.0, 32767.0) as i16;
            pcm.push(sample);
        }
    }

    let data_bytes = (pcm.len() * 2) as u32;
    let riff_size = 36 + data_bytes;
    let mut wav = Vec::with_capacity(44 + data_bytes as usize);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&riff_size.to_le_bytes());
    wav.extend_from_slice(b"WAVE");
    wav.extend_from_slice(b"fmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes()); // PCM
    wav.extend_from_slice(&1u16.to_le_bytes()); // Mono
    wav.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    wav.extend_from_slice(&(SAMPLE_RATE * 2).to_le_bytes()); // Byte rate
    wav.extend_from_slice(&2u16.to_le_bytes()); // Block align
    wav.extend_from_slice(&16u16.to_le_bytes()); // Bits per sample
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_bytes.to_le_bytes());
    for s in pcm {
        wav.extend_from_slice(&s.to_le_bytes());
    }
    wav
}

/// Plays a cozy synthesized 8-bit sound asynchronously without blocking the UI thread.
pub fn play(kind: SfxKind, enabled: bool) {
    if !enabled {
        return;
    }
    let wav = &wav_bank()[kind as usize];

    #[cfg(target_os = "windows")]
    unsafe {
        use std::ptr::null_mut;
        use windows_sys::Win32::Media::Audio::{
            PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT,
        };
        let _ = PlaySoundW(
            wav.as_ptr() as *const u16,
            null_mut(),
            SND_MEMORY | SND_ASYNC | SND_NODEFAULT,
        );
    }

    #[cfg(target_os = "macos")]
    unsafe {
        extern "C" {
            fn perepet_mac_play_wav(bytes: *const u8, len: i32);
        }
        perepet_mac_play_wav(wav.as_ptr(), wav.len() as i32);
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let _ = wav;
}

/// Returns current local wall-clock hour (`0..=23`) for natural Day/Night pet circadian moods!
pub fn local_hour() -> u32 {
    #[cfg(target_os = "windows")]
    unsafe {
        use windows_sys::Win32::Foundation::SYSTEMTIME;
        use windows_sys::Win32::System::SystemInformation::GetLocalTime;
        let mut st: SYSTEMTIME = std::mem::zeroed();
        GetLocalTime(&mut st);
        (st.wHour as u32).min(23)
    }

    #[cfg(target_os = "macos")]
    unsafe {
        extern "C" {
            fn perepet_mac_local_hour() -> i32;
        }
        perepet_mac_local_hour().clamp(0, 23) as u32
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        12
    }
}

/// Returns current local date (`YYYY-MM-DD`) for tracking daily Pomodoro focus streaks.
pub fn local_date_string() -> String {
    #[cfg(target_os = "windows")]
    unsafe {
        use windows_sys::Win32::Foundation::SYSTEMTIME;
        use windows_sys::Win32::System::SystemInformation::GetLocalTime;
        let mut st: SYSTEMTIME = std::mem::zeroed();
        GetLocalTime(&mut st);
        format!("{:04}-{:02}-{:02}", st.wYear, st.wMonth, st.wDay)
    }

    #[cfg(target_os = "macos")]
    unsafe {
        extern "C" {
            fn perepet_mac_local_ymd(out_y: *mut i32, out_m: *mut i32, out_d: *mut i32);
        }
        let (mut y, mut m, mut d) = (2026, 1, 1);
        perepet_mac_local_ymd(&mut y, &mut m, &mut d);
        format!("{y:04}-{m:02}-{d:02}")
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        "2026-01-01".to_string()
    }
}

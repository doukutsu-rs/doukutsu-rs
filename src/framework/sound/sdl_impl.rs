use std::any::Any;
use sdl2::audio::{AudioCallback, AudioDevice, AudioSpecDesired};
use crate::framework::backend::{BackendAudio, AudioEvent};
use crate::framework::error::{GameError, GameResult};
use crate::framework::sound::null_impl::NullAudio;

pub fn new_audio() -> GameResult<Box<dyn BackendAudio>> {
    match SdlAudio::new() {
        Ok(audio) => Ok(audio),
        Err(e) => {
            log::warn!("Failed to initialize SDL audio, continuing without sound: {}", e);
            Ok(Box::new(NullAudio))
        }
    }
}

struct Callback {
    cb: Box<dyn FnMut(&mut [f32]) + Send>,
}

impl AudioCallback for Callback {
    type Channel = f32;
    fn callback(&mut self, out: &mut [f32]) {
        (self.cb)(out);
    }
}

pub struct SdlAudio {
    device: Option<AudioDevice<Callback>>,
    paused: bool,
}

impl SdlAudio {
    pub fn new() -> GameResult<Box<dyn BackendAudio>> {
        // Probe that the audio subsystem can be initialised at all.
        let sdl = sdl2::init().map_err(|e| GameError::AudioError(e))?;
        let _audio = sdl.audio().map_err(|e| GameError::AudioError(e))?;
        Ok(Box::new(Self { device: None, paused: false }))
    }
}

impl BackendAudio for SdlAudio {
    fn sample_rate(&self) -> u32 { 44100 }
    fn channels(&self) -> u16 { 2 }

    fn set_paused(&mut self, paused: bool) {
        self.paused = paused;
        if let Some(device) = &self.device {
            if paused { device.pause(); } else { device.resume(); }
        }
    }

    fn update(&mut self) -> Vec<AudioEvent> { Vec::new() }

    fn set_callback(&mut self, callback: Box<dyn FnMut(&mut [f32]) + Send>) {
        let sdl = match sdl2::init() {
            Ok(s) => s,
            Err(e) => { log::error!("SDL init for audio failed: {}", e); return; }
        };
        let audio = match sdl.audio() {
            Ok(a) => a,
            Err(e) => { log::error!("SDL audio subsystem failed: {}", e); return; }
        };
        let desired = AudioSpecDesired { freq: Some(44100), channels: Some(2), samples: Some(2048) };
        match audio.open_playback(None, &desired, |spec| {
            log::info!("SDL audio device: {} Hz, {} channels", spec.freq, spec.channels);
            Callback { cb: callback }
        }) {
            Ok(device) => {
                if !self.paused { device.resume(); }
                self.device = Some(device);
            }
            Err(e) => log::error!("Failed to open SDL audio device: {}", e),
        }
    }

    fn as_any(&self) -> &dyn Any { self }
}

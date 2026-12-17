use argus_core::state::SdrAudioQueue;
use rodio::{source::SineWave, OutputStream, OutputStreamHandle, Sink, Source};
use std::collections::VecDeque;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy)]
pub enum SoundEffect {
    Click,
    Blip,
    Alert,
}

pub enum AudioMessage {
    Play(SoundEffect),
    SetMuted(bool),
    SetRadioPlaying(bool),
    PlayWorldRadio(Option<String>),
    Shutdown,
}

/// KiwiSDR WebSocket (/SND) üzerinden gelen gerçek 16-bit PCM örneklerini
/// kesintisiz (underrun veya klik yapmadan) ses kartına aktaran akış kaynağı.
/// Kuyruk boşaldığında sahte gürültü üretmez, yalnızca 0.0 (sessizlik) döndürür.
pub struct KiwiContinuousSource {
    queue: SdrAudioQueue,
    local_buf: VecDeque<f32>,
    sample_rate: u32,
    prebuffering: bool,
    poll_counter: u8,
}

impl KiwiContinuousSource {
    pub fn new(queue: SdrAudioQueue) -> Self {
        Self {
            queue,
            local_buf: VecDeque::with_capacity(8192),
            sample_rate: 12000,
            prebuffering: true,
            poll_counter: 0,
        }
    }
}

impl Iterator for KiwiContinuousSource {
    type Item = f32;

    fn next(&mut self) -> Option<Self::Item> {
        let should_drain = self.local_buf.is_empty() || self.poll_counter == 0;
        self.poll_counter = self.poll_counter.wrapping_add(1);
        if should_drain {
            let mut q = self.queue.lock();
            while let Some((sr, chunk)) = q.pop_front() {
                if (8000..=96000).contains(&sr) {
                    self.sample_rate = sr;
                }
                for s in chunk {
                    if self.local_buf.len() < 24000 {
                        self.local_buf.push_back(s);
                    }
                }
            }
        }

        if self.prebuffering {
            // Ağ jitter'ını emmek için ~150ms (1800 örnek) gerçek veri birikmesini bekle
            if self.local_buf.len() >= 1800 {
                self.prebuffering = false;
            } else {
                return Some(0.0);
            }
        }

        if let Some(sample) = self.local_buf.pop_front() {
            if sample.is_finite() {
                Some(sample.clamp(-0.95, 0.95))
            } else {
                Some(0.0)
            }
        } else {
            self.prebuffering = true;
            Some(0.0)
        }
    }
}

impl Source for KiwiContinuousSource {
    fn current_frame_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> u16 {
        1
    }

    fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

#[derive(Clone)]
pub struct AudioManager {
    sender: Sender<AudioMessage>,
}

impl AudioManager {
    pub fn init(initial_muted: bool, volume: f32, sdr_audio_queue: SdrAudioQueue) -> Self {
        let (tx, rx) = channel::<AudioMessage>();
        let vol = if volume.is_finite() {
            volume.clamp(0.0, 1.0)
        } else {
            0.5
        };

        let _ = thread::Builder::new()
            .name("argus-audio".to_string())
            .spawn(move || {
                // Lazily open ALSA/PipeWire output stream only when audio is actively played.
                // Holding an idle ALSA stream open triggers `alsa::poll() returned POLLERR` on suspend/sink switches.
                let mut stream_pair: Option<(OutputStream, OutputStreamHandle)> = None;
                let mut last_audio_activity = Instant::now();

                let mut muted = initial_muted;
                let mut radio_playing = false;
                let mut radio_sink: Option<Sink> = None;
                let mut world_radio_child: Option<std::process::Child> = None;

                let ensure_stream = |pair: &mut Option<(OutputStream, OutputStreamHandle)>| -> bool {
                    if pair.is_none() {
                        if let Ok((s, h)) = OutputStream::try_default() {
                            *pair = Some((s, h));
                        }
                    }
                    pair.is_some()
                };

                let stop_world_radio = |child: &mut Option<std::process::Child>| {
                    if let Some(mut c) = child.take() {
                        let _ = c.kill();
                        let _ = c.wait();
                    }
                };

                loop {
                    let any_audio = radio_playing || world_radio_child.is_some();
                    if any_audio && !muted {
                        last_audio_activity = Instant::now();
                        if radio_sink.is_none() && ensure_stream(&mut stream_pair) {
                            if let Some((_, ref handle)) = stream_pair {
                                match Sink::try_new(handle) {
                                    Ok(sink) => {
                                        sink.set_volume(vol);
                                        sink.append(KiwiContinuousSource::new(Arc::clone(
                                            &sdr_audio_queue,
                                        )));
                                        sink.play();
                                        radio_sink = Some(sink);
                                    }
                                    Err(_) => {
                                        // Drop broken stream so next tick can re-open cleanly
                                        stream_pair = None;
                                    }
                                }
                            }
                        }
                    } else {
                        if let Some(sink) = radio_sink.take() {
                            sink.stop();
                        }
                        if muted
                            || (stream_pair.is_some()
                                && last_audio_activity.elapsed() >= Duration::from_secs(3))
                        {
                            stream_pair = None;
                        }
                        let mut q = sdr_audio_queue.lock();
                        if !q.is_empty() {
                            q.clear();
                        }
                    }

                    let timeout = if any_audio && !muted {
                        Duration::from_millis(40)
                    } else {
                        Duration::from_millis(250)
                    };
                    match rx.recv_timeout(timeout) {
                        Ok(AudioMessage::Shutdown) | Err(RecvTimeoutError::Disconnected) => {
                            stop_world_radio(&mut world_radio_child);
                            if let Some(sink) = radio_sink.take() {
                                sink.stop();
                            }
                            drop(stream_pair.take());
                            break;
                        }
                        Ok(AudioMessage::SetMuted(m)) => {
                            muted = m;
                            if muted {
                                if let Some(sink) = radio_sink.take() {
                                    sink.stop();
                                }
                                stream_pair = None;
                            }
                        }
                        Ok(AudioMessage::SetRadioPlaying(playing)) => {
                            radio_playing = playing;
                            if playing {
                                stop_world_radio(&mut world_radio_child);
                            }
                        }
                        Ok(AudioMessage::PlayWorldRadio(url_opt)) => {
                            stop_world_radio(&mut world_radio_child);
                            sdr_audio_queue.lock().clear();
                            if let Some(url) = url_opt {
                                if url.starts_with("http://") || url.starts_with("https://") {
                                    if let Ok(mut child) = std::process::Command::new("ffmpeg")
                                        .args([
                                            "-nostdin",
                                            "-loglevel",
                                            "quiet",
                                            "-reconnect",
                                            "1",
                                            "-reconnect_streamed",
                                            "1",
                                            "-i",
                                            &url,
                                            "-f",
                                            "s16le",
                                            "-ar",
                                            "22050",
                                            "-ac",
                                            "1",
                                            "pipe:1",
                                        ])
                                        .stdout(std::process::Stdio::piped())
                                        .stderr(std::process::Stdio::null())
                                        .spawn()
                                    {
                                        if let Some(mut stdout) = child.stdout.take() {
                                            let q_clone = Arc::clone(&sdr_audio_queue);
                                            let _ = thread::Builder::new()
                                                .name("argus-world-radio".to_string())
                                                .spawn(move || {
                                                    use std::io::Read;
                                                    let mut buf = [0u8; 4096];
                                                    while let Ok(n) = stdout.read(&mut buf) {
                                                        if n == 0 {
                                                            break;
                                                        }
                                                        let mut samples = Vec::with_capacity(n / 2);
                                                        for &[lo, hi] in buf[..n].as_chunks::<2>().0 {
                                                            let s = i16::from_le_bytes([lo, hi]);
                                                            samples.push(s as f32 / 32768.0);
                                                        }
                                                        let mut q = q_clone.lock();
                                                        if q.len() >= 24 {
                                                            q.pop_front();
                                                        }
                                                        q.push_back((22050, samples));
                                                    }
                                                });
                                        }
                                        world_radio_child = Some(child);
                                    }
                                }
                            }
                        }
                        Ok(AudioMessage::Play(effect)) => {
                            if muted || vol <= 0.001 {
                                continue;
                            }
                            if ensure_stream(&mut stream_pair) {
                                last_audio_activity = Instant::now();
                                let mut stream_failed = false;
                                if let Some((_, ref handle)) = stream_pair {
                                    let gain = (vol * 2.0).clamp(0.0, 2.0);
                                    match Sink::try_new(handle) {
                                        Ok(sink) => {
                                            match effect {
                                                SoundEffect::Click => {
                                                    let s = SineWave::new(880.0)
                                                        .take_duration(Duration::from_millis(12))
                                                        .amplify(0.03 * gain);
                                                    sink.append(s);
                                                }
                                                SoundEffect::Blip => {
                                                    let s = SineWave::new(1320.0)
                                                        .take_duration(Duration::from_millis(25))
                                                        .amplify(0.04 * gain);
                                                    sink.append(s);
                                                }
                                                SoundEffect::Alert => {
                                                    let s1 = SineWave::new(900.0)
                                                        .take_duration(Duration::from_millis(50))
                                                        .amplify(0.06 * gain);
                                                    let s2 = SineWave::new(1200.0)
                                                        .take_duration(Duration::from_millis(70))
                                                        .amplify(0.06 * gain);
                                                    sink.append(s1);
                                                    sink.append(s2);
                                                }
                                            }
                                            sink.detach();
                                        }
                                        Err(_) => {
                                            stream_failed = true;
                                        }
                                    }
                                }
                                if stream_failed {
                                    stream_pair = None;
                                }
                            }
                        }
                        Err(RecvTimeoutError::Timeout) => {}
                    }
                }
            });

        Self { sender: tx }
    }

    pub fn play(&self, effect: SoundEffect) {
        let _ = self.sender.send(AudioMessage::Play(effect));
    }

    pub fn set_muted(&self, muted: bool) {
        let _ = self.sender.send(AudioMessage::SetMuted(muted));
    }

    pub fn set_radio_playing(&self, playing: bool) {
        let _ = self.sender.send(AudioMessage::SetRadioPlaying(playing));
    }

    pub fn play_world_radio(&self, url: Option<String>) {
        let _ = self.sender.send(AudioMessage::PlayWorldRadio(url));
    }

    pub fn shutdown(&self) {
        let _ = self.sender.send(AudioMessage::Shutdown);
    }
}

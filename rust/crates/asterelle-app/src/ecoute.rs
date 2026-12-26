//! Écoute d’un son préparé par l’app et prise de son au micro, par les outils de Windows.

use std::sync::Arc;

/// Lit un fichier WAV à la fois ; un nouvel appel coupe le précédent.
pub trait Output {
    fn play(&self, wav: Vec<u8>);
    fn stop(&self);
    /// Position de lecture en secondes ; rien une fois le son fini.
    fn position(&self) -> Option<f64>;
}

/// Prise de son de plusieurs micros à la fois. Les appels attendent le système : ils se font hors
/// du fil de l’interface.
pub trait Recorder: Send + Sync {
    /// Micros branchés : identifiant et nom.
    fn inputs(&self) -> Result<Vec<(String, String)>, ()>;
    fn start(&self, ids: &[String]) -> Result<(), ()>;
    /// Termine la prise et rend un fichier WAV par micro.
    fn stop(&self) -> Result<Vec<Vec<u8>>, ()>;
}

#[cfg(not(windows))]
pub fn output() -> Option<Box<dyn Output>> {
    None
}

#[cfg(not(windows))]
pub fn recorder() -> Option<Arc<dyn Recorder>> {
    None
}

#[cfg(windows)]
pub fn output() -> Option<Box<dyn Output>> {
    windows_sound::Player::new().ok().map(|p| Box::new(p) as Box<dyn Output>)
}

#[cfg(windows)]
pub fn recorder() -> Option<Arc<dyn Recorder>> {
    Some(Arc::new(windows_sound::Mics::default()))
}

#[cfg(windows)]
mod windows_sound {
    use std::sync::{Mutex, mpsc};
    use std::sync::atomic::{AtomicU64, Ordering};

    use windows::Devices::Enumeration::{DeviceClass, DeviceInformation};
    use windows::Media::Capture::{MediaCapture, MediaCaptureInitializationSettings, StreamingCaptureMode};
    use windows::Media::Core::MediaSource;
    use windows::Media::MediaProperties::{AudioEncodingQuality, MediaEncodingProfile};
    use windows::Media::Playback::{MediaPlaybackState, MediaPlayer};
    use windows::Storage::Streams::{DataReader, DataWriter, InMemoryRandomAccessStream};
    use windows::core::{HSTRING, Result};

    fn stream(bytes: &[u8]) -> Result<InMemoryRandomAccessStream> {
        let stream = InMemoryRandomAccessStream::new()?;
        let writer = DataWriter::CreateDataWriter(&stream)?;
        writer.WriteBytes(bytes)?;
        writer.StoreAsync()?.get()?;
        writer.DetachStream()?;
        stream.Seek(0)?;
        Ok(stream)
    }

    pub struct Player {
        player: MediaPlayer,
        /// Numéro du son demandé en dernier : un son préparé trop tard n’est pas joué.
        turn: std::sync::Arc<AtomicU64>,
        started: std::cell::Cell<Option<std::time::Instant>>,
    }

    impl Player {
        pub fn new() -> Result<Self> {
            Ok(Self { player: MediaPlayer::new()?, turn: Default::default(), started: Default::default() })
        }
    }

    impl super::Output for Player {
        fn play(&self, wav: Vec<u8>) {
            let id = self.turn.fetch_add(1, Ordering::SeqCst) + 1;
            self.started.set(Some(std::time::Instant::now()));
            let (player, turn) = (self.player.clone(), self.turn.clone());
            std::thread::spawn(move || {
                let play = || -> Result<()> {
                    let source = MediaSource::CreateFromStream(&stream(&wav)?, &HSTRING::from("audio/wav"))?;
                    if turn.load(Ordering::SeqCst) == id {
                        player.SetSource(&source)?;
                        player.Play()?;
                    }
                    Ok(())
                };
                let _ = play();
            });
        }

        fn stop(&self) {
            self.turn.fetch_add(1, Ordering::SeqCst);
            self.started.set(None);
            let _ = self.player.Pause();
        }

        fn position(&self) -> Option<f64> {
            let started = self.started.get()?;
            let session = self.player.PlaybackSession().ok()?;
            let playing = matches!(session.PlaybackState(), Ok(MediaPlaybackState::Playing | MediaPlaybackState::Opening | MediaPlaybackState::Buffering));
            // Le système met un court instant à ouvrir le son.
            if !playing && started.elapsed().as_millis() > 1500 {
                self.started.set(None);
                return None;
            }
            Some(session.Position().map_or(0., |p| p.Duration as f64 / 1e7))
        }
    }

    impl Drop for Player {
        fn drop(&mut self) {
            super::Output::stop(self);
            let _ = self.player.Close();
        }
    }

    type Takes = std::result::Result<Vec<Vec<u8>>, ()>;

    /// La prise vit dans son propre fil : le système lie `MediaCapture` au fil qui l’a ouvert.
    #[derive(Default)]
    pub struct Mics {
        live: Mutex<Option<(mpsc::Sender<()>, mpsc::Receiver<Takes>)>>,
    }

    fn open(id: &str) -> Result<(MediaCapture, InMemoryRandomAccessStream)> {
        let settings = MediaCaptureInitializationSettings::new()?;
        settings.SetStreamingCaptureMode(StreamingCaptureMode::Audio)?;
        settings.SetAudioDeviceId(&HSTRING::from(id))?;
        let capture = MediaCapture::new()?;
        capture.InitializeWithSettingsAsync(&settings)?.get()?;
        Ok((capture, InMemoryRandomAccessStream::new()?))
    }

    fn begin(ids: &[String]) -> Result<Vec<(MediaCapture, InMemoryRandomAccessStream)>> {
        // Tous les micros sont ouverts avant le départ : les pistes commencent ensemble.
        let live = ids.iter().map(|id| open(id)).collect::<Result<Vec<_>>>()?;
        for (capture, stream) in &live {
            capture.StartRecordToStreamAsync(&MediaEncodingProfile::CreateWav(AudioEncodingQuality::High)?, stream)?.get()?;
        }
        Ok(live)
    }

    fn finish(live: &[(MediaCapture, InMemoryRandomAccessStream)]) -> Result<Vec<Vec<u8>>> {
        for (capture, _) in live {
            capture.StopRecordAsync()?.get()?;
        }
        let read = |(capture, stream): &(MediaCapture, InMemoryRandomAccessStream)| {
            capture.Close()?;
            let size = stream.Size()? as u32;
            let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0)?)?;
            reader.LoadAsync(size)?.get()?;
            let mut bytes = vec![0; size as usize];
            reader.ReadBytes(&mut bytes)?;
            Ok(bytes)
        };
        live.iter().map(read).collect()
    }

    impl super::Recorder for Mics {
        fn inputs(&self) -> std::result::Result<Vec<(String, String)>, ()> {
            let list = || -> Result<Vec<(String, String)>> {
                let found = DeviceInformation::FindAllAsyncDeviceClass(DeviceClass::AudioCapture)?.get()?;
                found.into_iter().map(|d| Ok((d.Id()?.to_string(), d.Name()?.to_string()))).collect()
            };
            list().map_err(drop)
        }

        fn start(&self, ids: &[String]) -> std::result::Result<(), ()> {
            let (stop, stopped) = mpsc::channel();
            let (tell, told) = mpsc::channel();
            let (give, takes) = mpsc::channel();
            let ids = ids.to_vec();
            std::thread::spawn(move || {
                let live = begin(&ids);
                let _ = tell.send(live.is_ok());
                if let Ok(live) = live {
                    let _ = stopped.recv();
                    let _ = give.send(finish(&live).map_err(drop));
                }
            });
            if told.recv() != Ok(true) {
                return Err(());
            }
            *self.live.lock().unwrap() = Some((stop, takes));
            Ok(())
        }

        fn stop(&self) -> Takes {
            let (stop, takes) = self.live.lock().unwrap().take().ok_or(())?;
            let _ = stop.send(());
            takes.recv().map_err(drop)?
        }
    }
}

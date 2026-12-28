//! The connection to the speakers, through Windows' low-latency shared audio.

use anyhow::{Context, Result, bail};
use klybbi_core::SAMPLE_RATE;
use windows::Win32::Foundation::{HANDLE, WAIT_FAILED, WAIT_TIMEOUT};
use windows::Win32::Media::Audio::{
    AUDCLNT_E_ENGINE_PERIODICITY_LOCKED, AUDCLNT_SHAREMODE_SHARED,
    AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM, AUDCLNT_STREAMFLAGS_EVENTCALLBACK,
    AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, AUDCLNT_STREAMOPTIONS_RAW, AudioCategory_Other,
    AudioClientProperties, IAudioClient3, IAudioRenderClient, IMMDevice, IMMDeviceEnumerator,
    MMDeviceEnumerator, WAVEFORMATEX, WAVEFORMATEXTENSIBLE, eConsole, eRender,
};
use windows::Win32::Media::KernelStreaming::WAVE_FORMAT_EXTENSIBLE;
use windows::Win32::Media::Multimedia::{KSDATAFORMAT_SUBTYPE_IEEE_FLOAT, WAVE_FORMAT_IEEE_FLOAT};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree};
use windows::Win32::System::Threading::{CreateEventW, SetEvent, WaitForMultipleObjects};
use windows::core::Owned;

/// Longer than any audio step. No signal for this long means the device is gone.
const NO_SIGNAL_MS: u32 = 2_000;

/// How many extra streams there are for sounds that start in the middle of a step.
const EXTRA_LANES: usize = 2;

/// The default speakers, with several streams ("lanes") that Windows plays together.
///
/// Windows takes sound in steps, and what was written can't be changed. The main lane
/// is written at the start of each step, which leaves the most time on a busy PC. A key
/// pressed later in that step starts in an empty extra lane, so it doesn't have to wait
/// for the next step.
pub struct Output {
    /// The first one is the main lane.
    lanes: Vec<Lane>,
}

impl Output {
    /// Opens the default speakers or headphones with the shortest delay they allow.
    ///
    /// Call it on a thread where COM is set up.
    pub fn open() -> Result<Self> {
        // SAFETY: COM is set up on this thread, and `MMDeviceEnumerator` has this interface.
        let devices: IMMDeviceEnumerator =
            unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
                .context("Windows audio isn't available")?;
        // SAFETY: `devices` is a valid COM object.
        let device = unsafe { devices.GetDefaultAudioEndpoint(eRender, eConsole) }
            .context("no speakers or headphones found")?;
        let main = Lane::open(&device)?;
        // With a longer lead, lanes would play at different times. Those steps are short anyway.
        let extra = if main.lead == main.step {
            EXTRA_LANES
        } else {
            0
        };
        let mut lanes = vec![main];
        for _ in 0..extra {
            lanes.push(Lane::open(&device)?);
        }
        Ok(Self { lanes })
    }

    pub fn channels(&self) -> usize {
        self.lanes[0].channels
    }

    pub fn lanes(&self) -> usize {
        self.lanes.len()
    }

    /// How often Windows takes sound, in nanoseconds.
    pub fn step_ns(&self) -> u64 {
        u64::from(self.lanes[0].step) * 1_000_000_000 / u64::from(SAMPLE_RATE)
    }

    /// Waits until a new step starts or `wake` is set.
    pub fn wait(&self, wake: &Wake) -> Result<()> {
        // SAFETY: both events are valid for as long as they are borrowed here.
        let signal = unsafe {
            WaitForMultipleObjects(&[*self.lanes[0].ready, *wake.0], false, NO_SIGNAL_MS)
        };
        if signal == WAIT_TIMEOUT || signal == WAIT_FAILED {
            bail!("the audio device stopped responding");
        }
        Ok(())
    }

    /// Whether Windows took everything that was written to this lane.
    pub fn is_empty(&self, lane: usize) -> Result<bool> {
        Ok(self.lanes[lane].waiting()? == 0)
    }

    /// Whether this lane can be written now.
    pub fn has_room(&self, lane: usize) -> Result<bool> {
        Ok(self.lanes[lane].waiting()? < self.lanes[lane].lead)
    }

    /// Lets `fill` write the next step of this lane.
    pub fn write(&self, lane: usize, fill: impl FnOnce(&mut [f32])) -> Result<()> {
        self.lanes[lane].write(fill)
    }
}

/// One stream to the speakers.
struct Lane {
    client: IAudioClient3,
    speaker: IAudioRenderClient,
    ready: Owned<HANDLE>,
    channels: usize,
    /// Windows takes this many samples at a time.
    step: u32,
    /// How many samples to keep waiting in the buffer. Fewer means less delay.
    lead: u32,
}

impl Lane {
    fn open(device: &IMMDevice) -> Result<Self> {
        let activate = || -> Result<IAudioClient3> {
            // SAFETY: `device` is a valid COM object.
            let client: IAudioClient3 = unsafe { device.Activate(CLSCTX_ALL, None) }
                .context("couldn't open the audio device")?;
            skip_driver_effects(&client);
            Ok(client)
        };

        let client = activate()?;
        let (client, channels, step) = match start_low_latency(&client)? {
            Some((channels, step)) => (client, channels, step),
            // A client that failed to start can't be used again.
            None => {
                let client = activate()?;
                let (channels, step) = start_normal(&client)?;
                (client, channels, step)
            }
        };

        // SAFETY: no name and default security are allowed.
        let ready = unsafe { Owned::new(CreateEventW(None, false, false, None)?) };
        // SAFETY: the client was started above, and `ready` lives as long as the client.
        unsafe {
            client.SetEventHandle(*ready)?;
            let speaker: IAudioRenderClient = client.GetService()?;
            let lead = lead(step).min(client.GetBufferSize()?);
            client.Start()?;
            Ok(Self {
                client,
                speaker,
                ready,
                channels,
                step,
                lead,
            })
        }
    }

    /// How many samples Windows hasn't taken yet.
    fn waiting(&self) -> Result<u32> {
        // SAFETY: the stream is running.
        Ok(unsafe { self.client.GetCurrentPadding()? })
    }

    fn write(&self, fill: impl FnOnce(&mut [f32])) -> Result<()> {
        let frames = self.lead.saturating_sub(self.waiting()?);
        if frames == 0 {
            return Ok(());
        }
        // SAFETY: the stream is running, so its buffer can be asked for and handed back.
        // Windows gives room for `frames` frames of `channels` 32-bit floats each.
        unsafe {
            let buffer = self.speaker.GetBuffer(frames)?.cast::<f32>();
            let length = frames as usize * self.channels;
            fill(std::slice::from_raw_parts_mut(buffer, length));
            self.speaker.ReleaseBuffer(frames, 0)?;
        }
        Ok(())
    }
}

/// Lets the key thread wake the audio thread right away.
pub struct Wake(Owned<HANDLE>);

// SAFETY: Windows events may be used from any thread, and this one is closed only once.
unsafe impl Send for Wake {}
// SAFETY: see above.
unsafe impl Sync for Wake {}

impl Wake {
    pub fn new() -> Result<Self> {
        // SAFETY: no name and default security are allowed.
        Ok(Self(unsafe {
            Owned::new(CreateEventW(None, false, false, None)?)
        }))
    }

    pub fn wake(&self) {
        // SAFETY: the event is valid for as long as `self` exists.
        let _ = unsafe { SetEvent(*self.0) };
    }
}

/// Asks Windows to leave our sound alone. Only Klybbi's own sound is affected.
///
/// Speaker effects from the driver can be slow. On a Realtek laptop they added 52 ms,
/// measured with a test sound. Devices that don't allow this still work, only later.
fn skip_driver_effects(client: &IAudioClient3) {
    let properties = AudioClientProperties {
        cbSize: size_of::<AudioClientProperties>() as u32,
        bIsOffload: false.into(),
        eCategory: AudioCategory_Other,
        Options: AUDCLNT_STREAMOPTIONS_RAW,
    };
    // SAFETY: `client` hasn't started yet, and `properties` is complete with its own size.
    let _ = unsafe { client.SetClientProperties(&raw const properties) };
}

/// With very short steps, one step of spare time isn't enough on a busy PC.
fn lead(step: u32) -> u32 {
    if step < SAMPLE_RATE / 200 {
        step * 2
    } else {
        step
    }
}

/// Uses the shortest step the device allows. `None` if this device can't do it.
fn start_low_latency(client: &IAudioClient3) -> Result<Option<(usize, u32)>> {
    // SAFETY: `client` is new. The format comes from Windows, is only read, and is freed once.
    unsafe {
        let format = client.GetMixFormat().context("no audio format")?;
        let result = (|| {
            if !is_our_format(format) {
                return Ok(None);
            }
            let (mut normal, mut unit, mut shortest, mut longest) = (0, 0, 0, 0);
            client.GetSharedModeEnginePeriod(
                format,
                &raw mut normal,
                &raw mut unit,
                &raw mut shortest,
                &raw mut longest,
            )?;
            let channels = usize::from((*format).nChannels);
            let start = |step| {
                client.InitializeSharedAudioStream(
                    AUDCLNT_STREAMFLAGS_EVENTCALLBACK,
                    step,
                    format,
                    None,
                )
            };
            match start(shortest) {
                Ok(()) => Ok(Some((channels, shortest))),
                // Another app already chose a step, so everyone has to use that one.
                Err(error) if error.code() == AUDCLNT_E_ENGINE_PERIODICITY_LOCKED => {
                    let (mut current_format, mut step) = (std::ptr::null_mut(), 0);
                    client
                        .GetCurrentSharedModeEnginePeriod(&raw mut current_format, &raw mut step)?;
                    CoTaskMemFree(Some(current_format.cast()));
                    Ok(start(step).is_ok().then_some((channels, step)))
                }
                Err(_) => Ok(None),
            }
        })();
        CoTaskMemFree(Some(format.cast()));
        result
    }
}

/// Works on every device, because Windows converts the sound. It has a longer delay.
fn start_normal(client: &IAudioClient3) -> Result<(usize, u32)> {
    const CHANNELS: u16 = 2;
    const FRAME_BYTES: u16 = CHANNELS * 4;
    let format = WAVEFORMATEX {
        wFormatTag: WAVE_FORMAT_IEEE_FLOAT as u16,
        nChannels: CHANNELS,
        nSamplesPerSec: SAMPLE_RATE,
        nAvgBytesPerSec: SAMPLE_RATE * u32::from(FRAME_BYTES),
        nBlockAlign: FRAME_BYTES,
        wBitsPerSample: 32,
        cbSize: 0,
    };
    let mut step_100ns = 0;
    // SAFETY: `client` is new, and `format` is a complete format that Windows only reads.
    unsafe {
        client.Initialize(
            AUDCLNT_SHAREMODE_SHARED,
            AUDCLNT_STREAMFLAGS_EVENTCALLBACK
                | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM
                | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY,
            0,
            0,
            &raw const format,
            None,
        )?;
        client.GetDevicePeriod(Some(&raw mut step_100ns), None)?;
    }
    let step = u64::try_from(step_100ns).unwrap_or(0) * u64::from(SAMPLE_RATE) / 10_000_000;
    Ok((usize::from(CHANNELS), u32::try_from(step)?.max(1)))
}

/// 48 kHz with 32-bit float samples, the same as our sounds.
///
/// # Safety
///
/// `format` must point to a format from Windows.
unsafe fn is_our_format(format: *const WAVEFORMATEX) -> bool {
    // SAFETY: promised by the caller. The longer struct is only read when Windows says it is one.
    // Both structs are packed, so the fields are copied out.
    unsafe {
        let WAVEFORMATEX {
            wFormatTag: tag,
            nSamplesPerSec: rate,
            wBitsPerSample: bits,
            ..
        } = *format;
        let float = if u32::from(tag) == WAVE_FORMAT_EXTENSIBLE {
            let kind = (*format.cast::<WAVEFORMATEXTENSIBLE>()).SubFormat;
            kind == KSDATAFORMAT_SUBTYPE_IEEE_FLOAT
        } else {
            u32::from(tag) == WAVE_FORMAT_IEEE_FLOAT
        };
        float && rate == SAMPLE_RATE && bits == 32
    }
}

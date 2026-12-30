//! The app's audio session, on the platforms that have one (iOS).
//!
//! iOS wants an app to say what its sound is for (the session's category) and to activate the session
//! before an output unit starts. lumen plays a Host's desktop sound, so it asks for the playback category
//! (heard with the ring/silent switch on silent, like a video player) at 48 kHz, the rate of the stream.
//! Then it checks that the system's audio output starts at all, with a silent audio queue. When the session
//! cannot be activated or that check fails, [`prepare`] says so and the output is not started: a RemoteIO unit
//! started on a system whose audio output does not run aborts the app inside AudioToolbox after an RPC
//! timeout (B12, seen in the iOS Simulator on a Mac whose own sound output did not run). The Stream then goes
//! on without sound.
//!
//! Other platforms have no session; [`prepare`] does nothing there.

use crate::AudioError;
use crate::interruption::Interruption;

/// Sets up and activates the audio session for playback. Called before each output device is opened.
pub fn prepare() -> Result<(), AudioError> {
    imp::prepare()
}

/// Gives the audio session back once the output is closed, so other apps' sound can resume.
pub fn release() {
    imp::release()
}

/// Calls `on_event` when the system takes the audio session away (Siri, a phone call) and when it gives it back,
/// until the returned [`Watch`] is dropped. It is called on a thread of the system's and must not block.
pub fn watch(on_event: impl Fn(Interruption) + Send + Sync + 'static) -> Watch {
    Watch {
        _imp: imp::Watch::new(on_event),
    }
}

/// See [`watch`].
pub struct Watch {
    _imp: imp::Watch,
}

#[cfg(target_os = "ios")]
mod imp {
    pub fn release() {
        // SAFETY: as in `prepare`.
        unsafe {
            if let Err(e) = AVAudioSession::sharedInstance().setActive_error(false) {
                tracing::debug!(
                    "audio session not deactivated: {}",
                    e.localizedDescription()
                );
            }
        }
    }

    use std::ptr::NonNull;

    use block2::RcBlock;
    use objc2::rc::Retained;
    use objc2::runtime::{NSObjectProtocol, ProtocolObject};
    use objc2_avf_audio::{
        AVAudioSession, AVAudioSessionCategoryPlayback, AVAudioSessionInterruptionNotification,
        AVAudioSessionInterruptionOptionKey, AVAudioSessionInterruptionOptions,
        AVAudioSessionInterruptionType, AVAudioSessionInterruptionTypeKey,
    };
    use objc2_foundation::{NSNotification, NSNotificationCenter, NSNumber, NSString};

    use crate::interruption::Interruption;
    use crate::{AudioError, SAMPLE_RATE};

    /// The notification center's observer; removed when this is dropped.
    pub struct Watch(Option<Retained<ProtocolObject<dyn NSObjectProtocol>>>);

    impl Watch {
        pub fn new(on_event: impl Fn(Interruption) + Send + Sync + 'static) -> Self {
            // SAFETY: a constant of AVFAudio's, set before any code of ours runs.
            let Some(name) = (unsafe { AVAudioSessionInterruptionNotification }) else {
                return Watch(None);
            };
            let block = RcBlock::new(move |n: NonNull<NSNotification>| {
                // SAFETY: the notification center passes a notification that lives for this call.
                if let Some(event) = event(unsafe { n.as_ref() }) {
                    on_event(event);
                }
            });
            // SAFETY: the block is Send and Sync, as its closure is; with no queue it runs on the posting thread.
            let observer =
                unsafe {
                    NSNotificationCenter::defaultCenter()
                        .addObserverForName_object_queue_usingBlock(Some(name), None, None, &block)
                };
            Watch(Some(observer))
        }
    }

    impl Drop for Watch {
        fn drop(&mut self) {
            if let Some(observer) = self.0.take() {
                // SAFETY: the observer that the notification center gave out in `new`.
                unsafe {
                    NSNotificationCenter::defaultCenter().removeObserver((*observer).as_ref());
                }
            }
        }
    }

    /// What an interruption notification says.
    fn event(notification: &NSNotification) -> Option<Interruption> {
        let info = notification.userInfo()?;
        let number = |key: Option<&'static NSString>| {
            let value = info.objectForKey(key?)?;
            Some(value.downcast_ref::<NSNumber>()?.unsignedIntegerValue())
        };
        // SAFETY: constants of AVFAudio's, as above.
        let (kind, options) = unsafe {
            (
                number(AVAudioSessionInterruptionTypeKey)?,
                number(AVAudioSessionInterruptionOptionKey),
            )
        };
        if kind == AVAudioSessionInterruptionType::Began.0 {
            Some(Interruption::Began)
        } else {
            let resume = AVAudioSessionInterruptionOptions::ShouldResume.0;
            Some(Interruption::Ended {
                should_resume: options.unwrap_or(0) & resume != 0,
            })
        }
    }

    pub fn prepare() -> Result<(), AudioError> {
        // SAFETY: the shared session is a process-wide singleton, and its setters may be called from any
        // thread; each call returns an NSError instead of throwing.
        unsafe {
            let session = AVAudioSession::sharedInstance();
            let playback = AVAudioSessionCategoryPlayback.ok_or_else(|| {
                AudioError::Device("this iOS has no playback audio session category".into())
            })?;
            session.setCategory_error(playback).map_err(|e| {
                AudioError::Device(format!(
                    "audio session category not set: {}",
                    e.localizedDescription()
                ))
            })?;
            // Only a wish: the session may keep another rate, and cpal then reports that one.
            if let Err(e) = session.setPreferredSampleRate_error(f64::from(SAMPLE_RATE)) {
                tracing::debug!(
                    "audio session kept its sample rate: {}",
                    e.localizedDescription()
                );
            }
            session.setActive_error(true).map_err(|e| {
                AudioError::Device(format!(
                    "audio session not activated: {}",
                    e.localizedDescription()
                ))
            })?;
        }
        output_starts()
    }

    /// Starts and stops a silent audio queue, to learn whether the system can run audio output at all.
    ///
    /// When it cannot (the iOS Simulator on a Mac whose own audio output does not run), the RemoteIO unit
    /// that cpal starts next aborts the app after an RPC timeout, while an audio queue returns an error.
    /// On a working system this takes a few milliseconds.
    fn output_starts() -> Result<(), AudioError> {
        use std::ffi::c_void;
        use std::ptr::{self, NonNull};

        use objc2_audio_toolbox::{
            AudioQueueBufferRef, AudioQueueDispose, AudioQueueNewOutput, AudioQueueRef,
            AudioQueueStart, AudioQueueStop,
        };
        use objc2_core_audio_types::{
            AudioStreamBasicDescription, kAudioFormatFlagIsFloat, kAudioFormatFlagIsPacked,
            kAudioFormatLinearPCM,
        };

        /// No buffer is ever queued, so this is never called with work to do.
        unsafe extern "C-unwind" fn no_buffers(
            _: *mut c_void,
            _: AudioQueueRef,
            _: AudioQueueBufferRef,
        ) {
        }

        let mut format = AudioStreamBasicDescription {
            mSampleRate: f64::from(SAMPLE_RATE),
            mFormatID: kAudioFormatLinearPCM,
            mFormatFlags: kAudioFormatFlagIsFloat | kAudioFormatFlagIsPacked,
            mBytesPerPacket: 8,
            mFramesPerPacket: 1,
            mBytesPerFrame: 8,
            mChannelsPerFrame: 2,
            mBitsPerChannel: 32,
            mReserved: 0,
        };
        let mut queue: AudioQueueRef = ptr::null_mut();
        // SAFETY: the format and the out pointer are valid locals; the callback has the right signature
        // and touches nothing; no run loop is given, so the queue calls it on its own thread.
        let status = unsafe {
            AudioQueueNewOutput(
                NonNull::from(&mut format),
                Some(no_buffers),
                ptr::null_mut(),
                None,
                None,
                0,
                NonNull::from(&mut queue),
            )
        };
        if status != 0 || queue.is_null() {
            return Err(AudioError::Device(format!(
                "audio output check: no audio queue (OSStatus {status})"
            )));
        }
        // SAFETY: `queue` was just made and is disposed of here, once.
        let started = unsafe { AudioQueueStart(queue, ptr::null()) };
        unsafe {
            AudioQueueStop(queue, true);
            AudioQueueDispose(queue, true);
        }
        if started != 0 {
            return Err(AudioError::Device(format!(
                "the system's audio output does not start (OSStatus {started}); playing no sound"
            )));
        }
        Ok(())
    }
}

#[cfg(not(target_os = "ios"))]
mod imp {
    use crate::AudioError;
    use crate::interruption::Interruption;

    pub struct Watch;

    impl Watch {
        pub fn new(_: impl Fn(Interruption) + Send + Sync + 'static) -> Self {
            Watch
        }
    }

    pub fn prepare() -> Result<(), AudioError> {
        Ok(())
    }

    pub fn release() {}
}

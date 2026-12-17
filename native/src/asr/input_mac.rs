//! Private Core Audio system taps share the PCM path with the microphone.
use super::*;
use std::ffi::{c_char, c_void, CStr, CString};

type Sink = unsafe extern "C" fn(*mut c_void, *const f32, usize, u32);
unsafe extern "C" {
    fn mc_system_start(name: *const c_char, context: *mut c_void, sink: Sink) -> *mut c_void;
    fn mc_system_stop(handle: *mut c_void);
    fn mc_mic_allowed() -> bool;
    fn mc_device_names(
        mic: bool,
        context: *mut c_void,
        receive: unsafe extern "C" fn(*mut c_void, *const c_char),
    );
}
pub(super) fn device_names(mic: bool) -> Vec<String> {
    unsafe extern "C" fn collect(context: *mut c_void, name: *const c_char) {
        // Swift iterates synchronously. Copy each borrowed UTF-8 name before returning.
        let names = unsafe { &mut *context.cast::<Vec<String>>() };
        if let Ok(name) = unsafe { CStr::from_ptr(name) }.to_str() {
            names.push(name.to_owned());
        }
    }
    let mut names = Vec::new();
    unsafe { mc_device_names(mic, std::ptr::from_mut(&mut names).cast(), collect) };
    names
}
pub(super) fn mic_allowed() -> bool {
    unsafe { mc_mic_allowed() }
}
pub(super) enum Capture {
    Mic(cpal::Stream),
    System(Tap),
}
impl Capture {
    pub(super) fn play(&self) -> Result<(), String> {
        match self {
            Self::Mic(s) => s.play().map_err(|_| LOST.to_owned()),
            Self::System(tap) if !tap.handle.is_null() => Ok(()),
            _ => Err(LOST.to_owned()),
        }
    }
}
struct Callback {
    tx: SyncSender<Packet>,
    fail: SyncSender<&'static str>,
    stop: Stop,
    converter: Option<Mono>,
}
unsafe extern "C" fn receive(context: *mut c_void, data: *const f32, len: usize, rate: u32) {
    // The tap has one serial callback queue and is drained before drop.
    let cb = &mut *context.cast::<Callback>();
    if cb.stop.load(Ordering::Relaxed) {
        return;
    }
    if data.is_null() || rate == 0 {
        let _ = cb.fail.try_send(LOST);
        return;
    }
    let mono = cb.converter.get_or_insert_with(|| Mono::new(rate));
    let end = now();
    let mut samples = Vec::with_capacity((len * HZ as usize).div_ceil(rate as usize));
    for &value in std::slice::from_raw_parts(data, len) {
        mono.push(
            if value.is_finite() {
                value.clamp(-1., 1.)
            } else {
                0.
            },
            &mut samples,
        );
    }
    if !samples.is_empty()
        && matches!(
            cb.tx.try_send(Packet { samples, end }),
            Err(TrySendError::Full(_))
        )
    {
        let _ = cb.fail.try_send(METER_OVERRUN);
    }
}
pub(super) struct Tap {
    handle: *mut c_void,
    context: *mut Callback,
}
impl Drop for Tap {
    fn drop(&mut self) {
        unsafe {
            mc_system_stop(self.handle);
            drop(Box::from_raw(self.context));
        }
    }
}
pub(super) fn open_system(
    output: &str,
    tx: SyncSender<Packet>,
    fail: SyncSender<&'static str>,
    stop: Stop,
) -> Result<Capture, String> {
    let name = CString::new(output).map_err(|_| MISSING)?;
    let context = Box::into_raw(Box::new(Callback {
        tx,
        fail,
        stop,
        converter: None,
    }));
    let handle = unsafe { mc_system_start(name.as_ptr(), context.cast(), receive) };
    if handle.is_null() {
        unsafe {
            drop(Box::from_raw(context));
        }
        return Err("请检查播放设备和系统音频录制权限 · Check output and System Audio Recording permission.".into());
    }
    Ok(Capture::System(Tap { handle, context }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn settings_enumerate_names_without_internal_taps_or_empty_choices() {
        for mic in [false, true] {
            let list = super::super::names(mic);
            assert!(list
                .iter()
                .all(|s| !s.trim().is_empty() && s != "MeetingCopilot Internal Tap"));
        }
    }
    #[test]
    fn system_callback_converts_to_speech_rate_without_accessing_a_device() {
        let (tx, rx) = mpsc::sync_channel(2);
        let (fail, errors) = mpsc::sync_channel(2);
        let mut state = Callback {
            tx,
            fail,
            stop: Default::default(),
            converter: None,
        };
        let context = std::ptr::from_mut(&mut state).cast();
        let samples = [0.25; 480];
        unsafe {
            receive(context, samples.as_ptr(), samples.len(), 48000);
        }
        let p = rx.try_recv().unwrap();
        assert_eq!(p.samples.len(), 160);
        assert!(p.samples.iter().all(|x| (*x - 0.25).abs() < 0.00001));
        state.stop.store(true, Ordering::Release);
        unsafe {
            receive(context, samples.as_ptr(), samples.len(), 48000);
        }
        assert!(rx.try_recv().is_err() && errors.try_recv().is_err());
    }
}

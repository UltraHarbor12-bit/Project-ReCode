//! Low-latency native Android AAudio output (`libaaudio.so`, API 26+).
//! Lock-free SPSC ring buffer (zero mutex contention with the real-time audio callback)
//! with linear interpolation and gentle adaptive drift control.

use std::cell::UnsafeCell;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;

const CONSOLE_RATE: f64 = 32_728.0;
const RING_CAP: usize = 16_384; // power of two (~500 ms max capacity)
const RING_MASK: usize = RING_CAP - 1;
const TARGET_SAMPLES: usize = 2560; // ~78 ms cushion against mobile frame jitter

struct LockFreeRing {
    buf: Box<[UnsafeCell<[i16; 2]>]>,
    write: AtomicUsize,
    read: AtomicUsize,
    muted: AtomicBool,
    /// Consumer-only resampler state (only touched by the single AAudio callback thread)
    consumer: UnsafeCell<ConsumerState>,
}

struct ConsumerState {
    fraction: f64,
    step: f64,
    last: [i16; 2],
}

unsafe impl Sync for LockFreeRing {}
unsafe impl Send for LockFreeRing {}

impl LockFreeRing {
    fn new(output_rate: i32) -> Self {
        let buf: Vec<UnsafeCell<[i16; 2]>> = (0..RING_CAP).map(|_| UnsafeCell::new([0, 0])).collect();
        Self {
            buf: buf.into_boxed_slice(),
            write: AtomicUsize::new(0),
            read: AtomicUsize::new(0),
            muted: AtomicBool::new(false),
            consumer: UnsafeCell::new(ConsumerState {
                fraction: 0.0,
                step: CONSOLE_RATE / (output_rate.max(8000) as f64),
                last: [0, 0],
            }),
        }
    }

    /// Producer side (called from `recode-emu` thread).
    fn push(&self, samples: &[[i16; 2]]) {
        if samples.is_empty() || self.muted.load(Ordering::Relaxed) {
            return;
        }
        let mut w = self.write.load(Ordering::Relaxed);
        let r = self.read.load(Ordering::Acquire);
        let mut free = (RING_CAP - 1).saturating_sub(w.wrapping_sub(r));
        // If producer is far ahead (e.g. fast-forward), skip oldest incoming excess rather than colliding with consumer
        let slice = if samples.len() > free {
            &samples[samples.len() - free..]
        } else {
            samples
        };
        for &s in slice {
            if free == 0 {
                break;
            }
            unsafe {
                *self.buf[w & RING_MASK].get() = s;
            }
            w = w.wrapping_add(1);
            free -= 1;
        }
        self.write.store(w, Ordering::Release);
    }

    /// Consumer side (called ONLY from the single real-time AAudio callback thread).
    #[inline]
    unsafe fn fill_output(&self, out: &mut [i16]) {
        let cs = &mut *self.consumer.get();
        if self.muted.load(Ordering::Relaxed) {
            // Drain ring while muted so resuming starts fresh
            let w = self.write.load(Ordering::Acquire);
            self.read.store(w, Ordering::Release);
            cs.fraction = 0.0;
            for frame in out.chunks_exact_mut(2) {
                cs.last[0] = ((cs.last[0] as i32 * 248) >> 8) as i16;
                cs.last[1] = ((cs.last[1] as i32 * 248) >> 8) as i16;
                frame[0] = cs.last[0];
                frame[1] = cs.last[1];
            }
            return;
        }

        let w = self.write.load(Ordering::Acquire);
        let mut r = self.read.load(Ordering::Relaxed);
        let mut avail = w.wrapping_sub(r);

        // Compute gentle pitch/drift step once per callback burst
        let err = (avail as f64 - TARGET_SAMPLES as f64) / (TARGET_SAMPLES as f64);
        let step = cs.step * (1.0 + err.clamp(-1.0, 1.0) * 0.006);

        for frame in out.chunks_exact_mut(2) {
            if avail < 2 {
                // Smooth exponential decay avoids audible pops on rare underrun
                cs.last[0] = ((cs.last[0] as i32 * 250) >> 8) as i16;
                cs.last[1] = ((cs.last[1] as i32 * 250) >> 8) as i16;
                frame[0] = cs.last[0];
                frame[1] = cs.last[1];
                continue;
            }
            let a = *self.buf[r & RING_MASK].get();
            let b = *self.buf[(r.wrapping_add(1)) & RING_MASK].get();
            let t = cs.fraction as f32;
            let l = (a[0] as f32 + (b[0] as f32 - a[0] as f32) * t) as i16;
            let rr = (a[1] as f32 + (b[1] as f32 - a[1] as f32) * t) as i16;
            cs.last = [l, rr];
            frame[0] = l;
            frame[1] = rr;

            cs.fraction += step;
            while cs.fraction >= 1.0 && avail > 1 {
                r = r.wrapping_add(1);
                avail -= 1;
                cs.fraction -= 1.0;
            }
        }
        self.read.store(r, Ordering::Release);
    }
}

#[cfg(target_os = "android")]
mod ffi {
    use std::ffi::c_void;

    pub type AAudioStreamBuilder = c_void;
    pub type AAudioStream = c_void;
    pub type AAudioResult = i32;
    pub type DataCallback = extern "C" fn(
        stream: *mut AAudioStream,
        user_data: *mut c_void,
        audio_data: *mut c_void,
        num_frames: i32,
    ) -> i32;

    pub const AAUDIO_OK: i32 = 0;
    pub const AAUDIO_DIRECTION_OUTPUT: i32 = 0;
    pub const AAUDIO_SHARING_MODE_SHARED: i32 = 1;
    pub const AAUDIO_FORMAT_PCM_I16: i32 = 1;
    pub const AAUDIO_PERFORMANCE_MODE_LOW_LATENCY: i32 = 12;
    pub const AAUDIO_CALLBACK_RESULT_CONTINUE: i32 = 0;

    #[link(name = "aaudio")]
    extern "C" {
        pub fn AAudio_createStreamBuilder(builder: *mut *mut AAudioStreamBuilder) -> AAudioResult;
        pub fn AAudioStreamBuilder_setDirection(b: *mut AAudioStreamBuilder, dir: i32);
        pub fn AAudioStreamBuilder_setSharingMode(b: *mut AAudioStreamBuilder, mode: i32);
        pub fn AAudioStreamBuilder_setSampleRate(b: *mut AAudioStreamBuilder, rate: i32);
        pub fn AAudioStreamBuilder_setChannelCount(b: *mut AAudioStreamBuilder, ch: i32);
        pub fn AAudioStreamBuilder_setFormat(b: *mut AAudioStreamBuilder, fmt: i32);
        pub fn AAudioStreamBuilder_setPerformanceMode(b: *mut AAudioStreamBuilder, mode: i32);
        pub fn AAudioStreamBuilder_setDataCallback(
            b: *mut AAudioStreamBuilder,
            cb: DataCallback,
            user_data: *mut c_void,
        );
        pub fn AAudioStreamBuilder_openStream(
            b: *mut AAudioStreamBuilder,
            stream: *mut *mut AAudioStream,
        ) -> AAudioResult;
        pub fn AAudioStreamBuilder_delete(b: *mut AAudioStreamBuilder) -> AAudioResult;
        pub fn AAudioStream_getSampleRate(stream: *mut AAudioStream) -> i32;
        pub fn AAudioStream_requestStart(stream: *mut AAudioStream) -> AAudioResult;
        pub fn AAudioStream_requestPause(stream: *mut AAudioStream) -> AAudioResult;
        pub fn AAudioStream_close(stream: *mut AAudioStream) -> AAudioResult;
    }
}

#[cfg(target_os = "android")]
extern "C" fn aaudio_callback(
    _stream: *mut ffi::AAudioStream,
    user_data: *mut c_void,
    audio_data: *mut c_void,
    num_frames: i32,
) -> i32 {
    if user_data.is_null() || audio_data.is_null() || num_frames <= 0 {
        return ffi::AAUDIO_CALLBACK_RESULT_CONTINUE;
    }
    unsafe {
        let ring = &*(user_data as *const LockFreeRing);
        let out = std::slice::from_raw_parts_mut(audio_data as *mut i16, (num_frames as usize) * 2);
        ring.fill_output(out);
    }
    ffi::AAUDIO_CALLBACK_RESULT_CONTINUE
}

pub struct AndroidAudio {
    ring: Arc<LockFreeRing>,
    #[cfg(target_os = "android")]
    stream: *mut ffi::AAudioStream,
    #[cfg(target_os = "android")]
    _raw_ring_ptr: *const LockFreeRing,
}

unsafe impl Send for AndroidAudio {}

impl AndroidAudio {
    #[cfg(target_os = "android")]
    pub fn open() -> Option<Self> {
        let ring = Arc::new(LockFreeRing::new(48_000));
        let raw_ptr = Arc::into_raw(Arc::clone(&ring));

        let mut builder: *mut ffi::AAudioStreamBuilder = std::ptr::null_mut();
        let mut stream: *mut ffi::AAudioStream = std::ptr::null_mut();
        unsafe {
            if ffi::AAudio_createStreamBuilder(&mut builder) != ffi::AAUDIO_OK || builder.is_null() {
                drop(Arc::from_raw(raw_ptr));
                return None;
            }
            ffi::AAudioStreamBuilder_setDirection(builder, ffi::AAUDIO_DIRECTION_OUTPUT);
            ffi::AAudioStreamBuilder_setSharingMode(builder, ffi::AAUDIO_SHARING_MODE_SHARED);
            ffi::AAudioStreamBuilder_setSampleRate(builder, 48_000);
            ffi::AAudioStreamBuilder_setChannelCount(builder, 2);
            ffi::AAudioStreamBuilder_setFormat(builder, ffi::AAUDIO_FORMAT_PCM_I16);
            ffi::AAudioStreamBuilder_setPerformanceMode(builder, ffi::AAUDIO_PERFORMANCE_MODE_LOW_LATENCY);
            ffi::AAudioStreamBuilder_setDataCallback(builder, aaudio_callback, raw_ptr as *mut c_void);

            let open_res = ffi::AAudioStreamBuilder_openStream(builder, &mut stream);
            ffi::AAudioStreamBuilder_delete(builder);
            if open_res != ffi::AAUDIO_OK || stream.is_null() {
                drop(Arc::from_raw(raw_ptr));
                log::warn!("AAudio openStream failed: {open_res}");
                return None;
            }

            let actual_rate = ffi::AAudioStream_getSampleRate(stream);
            // Stream has not started yet, so consumer state is exclusively owned here
            (*ring.consumer.get()).step = CONSOLE_RATE / (actual_rate.max(8000) as f64);
            let _ = ffi::AAudioStream_requestStart(stream);
            log::info!("AAudio lock-free stream started at {actual_rate} Hz");
        }

        Some(Self {
            ring,
            stream,
            _raw_ring_ptr: raw_ptr,
        })
    }

    #[cfg(not(target_os = "android"))]
    pub fn open() -> Option<Self> {
        Some(Self {
            ring: Arc::new(LockFreeRing::new(48_000)),
        })
    }

    pub fn push(&self, samples: &[[i16; 2]]) {
        self.ring.push(samples);
    }

    pub fn set_paused(&self, paused: bool) {
        self.ring.muted.store(paused, Ordering::Release);
        #[cfg(target_os = "android")]
        unsafe {
            if !self.stream.is_null() {
                if paused {
                    ffi::AAudioStream_requestPause(self.stream);
                } else {
                    ffi::AAudioStream_requestStart(self.stream);
                }
            }
        }
    }
}

impl Drop for AndroidAudio {
    fn drop(&mut self) {
        #[cfg(target_os = "android")]
        unsafe {
            if !self.stream.is_null() {
                ffi::AAudioStream_close(self.stream);
                self.stream = std::ptr::null_mut();
            }
            if !self._raw_ring_ptr.is_null() {
                drop(Arc::from_raw(self._raw_ring_ptr));
                self._raw_ring_ptr = std::ptr::null();
            }
        }
    }
}

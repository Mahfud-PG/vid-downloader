use std::path::Path;

type TestFn = unsafe extern "system" fn() -> i32;
type SpeakFn = unsafe extern "system" fn(*const u16) -> i32;

/// NVDA controller client wrapper (nvdaControllerClient64.dll from the bundled mpv tools).
pub struct Speech {
    _lib: Option<libloading::Library>,
    test: Option<TestFn>,
    speak_fn: Option<SpeakFn>,
}

impl Speech {
    pub fn load(dll: Option<&Path>) -> Self {
        let Some(path) = dll else {
            return Self {
                _lib: None,
                test: None,
                speak_fn: None,
            };
        };
        unsafe {
            if let Ok(lib) = libloading::Library::new(path) {
                let test = lib
                    .get::<TestFn>(b"nvdaController_testIfRunning\0")
                    .ok()
                    .map(|s| *s);
                let speak_fn = lib
                    .get::<SpeakFn>(b"nvdaController_speakText\0")
                    .ok()
                    .map(|s| *s);
                if test.is_some() && speak_fn.is_some() {
                    return Self {
                        _lib: Some(lib),
                        test,
                        speak_fn,
                    };
                }
            }
        }
        Self {
            _lib: None,
            test: None,
            speak_fn: None,
        }
    }

    pub fn available(&self) -> bool {
        self.test.is_some() && self.speak_fn.is_some()
    }

    pub fn speak(&self, text: &str) {
        if text.is_empty() {
            return;
        }
        if let (Some(test), Some(speak_fn)) = (self.test, self.speak_fn) {
            unsafe {
                if test() == 0 {
                    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
                    speak_fn(wide.as_ptr());
                }
            }
        }
    }
}

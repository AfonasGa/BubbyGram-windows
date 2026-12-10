use libloading::Library;
use serde_json::Value;
use std::{
    ffi::{CStr, CString, c_char, c_void},
    path::Path,
    ptr::NonNull,
};

type Create = unsafe extern "C" fn() -> *mut c_void;
type Send = unsafe extern "C" fn(*mut c_void, *const c_char);
type Receive = unsafe extern "C" fn(*mut c_void, f64) -> *const c_char;
type Destroy = unsafe extern "C" fn(*mut c_void);

pub struct Telegram {
    client: NonNull<c_void>,
    send: Send,
    receive: Receive,
    destroy: Destroy,
    _library: Library,
}

impl Telegram {
    pub fn open(path: &Path) -> Result<Self, Box<dyn std::error::Error>> {
        let path = path.canonicalize()?;
        // Restrict dependency lookup to the TDLib folder and System32.
        #[cfg(windows)]
        let library: Library = unsafe {
            use libloading::os::windows::{
                LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, LOAD_LIBRARY_SEARCH_SYSTEM32,
            };
            libloading::os::windows::Library::load_with_flags(
                path,
                LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32,
            )?
            .into()
        };
        #[cfg(not(windows))]
        let library = unsafe { Library::new(path)? };
        // These are the signatures of the TDLib JSON client exports.
        unsafe {
            let create = *library.get::<Create>(b"td_json_client_create")?;
            let send = *library.get::<Send>(b"td_json_client_send")?;
            let receive = *library.get::<Receive>(b"td_json_client_receive")?;
            let destroy = *library.get::<Destroy>(b"td_json_client_destroy")?;
            let client = NonNull::new(create()).ok_or("TDLib did not create a client")?;
            Ok(Self {
                client,
                send,
                receive,
                destroy,
                _library: library,
            })
        }
    }

    pub fn send(&self, request: &Value) {
        let json = CString::new(request.to_string()).expect("JSON escapes NUL bytes");
        // TDLib copies the serialized request before returning.
        unsafe { (self.send)(self.client.as_ptr(), json.as_ptr()) };
    }

    pub fn receive(&self) -> Result<Option<Value>, serde_json::Error> {
        // Parse the buffer before calling receive again.
        let response = unsafe { (self.receive)(self.client.as_ptr(), 0.0) };
        if response.is_null() {
            Ok(None)
        } else {
            let bytes = unsafe { CStr::from_ptr(response) }.to_bytes();
            serde_json::from_slice(bytes).map(Some)
        }
    }
}

impl Drop for Telegram {
    fn drop(&mut self) {
        // The library stays loaded until after the client is destroyed.
        unsafe { (self.destroy)(self.client.as_ptr()) };
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use serde_json::json;
    use std::{
        thread,
        time::{Duration, Instant},
    };

    #[test]
    #[ignore = "requires the Windows TDLib runtime"]
    fn tdlib_reports_initial_authorization_state() {
        let path = std::env::var_os("BUBBYGRAM_TDLIB").expect("path to tdjson.dll");
        let telegram = Telegram::open(Path::new(&path)).expect("load the TDLib runtime");
        telegram.send(&json!({"@type": "getAuthorizationState", "@extra": "smoke"}));
        let deadline = Instant::now() + Duration::from_secs(8);
        while Instant::now() < deadline {
            if let Some(event) = telegram.receive().expect("valid TDLib JSON") {
                if event["@extra"] == "smoke" {
                    assert_eq!(event["@type"], "authorizationStateWaitTdlibParameters");
                    return;
                }
            } else {
                thread::sleep(Duration::from_millis(20));
            }
        }
        panic!("TDLib did not answer getAuthorizationState");
    }
}

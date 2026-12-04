//! The system's own check that it's the person, before a secret's value shows on the
//! Secrets page or goes out in an export (docs/agents-that-do-things.md, "Secrets"): Windows Hello on Windows,
//! and Touch ID, or the Mac's password, on a Mac. It waits for the person's answer, so
//! the app runs it off its own thread.

/// Asks the person to confirm it's them, over the window `window` (its HWND, or its
/// NSView on a Mac), saying `why`. Gives whether they did, or why it couldn't ask.
#[cfg(windows)]
pub fn confirm(window: isize, why: &str) -> Result<bool, String> {
    use windows::core::{factory, HSTRING};
    use windows::Security::Credentials::UI::{
        UserConsentVerificationResult, UserConsentVerifier, UserConsentVerifierAvailability,
    };
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::WinRT::IUserConsentVerifierInterop;
    use windows_future::IAsyncOperation;
    let unready = |e: windows::core::Error| format!("Windows Hello didn't start: {}", e.message());
    let available = UserConsentVerifier::CheckAvailabilityAsync()
        .and_then(|op| op.join())
        .map_err(unready)?;
    if available != UserConsentVerifierAvailability::Available {
        return Err(
            "Set up Windows Hello first, with a PIN, your face or a fingerprint, in Settings › Accounts › Sign-in options".into(),
        );
    }
    let interop = factory::<UserConsentVerifier, IUserConsentVerifierInterop>().map_err(unready)?;
    // Over the app's window, so its dialog comes up in front of it.
    let op: IAsyncOperation<UserConsentVerificationResult> = unsafe {
        interop.RequestVerificationForWindowAsync(HWND(window as *mut _), &HSTRING::from(why))
    }
    .map_err(unready)?;
    let result = op.join().map_err(unready)?;
    Ok(result == UserConsentVerificationResult::Verified)
}

#[cfg(target_os = "macos")]
#[link(name = "LocalAuthentication", kind = "framework")]
extern "C" {}

#[cfg(target_os = "macos")]
pub fn confirm(_window: isize, why: &str) -> Result<bool, String> {
    use block2::RcBlock;
    use objc2::msg_send;
    use objc2::rc::Retained;
    use objc2::runtime::{AnyClass, AnyObject, Bool};
    use objc2_foundation::{NSError, NSString};
    let class = AnyClass::get(c"LAContext").ok_or("This Mac can't check it's you")?;
    let context: Retained<AnyObject> = unsafe { msg_send![class, new] };
    // LAPolicyDeviceOwnerAuthentication: Touch ID, or the Mac's password.
    let policy: isize = 2;
    let mut error: *mut NSError = std::ptr::null_mut();
    let can: Bool = unsafe { msg_send![&*context, canEvaluatePolicy: policy, error: &mut error] };
    if !can.as_bool() {
        return Err("Set up Touch ID or a password on this Mac first".into());
    }
    let (tx, rx) = std::sync::mpsc::channel();
    let reply = RcBlock::new(move |ok: Bool, _: *mut NSError| {
        let _ = tx.send(ok.as_bool());
    });
    let reason = NSString::from_str(why);
    unsafe {
        let _: () = msg_send![
            &*context,
            evaluatePolicy: policy,
            localizedReason: &*reason,
            reply: &*reply
        ];
    }
    rx.recv().map_err(|_| "The check didn't answer".to_string())
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn confirm(_window: isize, _why: &str) -> Result<bool, String> {
    Err("A secret's value needs Windows Hello or Touch ID, which this computer hasn't".into())
}

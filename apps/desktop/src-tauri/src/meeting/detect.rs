//! Is a call going on? On Windows, two sources say which apps are using the
//! microphone right now: the audio sessions open on every microphone (what
//! the sound mixer sees), and the privacy settings' record in the registry
//! (the CapabilityAccessManager consent store: an app in use has a start time
//! and no stop time). Newer Windows 11 builds stopped updating that registry
//! record, so the audio sessions come first. A call app on the list, or a
//! browser with a meeting tab open, is a call.

#[derive(Clone, Debug, PartialEq)]
pub struct Call {
    /// The process, lowercase ("zoom.exe"), as "off in this app" names it.
    pub app: String,
    /// What people call it ("Zoom", "Google Meet").
    pub name: String,
    /// The meeting window's title, when there is one.
    pub title: String,
}

/// Apps that are calls whenever they use the microphone.
const CALL_APPS: [(&str, &str); 12] = [
    ("zoom.exe", "Zoom"),
    ("ms-teams.exe", "Microsoft Teams"),
    ("teams.exe", "Microsoft Teams"),
    ("msteams", "Microsoft Teams"),
    ("slack.exe", "Slack"),
    ("discord.exe", "Discord"),
    ("webex.exe", "Webex"),
    ("ciscocollabhost.exe", "Webex"),
    ("webexhost.exe", "Webex"),
    ("skype.exe", "Skype"),
    ("whatsapp", "WhatsApp"),
    ("facetime", "FaceTime"),
];

const BROWSERS: [&str; 7] = ["chrome.exe", "msedge.exe", "firefox.exe", "brave.exe", "opera.exe", "arc.exe", "vivaldi.exe"];

/// Window titles of meetings in a browser tab, and the service's name.
const MEETING_TABS: [(&str, &str); 7] = [
    ("meet - ", "Google Meet"),
    ("google meet", "Google Meet"),
    ("microsoft teams", "Microsoft Teams"),
    ("zoom", "Zoom"),
    ("whereby", "Whereby"),
    ("jitsi meet", "Jitsi Meet"),
    ("webex", "Webex"),
];

/// Which call app, if any, a microphone user is. `exe` is the program file
/// name or the packaged app's id, lowercase.
pub fn classify(exe: &str, titles: &[(String, String)]) -> Option<Call> {
    if exe.contains("grammish") {
        return None;
    }
    if let Some((_, name)) = CALL_APPS.iter().find(|(k, _)| exe == *k || (!k.ends_with(".exe") && exe.contains(k))) {
        let title = titles.iter().find(|(app, _)| app == exe).map(|(_, t)| t.clone()).unwrap_or_default();
        return Some(Call { app: exe.to_string(), name: name.to_string(), title });
    }
    if BROWSERS.contains(&exe) {
        for (app, title) in titles.iter().filter(|(app, _)| app == exe) {
            let lower = title.to_lowercase();
            if let Some((_, name)) = MEETING_TABS.iter().find(|(k, _)| lower.contains(k)) {
                return Some(Call { app: app.clone(), name: name.to_string(), title: clean_title(title) });
            }
        }
    }
    None
}

/// "Meet - abc-defg-hij - Google Chrome" → "Meet - abc-defg-hij".
fn clean_title(t: &str) -> String {
    let suffixes = [" - Google Chrome", " - Microsoft​ Edge", " - Microsoft Edge", " — Mozilla Firefox", " - Mozilla Firefox", " - Brave", " - Opera", " - Vivaldi"];
    let mut t = t.trim().to_string();
    for s in suffixes {
        if let Some(stripped) = t.strip_suffix(s) {
            t = stripped.to_string();
        }
    }
    // Edge and Chrome prefix the profile: "Work - Meet - …"; keep from the service on.
    t
}

#[cfg(windows)]
pub use imp::process_name;

/// The call going on now, if any.
pub fn current_call() -> Option<Call> {
    imp::current_call()
}

#[cfg(windows)]
mod imp {
    use super::{classify, Call};
    use windows::core::{w, PCWSTR, PWSTR};
    use windows::Win32::Foundation::{CloseHandle, ERROR_SUCCESS, HWND, LPARAM, MAX_PATH, TRUE};
    use windows::Win32::System::Registry::{RegCloseKey, RegEnumKeyExW, RegGetValueW, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER, KEY_READ, RRF_RT_REG_QWORD};
    use windows::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};
    use windows::Win32::UI::WindowsAndMessaging::{EnumWindows, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible};
    use windows::core::BOOL;

    const STORE: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore\\microphone");

    struct Key(HKEY);

    impl Drop for Key {
        fn drop(&mut self) {
            unsafe {
                let _ = RegCloseKey(self.0);
            }
        }
    }

    fn open(parent: HKEY, path: PCWSTR) -> Option<Key> {
        let mut k = HKEY::default();
        unsafe { (RegOpenKeyExW(parent, path, Some(0), KEY_READ, &mut k) == ERROR_SUCCESS).then_some(Key(k)) }
    }

    fn subkeys(k: &Key) -> Vec<String> {
        let mut out = Vec::new();
        for i in 0.. {
            let mut buf = [0u16; 512];
            let mut len = buf.len() as u32;
            let r = unsafe { RegEnumKeyExW(k.0, i, Some(PWSTR(buf.as_mut_ptr())), &mut len, None, None, None, None) };
            if r != ERROR_SUCCESS {
                break;
            }
            out.push(String::from_utf16_lossy(&buf[..len as usize]));
        }
        out
    }

    fn qword(k: &Key, sub: &str, value: PCWSTR) -> u64 {
        let sub: Vec<u16> = sub.encode_utf16().chain(Some(0)).collect();
        let mut v: u64 = 0;
        let mut size = 8u32;
        let r = unsafe { RegGetValueW(k.0, PCWSTR(sub.as_ptr()), value, RRF_RT_REG_QWORD, None, Some(&mut v as *mut u64 as *mut _), Some(&mut size)) };
        if r == ERROR_SUCCESS {
            v
        } else {
            0
        }
    }

    fn in_use(k: &Key, sub: &str) -> bool {
        qword(k, sub, w!("LastUsedTimeStart")) != 0 && qword(k, sub, w!("LastUsedTimeStop")) == 0
    }

    /// The apps using the microphone now: exe names for desktop programs,
    /// package ids for Store apps, lowercase.
    fn mic_users() -> Vec<String> {
        let Some(store) = open(HKEY_CURRENT_USER, STORE) else { return vec![] };
        let mut out = Vec::new();
        for sub in subkeys(&store) {
            if sub == "NonPackaged" {
                let Some(np) = open(store.0, w!("NonPackaged")) else { continue };
                for app in subkeys(&np) {
                    if in_use(&np, &app) {
                        // "C:#Program Files#Zoom#bin#Zoom.exe"
                        out.push(app.rsplit('#').next().unwrap_or(&app).to_lowercase());
                    }
                }
            } else if in_use(&store, &sub) {
                out.push(sub.to_lowercase());
            }
        }
        out
    }

    pub fn process_name(pid: u32) -> String {
        unsafe {
            let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return String::new() };
            let mut buf = [0u16; MAX_PATH as usize];
            let mut len = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len);
            let _ = CloseHandle(handle);
            if ok.is_err() {
                return String::new();
            }
            String::from_utf16_lossy(&buf[..len as usize]).rsplit('\\').next().unwrap_or_default().to_lowercase()
        }
    }

    unsafe extern "system" fn each_window(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let out = &mut *(lparam.0 as *mut Vec<(String, String)>);
        if IsWindowVisible(hwnd).as_bool() {
            let n = GetWindowTextLengthW(hwnd);
            if n > 0 {
                let mut buf = vec![0u16; n as usize + 1];
                let got = GetWindowTextW(hwnd, &mut buf);
                let mut pid = 0u32;
                GetWindowThreadProcessId(hwnd, Some(&mut pid));
                out.push((process_name(pid), String::from_utf16_lossy(&buf[..got as usize])));
            }
        }
        TRUE
    }

    /// Visible windows: (process, title).
    fn window_titles() -> Vec<(String, String)> {
        let mut out: Vec<(String, String)> = Vec::new();
        unsafe {
            let _ = EnumWindows(Some(each_window), LPARAM(&mut out as *mut _ as isize));
        }
        out
    }

    /// The programs recording from any microphone now, from the audio
    /// sessions. Needs no rights and works on every Windows version.
    fn capture_users() -> Vec<String> {
        use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};
        unsafe {
            let init = CoInitializeEx(None, COINIT_MULTITHREADED);
            let out = capture_sessions().unwrap_or_default();
            if init.is_ok() {
                CoUninitialize();
            }
            out
        }
    }

    unsafe fn capture_sessions() -> windows::core::Result<Vec<String>> {
        use windows::core::Interface;
        use windows::Win32::Media::Audio::{eCapture, AudioSessionStateActive, IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator, MMDeviceEnumerator, DEVICE_STATE_ACTIVE};
        use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let list = devices.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE)?;
        let mut out: Vec<String> = Vec::new();
        for i in 0..list.GetCount()? {
            let Ok(device) = list.Item(i) else { continue };
            let Ok(manager) = device.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else { continue };
            let Ok(sessions) = manager.GetSessionEnumerator() else { continue };
            for j in 0..sessions.GetCount().unwrap_or(0) {
                let Ok(session) = sessions.GetSession(j) else { continue };
                if session.GetState().ok() != Some(AudioSessionStateActive) {
                    continue;
                }
                let Ok(session) = session.cast::<IAudioSessionControl2>() else { continue };
                let pid = session.GetProcessId().unwrap_or(0);
                let name = if pid == 0 { String::new() } else { process_name(pid) };
                if !name.is_empty() && !out.contains(&name) {
                    out.push(name);
                }
            }
        }
        Ok(out)
    }

    pub fn current_call() -> Option<Call> {
        let mut users = capture_users();
        for u in mic_users() {
            if !users.contains(&u) {
                users.push(u);
            }
        }
        if users.is_empty() {
            return None;
        }
        let titles = window_titles();
        users.iter().find_map(|u| classify(u, &titles))
    }
}

#[cfg(not(windows))]
mod imp {
    /// Not built yet off Windows: meetings start from the tray.
    pub fn current_call() -> Option<super::Call> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(app: &str, title: &str) -> (String, String) {
        (app.into(), title.into())
    }

    #[test]
    fn knows_call_apps() {
        let c = classify("zoom.exe", &[t("zoom.exe", "Zoom Meeting")]).unwrap();
        assert_eq!((c.name.as_str(), c.title.as_str()), ("Zoom", "Zoom Meeting"));
        assert_eq!(classify("msteams_8wekyb3d8bbwe", &[]).unwrap().name, "Microsoft Teams");
        assert_eq!(classify("5319275a.whatsappdesktop_cv1g1gvanyjgm", &[]).unwrap().name, "WhatsApp");
        assert_eq!(classify("grammish-desktop.exe", &[]), None);
        assert_eq!(classify("spotify.exe", &[]), None);
    }

    #[test]
    fn browsers_need_a_meeting_tab() {
        assert_eq!(classify("chrome.exe", &[t("chrome.exe", "Inbox - Gmail - Google Chrome")]), None);
        let c = classify("chrome.exe", &[t("chrome.exe", "Inbox - Gmail - Google Chrome"), t("chrome.exe", "Meet - abc-defg-hij - Google Chrome")]).unwrap();
        assert_eq!((c.name.as_str(), c.title.as_str()), ("Google Meet", "Meet - abc-defg-hij"));
        assert_eq!(classify("msedge.exe", &[t("chrome.exe", "Meet - abc - Google Chrome")]), None);
    }
}

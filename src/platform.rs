use icu_calendar::{
    Date,
    cal::{Hijri, Iso},
};
use std::{ffi::c_void, io, mem, ptr};
use windows_sys::Win32::{
    Foundation::SYSTEMTIME,
    Networking::WinHttp::*,
    System::SystemInformation::GetLocalTime,
    UI::{
        Input::KeyboardAndMouse::{MOD_NOREPEAT, RegisterHotKey, UnregisterHotKey},
        WindowsAndMessaging::{MSG, PM_REMOVE, PeekMessageW, WM_HOTKEY},
    },
};

pub fn local_date() -> Date<Iso> {
    let mut time = SYSTEMTIME::default();
    // GetLocalTime fills the supplied SYSTEMTIME using Windows' local timezone.
    unsafe { GetLocalTime(&mut time) };
    Date::try_new_iso(i32::from(time.wYear), time.wMonth as u8, time.wDay as u8)
        .expect("Windows returned a valid local date")
}

pub fn calendar_caption(date: &Date<Iso>) -> String {
    const MONTHS: [&str; 12] = [
        "Muharram",
        "Safar",
        "Rabiʻ I",
        "Rabiʻ II",
        "Jumada I",
        "Jumada II",
        "Rajab",
        "Shaʻban",
        "Ramadan",
        "Shawwal",
        "Dhuʻl-Qiʻdah",
        "Dhuʻl-Hijjah",
    ];
    let calendar = Hijri::new_umm_al_qura();
    let hijri = date.to_calendar(calendar);
    let day = hijri.day_of_month().0;
    let month = hijri.month().ordinal;
    let label = format!(
        "{day} {} {} AH",
        MONTHS[usize::from(month - 1)],
        hijri.year().extended_year()
    );
    if month == 9 {
        return format!("{label} · Ramadan Day {day}");
    }
    let fixed = date.to_rata_die();
    match (1..=355).find(|days| Date::from_rata_die(fixed + *days, calendar).month().ordinal == 9) {
        Some(1) => format!("{label} · 1 day until Ramadan"),
        Some(days) => format!("{label} · {days} days until Ramadan"),
        None => label,
    }
}

pub struct Hotkey(i32);

impl Hotkey {
    // This and all other hotkey operations are confined to the main thread.
    pub fn register(modifiers: u32, key: u32, id: i32) -> io::Result<Self> {
        if unsafe { RegisterHotKey(ptr::null_mut(), id, modifiers | MOD_NOREPEAT, key) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(Self(id))
    }

    pub fn next_id(&self) -> i32 {
        if self.0 == 1 { 2 } else { 1 }
    }

    pub fn presses(&self) -> usize {
        let mut message = MSG::default();
        let mut count = 0;
        // Null HWND selects the thread queue used by RegisterHotKey.
        while unsafe {
            PeekMessageW(
                &mut message,
                ptr::null_mut(),
                WM_HOTKEY,
                WM_HOTKEY,
                PM_REMOVE,
            )
        } != 0
        {
            count += usize::from(message.wParam == self.0 as usize);
        }
        count
    }
}

impl Drop for Hotkey {
    fn drop(&mut self) {
        unsafe { UnregisterHotKey(ptr::null_mut(), self.0) };
    }
}

struct Internet(*mut c_void);

impl Internet {
    fn new(handle: *mut c_void) -> io::Result<Self> {
        if handle.is_null() {
            Err(io::Error::last_os_error())
        } else {
            Ok(Self(handle))
        }
    }
}

impl Drop for Internet {
    fn drop(&mut self) {
        unsafe { WinHttpCloseHandle(self.0) };
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn checked(ok: i32) -> io::Result<()> {
    if ok == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

pub fn fetch_translation(id: &str, language: &str) -> io::Result<Vec<u8>> {
    const MAX_BODY: usize = 512 * 1024;
    let agent = wide("Dhikr Companion/2.0");
    let host = wide("hadeethenc.com");
    let path = wide(&format!(
        "/api/v1/hadeeths/one/?language={language}&id={id}"
    ));
    let accept = wide("Accept: application/json\r\n");
    // WinHTTP is synchronous here and is called only from a worker thread. The
    // buffers remain alive for each call, and RAII closes handles in reverse order.
    unsafe {
        let session = Internet::new(WinHttpOpen(
            agent.as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            ptr::null(),
            ptr::null(),
            0,
        ))?;
        checked(WinHttpSetTimeouts(session.0, 8000, 8000, 8000, 8000))?;
        let connection = Internet::new(WinHttpConnect(session.0, host.as_ptr(), 443, 0))?;
        let request = Internet::new(WinHttpOpenRequest(
            connection.0,
            ptr::null(),
            path.as_ptr(),
            ptr::null(),
            ptr::null(),
            ptr::null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        let policy = WINHTTP_OPTION_REDIRECT_POLICY_NEVER;
        checked(WinHttpSetOption(
            request.0,
            WINHTTP_OPTION_REDIRECT_POLICY,
            (&raw const policy).cast(),
            mem::size_of::<u32>() as u32,
        ))?;
        checked(WinHttpSendRequest(
            request.0,
            accept.as_ptr(),
            (accept.len() - 1) as u32,
            ptr::null(),
            0,
            0,
            0,
        ))?;
        checked(WinHttpReceiveResponse(request.0, ptr::null_mut()))?;
        let mut status = 0u32;
        let mut size = mem::size_of::<u32>() as u32;
        checked(WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            ptr::null(),
            (&raw mut status).cast(),
            &mut size,
            ptr::null_mut(),
        ))?;
        if status != 200 {
            return Err(io::Error::other(format!(
                "Hadith API returned HTTP {status}"
            )));
        }
        let mut body = Vec::new();
        let mut chunk = [0u8; 8192];
        loop {
            let mut read = 0;
            checked(WinHttpReadData(
                request.0,
                chunk.as_mut_ptr().cast(),
                chunk.len() as u32,
                &mut read,
            ))?;
            if read == 0 {
                break;
            }
            if body.len() + read as usize > MAX_BODY {
                return Err(io::Error::other("Hadith response too large"));
            }
            body.extend_from_slice(&chunk[..read as usize]);
        }
        Ok(body)
    }
}

use std::path::Path;
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::core::PWSTR;

/// Apps are known by their program name, such as "firefox".
pub fn app_id(path: &str) -> String {
    let name = Path::new(path.trim()).file_name().unwrap_or_default();
    let name = name.to_string_lossy().to_lowercase();
    name.strip_suffix(".exe").unwrap_or(&name).to_string()
}

pub fn path(pid: u32) -> Option<String> {
    if pid == 0 {
        return None;
    }
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buffer = [0u16; 1024];
        let mut length = buffer.len() as u32;
        let result = QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            PWSTR(buffer.as_mut_ptr()),
            &mut length,
        );
        let _ = CloseHandle(process);
        result.ok()?;
        Some(String::from_utf16_lossy(&buffer[..length as usize]))
    }
}

/// Path of the program that started this one.
pub fn parent() -> Option<String> {
    let own = std::process::id();
    search(|entry| entry.th32ProcessID == own).and_then(|entry| path(entry.th32ParentProcessID))
}

/// Path of a running app that has not played any sound yet.
pub fn find(app: &str) -> Option<String> {
    let found = search(|entry| {
        let length = entry.szExeFile.iter().position(|c| *c == 0).unwrap_or(0);
        app_id(&String::from_utf16_lossy(&entry.szExeFile[..length])) == app
    });
    found.and_then(|entry| path(entry.th32ProcessID))
}

fn search(wanted: impl Fn(&PROCESSENTRY32W) -> bool) -> Option<PROCESSENTRY32W> {
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).ok()?;
        let mut entry = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut found = false;
        let mut next = Process32FirstW(snapshot, &mut entry);
        while next.is_ok() {
            if wanted(&entry) {
                found = true;
                break;
            }
            next = Process32NextW(snapshot, &mut entry);
        }
        let _ = CloseHandle(snapshot);
        found.then_some(entry)
    }
}

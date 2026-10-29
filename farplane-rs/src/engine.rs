//! Attach to the game process (running under Steam Proton) via /proc/PID/mem.
//! Same-UID read/write; requires kernel.yama.ptrace_scope=0 (see FEASIBILITY.md).

use std::fs::{self, File, OpenOptions};
use std::io;
use std::os::unix::fs::FileExt;

pub struct Game {
    pub pid: u32,
    pub path: String,
    mem: File,
}

/// Find a process whose cmdline contains `exe` and whose /proc/PID/maps
/// references the exe file (matches on the maps line, not comm alone).
pub fn find_process(exe: &str) -> Option<(u32, String)> {
    let exe_lower = exe.to_lowercase();
    for entry in fs::read_dir("/proc").ok()? {
        let entry = entry.ok()?;
        // skip non-pid entries (net, sys, self, …) instead of failing the scan
        let Some(pid) = entry
            .file_name()
            .to_str()
            .and_then(|s| s.parse::<u32>().ok())
        else {
            continue;
        };
        let cmdline = fs::read(entry.path().join("cmdline")).unwrap_or_default();
        if !String::from_utf8_lossy(&cmdline).contains(exe) {
            continue;
        }
        let maps = fs::read(entry.path().join("maps")).unwrap_or_default();
        for line in maps.split(|&b| b == b'\n') {
            if let Some(slash) = line.iter().position(|&b| b == b'/') {
                let path = String::from_utf8_lossy(&line[slash..]).into_owned();
                if path.to_lowercase().ends_with(&exe_lower) {
                    return Some((pid, path));
                }
            }
        }
    }
    None
}

/// Lowest mapping of the exe in /proc/PID/maps (= PE image base, 0x400000).
/// Note: Wine names only the r--p views; .data is an anonymous rw-p block.
pub fn module_base(pid: u32, exe: &str) -> Option<u64> {
    let exe_lower = exe.to_lowercase();
    let maps = fs::read(format!("/proc/{pid}/maps")).ok()?;
    let mut base = None;
    for line in maps.split(|&b| b == b'\n') {
        let line = String::from_utf8_lossy(line);
        let Some(slash) = line.find('/') else { continue };
        if !line[slash..].to_lowercase().ends_with(&exe_lower) {
            continue;
        }
        let start = u64::from_str_radix(line.split('-').next()?, 16).ok()?;
        base = Some(base.map_or(start, |b: u64| b.min(start)));
    }
    base
}

impl Game {
    pub fn attach(exe: &str) -> Result<Game, String> {
        let (pid, path) = find_process(exe)
            .ok_or_else(|| format!("{exe} not running — launch the game via Steam first"))?;
        let mem = OpenOptions::new()
            .read(true)
            .write(true)
            .open(format!("/proc/{pid}/mem"))
            .map_err(|e| {
                format!(
                    "cannot open /proc/{pid}/mem: {e}\n\
                     (needs: sudo sysctl kernel.yama.ptrace_scope=0)"
                )
            })?;
        Ok(Game { pid, path, mem })
    }

    pub fn is_alive(&self) -> bool {
        fs::metadata(format!("/proc/{}", self.pid)).is_ok()
    }

    pub fn read_bytes(&self, va: u64, len: usize) -> Option<Vec<u8>> {
        let mut buf = vec![0u8; len];
        self.mem.read_exact_at(&mut buf, va).ok()?;
        Some(buf)
    }

    pub fn write_bytes(&self, va: u64, data: &[u8]) -> io::Result<()> {
        self.mem.write_all_at(data, va)
    }

    pub fn read_val<T: Pod>(&self, va: u64) -> Option<T> {
        let mut val = std::mem::MaybeUninit::<T>::uninit();
        // SAFETY: T: Pod, bytes are a valid representation
        let buf = unsafe {
            std::slice::from_raw_parts_mut(val.as_mut_ptr() as *mut u8, std::mem::size_of::<T>())
        };
        self.mem.read_exact_at(buf, va).ok()?;
        // SAFETY: buf was fully read
        Some(unsafe { val.assume_init() })
    }

    pub fn write_val<T: Pod>(&self, va: u64, val: &T) -> io::Result<()> {
        // SAFETY: T: Pod
        let buf = unsafe {
            std::slice::from_raw_parts(val as *const T as *const u8, std::mem::size_of::<T>())
        };
        self.mem.write_all_at(buf, va)
    }
}

/// Plain-old-data types safe to read/write directly from process memory.
/// # Safety
/// Implementors must be valid for any bit pattern (no references/bools/enums).
pub unsafe trait Pod: Sized {}
unsafe impl Pod for u8 {}
unsafe impl Pod for u16 {}
unsafe impl Pod for u32 {}
unsafe impl Pod for u64 {}
unsafe impl Pod for i8 {}
unsafe impl Pod for i32 {}

#[cfg(test)]
mod tests {
    use super::*;

    /// Needs the game running: cargo test -- --ignored
    #[test]
    #[ignore]
    fn find_ffx_process_live() {
        let (pid, path) = find_process("FFX.exe").expect("FFX.exe not found");
        assert!(path.ends_with("FFX.exe"));
        assert!(module_base(pid, "FFX.exe").is_some());
    }
}

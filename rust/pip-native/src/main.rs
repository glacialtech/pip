#![allow(non_snake_case, non_camel_case_types, dead_code)]

#[cfg(windows)]
mod shortcuts;
#[cfg(windows)]
mod winrt;
#[cfg(windows)]
mod win;
#[cfg(windows)]
mod hold;
// Also built for tests, so its text handling is checked on Windows too.
#[cfg(any(target_os = "linux", test))]
mod linux;

fn main() {
    #[cfg(windows)]
    {
        win::run();
    }
    #[cfg(target_os = "linux")]
    {
        linux::run();
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        eprintln!("pip-native: unsupported platform");
    }
}

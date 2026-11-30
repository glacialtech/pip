#[cfg(windows)]
fn synthesize_wav_sapi5(text: &str) -> Result<Vec<u8>, String> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;
    const CREATE_NO_WINDOW: u32 = 0x08000000;

    let tmp = std::env::temp_dir().join(format!("pip-tts-{}.wav", uuid::Uuid::new_v4()));
    let escaped = text.replace('\'', "''");
    let script = format!(
        "Add-Type -AssemblyName System.Speech; $s = New-Object System.Speech.Synthesis.SpeechSynthesizer; $s.SetOutputToWaveFile('{}'); $s.Speak('{}'); $s.Dispose()",
        tmp.to_string_lossy().replace('\'', "''"),
        escaped
    );
    let out = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("Windows SAPI5 failed: {}", e))?;
    let bytes = std::fs::read(&tmp).ok();
    let _ = std::fs::remove_file(&tmp);
    match bytes {
        Some(b) if b.len() > 44 => Ok(b),
        _ => Err(format!(
            "Windows SAPI5 produced no audio ({})",
            String::from_utf8_lossy(&out.stderr).trim()
        )),
    }
}

#[cfg(windows)]
pub fn synthesize_wav(text: &str) -> Result<Vec<u8>, String> {
    use windows::core::HSTRING;
    use windows::Media::SpeechSynthesis::SpeechSynthesizer;
    use windows::Storage::Streams::DataReader;
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};

    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }

    let winrt_res = (|| -> windows::core::Result<Vec<u8>> {
        let synth = SpeechSynthesizer::new()?;
        let stream = synth
            .SynthesizeTextToStreamAsync(&HSTRING::from(text))?
            .get()?;
        let size = stream.Size()?;
        let input = stream.GetInputStreamAt(0)?;
        let reader = DataReader::CreateDataReader(&input)?;
        reader.LoadAsync(size as u32)?.get()?;
        let mut buf = vec![0u8; size as usize];
        reader.ReadBytes(&mut buf)?;
        Ok(buf)
    })();

    match winrt_res {
        Ok(wav) if wav.len() > 44 => Ok(wav),
        _ => synthesize_wav_sapi5(text),
    }
}

#[cfg(not(windows))]
pub fn synthesize_wav(_text: &str) -> Result<Vec<u8>, String> {
    Err("native TTS is only implemented on Windows".into())
}

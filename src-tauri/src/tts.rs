//! Native local text-to-speech. Replaces the bundled Python Kokoro server with the
//! OS speech engine (Windows WinRT SpeechSynthesizer), returning WAV bytes the renderer
//! plays exactly as before. Used when TTS is configured for a local address.

#[cfg(windows)]
pub fn synthesize_wav(text: &str) -> Result<Vec<u8>, String> {
    use windows::core::HSTRING;
    use windows::Media::SpeechSynthesis::SpeechSynthesizer;
    use windows::Storage::Streams::DataReader;
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};

    // WinRT needs an initialized apartment on this thread; harmless if already done.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }

    (|| -> windows::core::Result<Vec<u8>> {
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
    })()
    .map_err(|e| format!("Windows speech failed: {}", e.message()))
}

#[cfg(not(windows))]
pub fn synthesize_wav(_text: &str) -> Result<Vec<u8>, String> {
    Err("native TTS is only implemented on Windows".into())
}

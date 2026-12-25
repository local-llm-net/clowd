//! Render plain text with the installed Windows desktop voice. The fixed
//! program receives UTF-8 on stdin; no message text appears in command lines.
use std::{
    io::Write,
    os::windows::process::CommandExt,
    process::{Command, Stdio},
};

const SYNTHESIZE: &str = r#"
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Speech
$reader=[IO.StreamReader]::new([Console]::OpenStandardInput(),[Text.Encoding]::UTF8)
$voice=[System.Speech.Synthesis.SpeechSynthesizer]::new()
$audio=[IO.MemoryStream]::new()
try {
    $voice.SetOutputToWaveStream($audio)
    $voice.Speak($reader.ReadToEnd())
    $voice.SetOutputToNull()
    $audio.WriteTo([Console]::OpenStandardOutput())
} finally {
    $voice.Dispose()
    $audio.Dispose()
    $reader.Dispose()
}
"#;

fn synthesize(text: &str) -> Result<Vec<u8>, String> {
    const FAILED: &str = concat!(
        "Could not use the Windows desktop voice. ",
        "Check installed speech voices and PowerShell permissions."
    );
    if text.trim().is_empty() || text.chars().count() > 800 {
        return Err("Invalid speech segment.".into());
    }
    let root = std::env::var_os("SystemRoot").ok_or(FAILED)?;
    let exe =
        std::path::PathBuf::from(root).join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    let mut child = Command::new(exe)
        .args([
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            SYNTHESIZE,
        ])
        .creation_flags(0x08000000)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| FAILED)?;
    let written = child.stdin.take().ok_or(FAILED)?.write_all(text.as_bytes());
    let result = child.wait_with_output().map_err(|_| FAILED)?;
    if written.is_err()
        || !result.status.success()
        || !result.stdout.starts_with(b"RIFF")
        || result.stdout.len() <= 44
    {
        return Err(FAILED.into());
    }
    Ok(result.stdout)
}

#[tauri::command]
pub async fn read_aloud(
    window: tauri::Window,
    text: String,
) -> Result<tauri::ipc::Response, String> {
    if window.label() != "main" {
        return Err("Use Read aloud in Chat.".into());
    }
    tauri::async_runtime::spawn_blocking(move || synthesize(&text).map(tauri::ipc::Response::new))
        .await
        .map_err(|_| "Speech worker stopped.")?
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "requires desktop speech voices and Windows PowerShell"]
    fn installed_voice_produces_wave_audio() {
        let wav = super::synthesize("Welcome to Clowd.").unwrap();
        assert_eq!(&wav[8..12], b"WAVE");
    }

    #[test]
    fn rejects_empty_and_oversized_speech() {
        assert!(super::synthesize("  ").is_err());
        assert!(super::synthesize(&"x".repeat(801)).is_err());
    }
}

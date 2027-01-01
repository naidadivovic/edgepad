use crate::switcher::key;
use std::process::Command;

const LEFT_ARROW: u16 = 123;
const RIGHT_ARROW: u16 = 124;
const SECONDS: i32 = 5;

fn is_running(app: &str) -> std::io::Result<bool> {
    Ok(Command::new("pgrep").args(["-x", app]).output()?.status.success())
}

/// Vraća true ako je skripta nešto premotala
fn run_script(script: &str) -> std::io::Result<bool> {
    let output = Command::new("osascript").args(["-e", script]).output()?;
    let errors = String::from_utf8_lossy(&output.stderr);
    if !errors.trim().is_empty() {
        eprintln!("{}", errors.trim());
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim() == "ok")
}

fn seek_player(app: &str, seconds: i32) -> std::io::Result<bool> {
    if !is_running(app)? {
        return Ok(false);
    }
    run_script(&format!(
        r#"tell application "{app}"
    if player state is playing then
        set player position to (player position + ({seconds}))
        return "ok"
    end if
end tell"#
    ))
}

/// Traži u svim tabovima video ili zvuk koji trenutno svira
fn seek_browser(app: &str, seconds: i32) -> std::io::Result<bool> {
    if !is_running(app)? {
        return Ok(false);
    }
    // Netflix javlja grešku ako mu se direktno mijenja pozicija, zato ga preskačemo
    let js = format!(
        "(function(){{ if (location.hostname.includes('netflix')) return ''; \
         for (const m of document.querySelectorAll('video,audio')) {{ \
         if (!m.paused && !m.muted) {{ m.currentTime += ({seconds}); return 'ok'; }} }} \
         return ''; }})()"
    );
    let run = if app == "Safari" {
        format!(r#"do JavaScript "{js}" in t"#)
    } else {
        format!(r#"execute t javascript "{js}""#)
    };
    run_script(&format!(
        r#"tell application "{app}"
    repeat with w in windows
        repeat with t in tabs of w
            try
                set answer to ({run})
                if answer is "ok" then return "ok"
            on error message
                log message
            end try
        end repeat
    end repeat
end tell"#
    ))
}

pub fn change(steps: i32) -> Result<(), Box<dyn std::error::Error>> {
    let seconds = steps * SECONDS;
    for app in ["Spotify", "Music"] {
        if seek_player(app, seconds)? {
            return Ok(());
        }
    }
        for app in ["Safari", "Google Chrome", "Brave Browser"] {
        if seek_browser(app, seconds)? {
            return Ok(());
        }
    }
    // Sve ostalo: strelice lijevo/desno u aktivnoj aplikaciji
    let code = if steps > 0 { RIGHT_ARROW } else { LEFT_ARROW };
    for _ in 0..steps.abs() {
        key(code, true, 0)?;
        key(code, false, 0)?;
    }
    Ok(())
}
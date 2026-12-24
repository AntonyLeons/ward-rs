use crate::models::SetupDto;
use ini::{Ini, ParseOption};
use std::{fs, io, path::Path};
use tempfile::NamedTempFile;

const KEYS: [(&str, &str); 5] = [
    ("serverName", "WARD_NAME"),
    ("theme", "WARD_THEME"),
    ("port", "WARD_PORT"),
    ("enableFog", "WARD_FOG"),
    ("backgroundColor", "WARD_BACKGROUND"),
];

fn parse([name, theme, port, fog, color]: [Option<String>; 5]) -> Result<SetupDto, String> {
    let mut dto = SetupDto {
        server_name: name.unwrap_or_else(|| "Ward".into()),
        theme: theme
            .as_deref()
            .unwrap_or("light")
            .parse()
            .map_err(|_| "theme must be light or dark")?,
        port: port
            .as_deref()
            .unwrap_or("4000")
            .parse()
            .map_err(|_| "port must be in range 1024-65535")?,
        enable_fog: fog
            .as_deref()
            .unwrap_or("true")
            .parse()
            .map_err(|_| "enableFog must be true or false")?,
        background_color: color.unwrap_or_else(|| "default".into()),
    };
    dto.normalize_and_validate()?;
    Ok(dto)
}

pub fn environment() -> Result<Option<SetupDto>, String> {
    let mut values = [const { None }; 5];
    for (slot, (_, key)) in values.iter_mut().zip(KEYS) {
        if let Some(value) = std::env::var_os(key) {
            *slot = Some(
                value
                    .into_string()
                    .map_err(|_| format!("{key} must be valid Unicode"))?,
            );
        }
    }
    if values.iter().all(Option::is_none) {
        return Ok(None);
    }
    parse(values)
        .map(Some)
        .map_err(|e| format!("Invalid WARD_* environment configuration: {e}"))
}

pub fn read(path: &Path) -> Result<Option<SetupDto>, String> {
    let text = match fs::read_to_string(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        result => result.map_err(|e| e.to_string())?,
    };
    if text.trim().is_empty() {
        return Ok(None);
    }
    // rust-ini writes unquoted values. Treat leading apostrophes as literal text.
    let ini = Ini::load_from_str_opt(
        &text,
        ParseOption {
            enabled_quote: false,
            ..Default::default()
        },
    )
    .map_err(|e| e.to_string())?;
    let section = ini
        .section(Some("setup"))
        .ok_or("missing [setup] section")?;
    parse(KEYS.map(|(key, _)| section.get(key).map(str::to_owned))).map(Some)
}

pub fn write(path: &Path, dto: &SetupDto) -> io::Result<()> {
    dto.validate().map_err(io::Error::other)?;
    let mut ini = Ini::new();
    ini.with_section(Some("setup"))
        .set("serverName", dto.server_name.trim())
        .set("theme", dto.theme.to_string())
        .set("port", dto.port.to_string())
        .set("enableFog", dto.enable_fog.to_string())
        .set("backgroundColor", &dto.background_color);
    let mut file = NamedTempFile::new_in(path.parent().unwrap_or(Path::new(".")))?;
    ini.write_to(&mut file)?;
    file.as_file().sync_all()?;
    file.persist(path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("setup.ini");
        assert!(read(&path).unwrap().is_none());
        for name in ["Ward", "'Lab", "'Lab'", " Bob ", "Bob's", r#"A\B"#, "#Lab"] {
            let dto = parse([
                Some(name.into()),
                Some("dark".into()),
                Some("8200".into()),
                Some("false".into()),
                Some("#123456".into()),
            ])
            .unwrap();
            write(&path, &dto).unwrap();
            assert_eq!(read(&path).unwrap().unwrap(), dto);
        }
    }

    #[test]
    fn malformed_config_fails_closed() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("setup.ini");
        for setting in [
            "port=0",
            "port=80",
            "port=abc",
            "port=65536",
            "theme=red",
            "enableFog=yes",
            "backgroundColor=red",
            "serverName= ",
        ] {
            fs::write(&path, format!("[setup]\n{setting}\n")).unwrap();
            assert!(read(&path).is_err(), "{setting}");
        }
    }
}

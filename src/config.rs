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

impl Default for SetupDto {
    fn default() -> Self {
        Self {
            server_name: "Ward".into(),
            theme: crate::models::Theme::Light,
            port: 4000,
            enable_fog: true,
            background_color: "default".into(),
        }
    }
}

fn apply(dto: &mut SetupDto, key: &str, value: &str) -> Result<(), String> {
    let mut candidate = dto.clone();
    match key {
        "serverName" => candidate.server_name = value.trim().to_owned(),
        "theme" => candidate.theme = value.parse().map_err(|_| "expected light or dark")?,
        "port" => candidate.port = value.parse().map_err(|_| "expected 1024-65535")?,
        "enableFog" => {
            candidate.enable_fog = value.parse().map_err(|_| "expected true or false")?
        }
        "backgroundColor" => candidate.background_color = value.to_owned(),
        _ => unreachable!(),
    }
    candidate.validate()?;
    *dto = candidate;
    Ok(())
}

pub fn load(path: &Path, env: impl Fn(&str) -> Option<std::ffi::OsString>) -> Option<SetupDto> {
    let mut can_save = true;
    let saved = match read(path) {
        Ok(settings) => settings,
        Err(e) => {
            tracing::warn!(
                "Cannot read setup.ini ({e}). Using defaults and leaving the file untouched."
            );
            can_save = false;
            Some(SetupDto::default())
        }
    };
    let mut dto = SetupDto::default();
    let mut has_env = false;
    for (field, key) in KEYS {
        let Some(value) = env(key) else { continue };
        has_env = true;
        let result = value
            .to_str()
            .ok_or_else(|| "expected Unicode".to_owned())
            .and_then(|v| apply(&mut dto, field, v));
        if let Err(e) = result {
            tracing::warn!("Invalid {key} ({e}). Using the default for {field}.");
            can_save = false;
        }
    }
    if !has_env {
        return saved;
    }
    if can_save && let Err(e) = write(path, &dto) {
        tracing::warn!("Using environment settings without persisting setup.ini: {e}");
    }
    Some(dto)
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
    let mut dto = SetupDto::default();
    for (field, _) in KEYS {
        if let Some(value) = section.get(field)
            && let Err(e) = apply(&mut dto, field, value)
        {
            tracing::warn!("Invalid setup.ini {field} ({e}). Using the default for {field}.");
        }
    }
    Ok(Some(dto))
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
            let dto = SetupDto {
                server_name: name.trim().into(),
                theme: crate::models::Theme::Dark,
                port: 8200,
                enable_fog: false,
                background_color: "#123456".into(),
            };
            write(&path, &dto).unwrap();
            assert_eq!(read(&path).unwrap().unwrap(), dto);
        }
    }

    #[test]
    fn invalid_fields_use_defaults() {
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
            assert_eq!(
                read(&path).unwrap().unwrap(),
                SetupDto::default(),
                "{setting}"
            );
        }
    }

    #[test]
    fn recover_settings_without_rewriting_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("setup.ini");
        assert!(load(&path, |_| None).is_none());
        let original = "[setup]\nserverName=Original\nport=0\nenableFog=false\n";
        fs::write(&path, original).unwrap();
        let saved = load(&path, |_| None).unwrap();
        assert_eq!(saved.server_name, "Original");
        assert_eq!(saved.port, 4000);
        assert!(!saved.enable_fog);
        for (key, bad) in [
            ("WARD_PORT", "0"),
            ("WARD_PORT", "invalid"),
            ("WARD_THEME", "blue"),
            ("WARD_FOG", "yes"),
            ("WARD_BACKGROUND", "red"),
            ("WARD_NAME", " "),
        ] {
            let dto = load(&path, |k| {
                if k == key {
                    Some(bad.into())
                } else if k == "WARD_NAME" {
                    Some("Env".into())
                } else {
                    None
                }
            })
            .unwrap();
            let name = if key == "WARD_NAME" { "Ward" } else { "Env" };
            assert_eq!(
                dto,
                SetupDto {
                    server_name: name.into(),
                    ..Default::default()
                }
            );
            assert_eq!(fs::read_to_string(&path).unwrap(), original);
        }
        fs::write(&path, "[broken").unwrap();
        assert_eq!(load(&path, |_| None), Some(SetupDto::default()));
        assert_eq!(fs::read_to_string(&path).unwrap(), "[broken");
    }
}

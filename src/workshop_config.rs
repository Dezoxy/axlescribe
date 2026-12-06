//! Read the optional, user-local workshop name for HTML previews.

use std::{
    env,
    fs::{self, File},
    io::{self, Read},
    path::{Path, PathBuf},
};

const MAX_BYTES: usize = 16 * 1024;

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct WorkshopConfig {
    name: String,
}

pub fn load_name() -> Result<Option<String>, String> {
    let Some(directory) = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| {
            env::var_os("HOME")
                .map(PathBuf::from)
                .filter(|path| path.is_absolute())
                .map(|path| path.join(".config"))
        })
    else {
        return Ok(None);
    };
    let path = directory.join("axlescribe/workshop.json");
    read_name(&path).map_err(|error| {
        format!(
            "workshop configuration '{}': {error}. Use --no-branding to skip it",
            path.display()
        )
    })
}

fn read_name(path: &Path) -> Result<Option<String>, Box<dyn std::error::Error>> {
    match fs::symlink_metadata(path) {
        Ok(_) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    }
    if !fs::metadata(path)?.is_file() {
        return Err("expected a regular file".into());
    }
    let mut bytes = Vec::new();
    File::open(path)?
        .take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() > MAX_BYTES {
        return Err(format!("file exceeds {MAX_BYTES} bytes").into());
    }
    if bytes.iter().find(|byte| !byte.is_ascii_whitespace()) != Some(&b'{') {
        return Err("expected a JSON object with a name".into());
    }
    let config: WorkshopConfig = serde_json::from_slice(&bytes)?;
    let name = config.name.trim();
    if name.is_empty() {
        return Err("name must contain non-whitespace text".into());
    }
    Ok(Some(name.to_owned()))
}

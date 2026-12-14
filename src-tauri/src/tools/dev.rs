use std::io::Read;
use std::path::Path;

use base64::Engine;
use digest::Digest;
use serde::Serialize;

use crate::error::{fail, AppResult};

const TEXT_LIMIT: usize = 5_000_000;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileHash {
    pub algo: String,
    pub hex: String,
    pub bytes: u64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TimeParts {
    pub unix_seconds: i64,
    pub unix_millis: i64,
    pub iso_utc: String,
    pub rfc2822: String,
}

pub fn json_convert(text: &str, pretty: bool) -> AppResult<String> {
    if text.len() > TEXT_LIMIT {
        return Err(fail("That JSON is larger than 5 MB."));
    }
    let value: serde_json::Value =
        serde_json::from_str(text).map_err(|err| fail(format!("Invalid JSON: {err}")))?;
    if pretty {
        Ok(serde_json::to_string_pretty(&value)?)
    } else {
        Ok(serde_json::to_string(&value)?)
    }
}

pub fn base64_convert(text: &str, decode: bool, url_safe: bool) -> AppResult<String> {
    if text.len() > TEXT_LIMIT {
        return Err(fail("That text is larger than 5 MB."));
    }
    if decode {
        let trimmed = text.trim();
        let bytes = decode_base64(trimmed)
            .map_err(|_| fail("That is not valid Base64."))?;
        String::from_utf8(bytes).map_err(|_| fail("The decoded bytes are not UTF-8 text."))
    } else {
        let encoded = if url_safe {
            base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(text.as_bytes())
        } else {
            base64::engine::general_purpose::STANDARD.encode(text.as_bytes())
        };
        Ok(encoded)
    }
}

fn decode_base64(text: &str) -> Result<Vec<u8>, ()> {
    use base64::engine::general_purpose::{STANDARD, STANDARD_NO_PAD, URL_SAFE, URL_SAFE_NO_PAD};
    STANDARD
        .decode(text)
        .or_else(|_| STANDARD_NO_PAD.decode(text))
        .or_else(|_| URL_SAFE.decode(text))
        .or_else(|_| URL_SAFE_NO_PAD.decode(text))
        .map_err(|_| ())
}

pub fn url_convert(text: &str, decode: bool) -> AppResult<String> {
    if text.len() > TEXT_LIMIT {
        return Err(fail("That text is larger than 5 MB."));
    }
    if decode {
        urlencoding::decode(text)
            .map(|value| value.into_owned())
            .map_err(|err| fail(format!("Could not decode the URL: {err}")))
    } else {
        Ok(urlencoding::encode(text).into_owned())
    }
}

pub fn hash_text(text: &str, algo: &str) -> AppResult<String> {
    if text.len() > TEXT_LIMIT {
        return Err(fail("That text is larger than 5 MB."));
    }
    hash_reader(std::io::Cursor::new(text.as_bytes()), algo)
}

pub fn hash_file(path: &Path, algo: &str) -> AppResult<FileHash> {
    let file = std::fs::File::open(path)
        .map_err(|err| fail(format!("Could not open the file: {err}")))?;
    let bytes = file.metadata().map(|meta| meta.len()).unwrap_or(0);
    let hex = hash_reader(file, algo)?;
    Ok(FileHash {
        algo: normalize_algo(algo)?.to_string(),
        hex,
        bytes,
    })
}

fn normalize_algo(algo: &str) -> AppResult<&'static str> {
    match algo.trim().to_ascii_lowercase().as_str() {
        "md5" => Ok("md5"),
        "sha1" | "sha-1" => Ok("sha1"),
        "sha256" | "sha-256" => Ok("sha256"),
        "sha512" | "sha-512" => Ok("sha512"),
        other => Err(fail(format!(
            "\"{other}\" is not a supported hash. Use MD5, SHA-1, SHA-256, or SHA-512."
        ))),
    }
}

fn hash_reader(reader: impl Read, algo: &str) -> AppResult<String> {
    match normalize_algo(algo)? {
        "md5" => digest_reader::<md5::Md5>(reader),
        "sha1" => digest_reader::<sha1::Sha1>(reader),
        "sha256" => digest_reader::<sha2::Sha256>(reader),
        "sha512" => digest_reader::<sha2::Sha512>(reader),
        _ => Err(fail("Unsupported hash.")),
    }
}

fn digest_reader<D: Digest>(mut reader: impl Read) -> AppResult<String> {
    let mut hasher = D::new();
    let mut buffer = [0_u8; 65_536];
    loop {
        let read = reader.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hex::encode(hasher.finalize()))
}

pub fn uuids(version: &str, count: u32) -> AppResult<Vec<String>> {
    let count = count.clamp(1, 32);
    let mut values = Vec::with_capacity(count as usize);
    for _ in 0..count {
        let id = match version.trim().to_ascii_lowercase().as_str() {
            "v4" | "4" => uuid::Uuid::new_v4(),
            "v7" | "7" => uuid::Uuid::now_v7(),
            _ => return Err(fail("Choose UUID v4 or v7.")),
        };
        values.push(id.to_string());
    }
    Ok(values)
}

pub fn describe_time(input: Option<i64>) -> AppResult<TimeParts> {
    let millis = match input {
        None => chrono::Utc::now().timestamp_millis(),
        Some(value) if value.abs() > 10_000_000_000 => value,
        Some(value) => value.saturating_mul(1000),
    };
    let stamp = chrono::DateTime::<chrono::Utc>::from_timestamp_millis(millis)
        .ok_or_else(|| fail("That timestamp is out of range."))?;
    Ok(TimeParts {
        unix_seconds: stamp.timestamp(),
        unix_millis: stamp.timestamp_millis(),
        iso_utc: stamp.to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
        rfc2822: stamp.to_rfc2822(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_formats_and_rejects_garbage() {
        let pretty = json_convert(r#"{"b":1,"a":[true]}"#, true).unwrap();
        assert!(pretty.contains('\n'));
        assert!(json_convert("{", true).is_err());
    }

    #[test]
    fn base64_and_url_round_trip() {
        let encoded = base64_convert("One Kit", false, false).unwrap();
        assert_eq!(base64_convert(&encoded, true, false).unwrap(), "One Kit");
        let url = url_convert("a b/c?", false).unwrap();
        assert_eq!(url_convert(&url, true).unwrap(), "a b/c?");
    }

    #[test]
    fn known_sha256() {
        let hash = hash_text("onekit", "sha256").unwrap();
        assert_eq!(
            hash,
            "7d774687648293beb3812814d7cd7819077449871dabe72266a335f6c2430c14"
        );
        let file = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(file.path(), b"onekit").unwrap();
        let hashed = hash_file(file.path(), "sha-256").unwrap();
        assert_eq!(hashed.hex, hash);
        assert_eq!(hashed.bytes, 6);
    }

    #[test]
    fn uuid_versions_and_time() {
        let v4 = uuids("v4", 2).unwrap();
        assert_eq!(v4.len(), 2);
        assert_eq!(v4[0].chars().nth(14), Some('4'));
        let v7 = uuids("v7", 1).unwrap();
        assert_eq!(v7[0].chars().nth(14), Some('7'));
        let parts = describe_time(Some(0)).unwrap();
        assert_eq!(parts.unix_seconds, 0);
        assert!(parts.iso_utc.starts_with("1970-01-01"));
    }
}

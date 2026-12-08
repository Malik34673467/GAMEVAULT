//! ArtworkService: user-provided covers and backgrounds.
//!
//! The chosen image is *copied* into the app's artwork folder; the user's
//! original file is never moved or modified. Only copies inside the artwork
//! folder are ever deleted.

use std::path::{Path, PathBuf};

use rusqlite::{params, OptionalExtension};

use crate::db::Database;
use crate::error::{CoreError, CoreResult};
use crate::models::ArtworkKind;
use crate::services::library::ensure_exists;

const MAX_BYTES: u64 = 25 * 1024 * 1024;

/// Detects the image type from the file header (not from the name).
fn sniff_extension(header: &[u8]) -> Option<&'static str> {
    if header.starts_with(&[0x89, b'P', b'N', b'G']) {
        Some("png")
    } else if header.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("jpg")
    } else if header.len() >= 12 && &header[0..4] == b"RIFF" && &header[8..12] == b"WEBP" {
        Some("webp")
    } else if header.starts_with(b"GIF8") {
        Some("gif")
    } else {
        None
    }
}

fn read_header(path: &Path) -> CoreResult<Vec<u8>> {
    use std::io::Read;
    let mut f = std::fs::File::open(path)?;
    let mut buf = vec![0u8; 16];
    let n = f.read(&mut buf)?;
    buf.truncate(n);
    Ok(buf)
}

/// True if `file` lies inside `dir` (after resolving `..` and links).
fn is_inside(file: &Path, dir: &Path) -> bool {
    match (file.canonicalize(), dir.canonicalize()) {
        (Ok(f), Ok(d)) => f.starts_with(d),
        _ => false,
    }
}

fn remove_owned_file(path: &str, artwork_dir: &Path) {
    let p = Path::new(path);
    if is_inside(p, artwork_dir) {
        if let Err(e) = std::fs::remove_file(p) {
            log::warn!("could not remove old artwork file: {e}");
        }
    } else {
        log::warn!("refusing to delete artwork outside the artwork folder");
    }
}

/// Copies `source` into the artwork folder and makes it the game's custom artwork.
pub fn set_custom(
    db: &Database,
    artwork_dir: &Path,
    game_id: i64,
    kind: ArtworkKind,
    source: &str,
) -> CoreResult<String> {
    ensure_exists(&*db.conn()?, game_id)?;
    let src = PathBuf::from(source.trim());
    if !src.is_absolute() {
        return Err(CoreError::validation("path", "not_absolute"));
    }
    let meta = std::fs::metadata(&src).map_err(|_| CoreError::validation("path", "not_found"))?;
    if !meta.is_file() {
        return Err(CoreError::validation("path", "not_a_file"));
    }
    if meta.len() > MAX_BYTES {
        return Err(CoreError::validation("path", "file_too_large"));
    }
    let ext = sniff_extension(&read_header(&src)?)
        .ok_or(CoreError::validation("path", "unsupported_image"))?;

    let game_dir = artwork_dir.join(game_id.to_string());
    std::fs::create_dir_all(&game_dir)?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let target = game_dir.join(format!("{}-{stamp}.{ext}", kind.as_str()));
    // Copy to a temporary name first, then rename: a half-written file never becomes active.
    let tmp = target.with_extension("part");
    std::fs::copy(&src, &tmp)?;
    std::fs::rename(&tmp, &target)?;
    let target_str = target.to_string_lossy().into_owned();

    let previous: Option<String> = {
        let conn = db.conn()?;
        let prev = conn
            .query_row(
                "SELECT file_path FROM artwork WHERE game_id = ?1 AND kind = ?2 AND source = 'custom'",
                params![game_id, kind.as_str()],
                |r| r.get(0),
            )
            .optional()?;
        let res = conn.execute(
            "INSERT INTO artwork(game_id, kind, source, file_path) VALUES (?1, ?2, 'custom', ?3)
             ON CONFLICT(game_id, kind, source) DO UPDATE SET file_path = excluded.file_path,
               created_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')",
            params![game_id, kind.as_str(), target_str],
        );
        if let Err(e) = res {
            let _ = std::fs::remove_file(&target);
            return Err(e.into());
        }
        prev
    };
    if let Some(prev) = previous {
        remove_owned_file(&prev, artwork_dir);
    }
    Ok(target_str)
}

/// Removes the custom artwork of the given kind (falls back to default artwork).
pub fn reset(db: &Database, artwork_dir: &Path, game_id: i64, kind: ArtworkKind) -> CoreResult<()> {
    let conn = db.conn()?;
    ensure_exists(&conn, game_id)?;
    let prev: Option<String> = conn
        .query_row(
            "SELECT file_path FROM artwork WHERE game_id = ?1 AND kind = ?2 AND source = 'custom'",
            params![game_id, kind.as_str()],
            |r| r.get(0),
        )
        .optional()?;
    conn.execute(
        "DELETE FROM artwork WHERE game_id = ?1 AND kind = ?2 AND source = 'custom'",
        params![game_id, kind.as_str()],
    )?;
    drop(conn);
    if let Some(prev) = prev {
        remove_owned_file(&prev, artwork_dir);
    }
    Ok(())
}

/// Deletes artwork copies after a game was removed from the library.
pub fn delete_files(artwork_dir: &Path, files: &[String]) {
    for f in files {
        remove_owned_file(f, artwork_dir);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::library::{self, tests::input};

    const PNG: &[u8] = &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 0];

    #[test]
    fn copies_custom_cover_and_replaces_old_copy() {
        let tmp = tempfile::tempdir().unwrap();
        let art_dir = tmp.path().join("artwork");
        let src = tmp.path().join("my cover.png");
        std::fs::write(&src, PNG).unwrap();

        let db = Database::open_in_memory().unwrap();
        let gid = library::add_manual_game(&db, input("Tunic"), false)
            .unwrap()
            .summary
            .id;

        let first = set_custom(
            &db,
            &art_dir,
            gid,
            ArtworkKind::Cover,
            &src.to_string_lossy(),
        )
        .unwrap();
        assert!(Path::new(&first).exists());
        assert!(src.exists(), "original must stay untouched");
        assert_eq!(
            library::get_game(&db, gid)
                .unwrap()
                .summary
                .cover_path
                .as_deref(),
            Some(first.as_str())
        );

        std::thread::sleep(std::time::Duration::from_millis(5));
        let second = set_custom(
            &db,
            &art_dir,
            gid,
            ArtworkKind::Cover,
            &src.to_string_lossy(),
        )
        .unwrap();
        assert_ne!(first, second);
        assert!(!Path::new(&first).exists(), "old copy removed");

        reset(&db, &art_dir, gid, ArtworkKind::Cover).unwrap();
        assert!(!Path::new(&second).exists());
        assert!(src.exists());
        assert_eq!(
            library::get_game(&db, gid).unwrap().summary.cover_path,
            None
        );
    }

    #[test]
    fn rejects_non_images_and_never_deletes_outside_files() {
        let tmp = tempfile::tempdir().unwrap();
        let art_dir = tmp.path().join("artwork");
        std::fs::create_dir_all(&art_dir).unwrap();
        let fake = tmp.path().join("virus.png");
        std::fs::write(&fake, b"MZ this is not an image").unwrap();

        let db = Database::open_in_memory().unwrap();
        let gid = library::add_manual_game(&db, input("Tunic"), false)
            .unwrap()
            .summary
            .id;
        assert!(matches!(
            set_custom(
                &db,
                &art_dir,
                gid,
                ArtworkKind::Cover,
                &fake.to_string_lossy()
            ),
            Err(CoreError::Validation {
                reason: "unsupported_image",
                ..
            })
        ));

        // A record pointing outside the artwork folder must never cause a deletion.
        let outside = tmp.path().join("precious.png");
        std::fs::write(&outside, PNG).unwrap();
        db.conn().unwrap().execute(
            "INSERT INTO artwork(game_id, kind, source, file_path) VALUES (?1, 'cover', 'custom', ?2)",
            params![gid, outside.to_string_lossy()],
        ).unwrap();
        reset(&db, &art_dir, gid, ArtworkKind::Cover).unwrap();
        assert!(outside.exists());
    }
}

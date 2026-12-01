//! The zip container: every part deflated, in the order given.

use crate::error::DocxError;
use std::io::{Cursor, Write};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

pub fn zip_files(files: &[(String, Vec<u8>)]) -> Result<Vec<u8>, DocxError> {
    let mut z = ZipWriter::new(Cursor::new(Vec::new()));
    let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    for (name, data) in files {
        z.start_file(name, opts).map_err(|e| DocxError::render(format!("zip: {name}: {e}")))?;
        z.write_all(data).map_err(|e| DocxError::render(format!("zip: {name}: {e}")))?;
    }
    let cursor = z.finish().map_err(|e| DocxError::render(format!("zip: {e}")))?;
    Ok(cursor.into_inner())
}

/// The parts of a package, in archive order (to compare two packages part by part: the container's own bytes depend on the deflate implementation).
pub fn read_parts(zip: &[u8]) -> Result<Vec<(String, Vec<u8>)>, DocxError> {
    use std::io::Read;
    let mut archive = zip::ZipArchive::new(Cursor::new(zip)).map_err(|e| DocxError::render(format!("not a zip archive: {e}")))?;
    let mut out = Vec::with_capacity(archive.len());
    for i in 0..archive.len() {
        let mut f = archive.by_index(i).map_err(|e| DocxError::render(format!("zip entry {i}: {e}")))?;
        let name = f.name().map(|n| n.to_string()).map_err(|e| DocxError::render(format!("zip entry {i}: name: {e}")))?;
        let mut data = Vec::new();
        f.read_to_end(&mut data).map_err(|e| DocxError::render(format!("zip entry {name}: {e}")))?;
        out.push((name, data));
    }
    Ok(out)
}

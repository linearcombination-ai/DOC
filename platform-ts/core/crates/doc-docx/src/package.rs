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

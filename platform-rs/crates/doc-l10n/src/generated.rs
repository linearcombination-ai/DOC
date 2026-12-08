//! The "Generated on ..." line of a DOC Bible document: the one text the Word file's footer and the PDF's footer are both made from.
//!
//! **The words** are the catalog message `doc_generated_on` ("Generated on {timestamp}"; the 37 machine drafts are DOC's own words, read only under the draft approval
//! setting), resolved with the document's label set like every other DOC label.
//!
//! **The time** is the document's generation time in UTC (the clock the job daemon reads, `DOC_JOBD_FIXED_CLOCK_UNIX` in tests), printed by [`iso_timestamp`]: ISO,
//! `YYYY-MM-DD HH:MM:SS`, 24 hour, Western digits, in every language (captain, 2026-12-08). It is the one function the three apps share (DOC, STET and Passages): the
//! language never changes the shape of the time.

use crate::LabelSet;

/// The generation time, civil, UTC.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Moment {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
}

/// The ISO timestamp every generated document prints, `2026-12-08 09:05:07` (UTC, Western digits whatever the language, 24 hour, zero padded). The one function the
/// DOC, STET and Passages footers share.
pub fn iso_timestamp(year: i32, month: u32, day: u32, hour: u32, minute: u32, second: u32) -> String {
    format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02}")
}

impl Moment {
    /// [`iso_timestamp`] of this moment.
    pub fn iso(&self) -> String {
        iso_timestamp(self.year, self.month, self.day, self.hour, self.minute, self.second)
    }
}

impl crate::Labeler {
    /// "Generated on 2026-12-08 09:05:07": the message `doc_generated_on` of the set with the time in ISO form, whatever the language.
    pub fn generated_on(&self, set: &LabelSet, now: &Moment) -> String {
        set.fmt("doc_generated_on", &[("timestamp", now.iso().as_str().into())])
    }
}

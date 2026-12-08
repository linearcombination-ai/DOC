//! The "Generated on ..." line of a DOC Bible document: the one text the Word file's footer and the PDF's footer are both made from.
//!
//! **The words** are the catalog message `doc_generated_on` ("Generated on {timestamp}"; the 37 machine drafts are DOC's own words, read only under the draft approval
//! setting), resolved with the document's label set like every other DOC label.
//!
//! **The time** is the document's generation time in UTC (the clock the job daemon reads, `DOC_JOBD_FIXED_CLOCK_UNIX` in tests), as STET and Passages print it, with Western
//! digits in every language (decision G2): the format is the label language's own **approved** `stet_date_format` (the thirteen STET languages: `%d/%m/%Y %H:%M:%S`,
//! `%d.%m.%Y ...`, English `%m/%d/%Y %H:%M:%S`) so a DOC document and a STET document in the same language write the time alike; a language with no approved STET format
//! (every other language, and every draft) has [`ISO_FORMAT`], the unambiguous `YYYY-MM-DD HH:MM:SS` that Passages prints. All formats are 24 hour.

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

/// The format of a language that has no approved STET date format: `2026-12-08 09:05:07`.
pub const ISO_FORMAT: &str = "%Y-%m-%d %H:%M:%S";

/// `datetime.strftime` for the directives the formats use (`%d %m %Y %H %M %S %%`); an unknown directive is written as it stands.
pub fn strftime(fmt: &str, now: &Moment) -> String {
    let mut out = String::new();
    let mut chars = fmt.chars();
    while let Some(c) = chars.next() {
        if c != '%' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('d') => out.push_str(&format!("{:02}", now.day)),
            Some('m') => out.push_str(&format!("{:02}", now.month)),
            Some('Y') => out.push_str(&format!("{:04}", now.year)),
            Some('H') => out.push_str(&format!("{:02}", now.hour)),
            Some('M') => out.push_str(&format!("{:02}", now.minute)),
            Some('S') => out.push_str(&format!("{:02}", now.second)),
            Some('%') => out.push('%'),
            Some(other) => {
                out.push('%');
                out.push(other);
            }
            None => out.push('%'),
        }
    }
    out
}

impl crate::Labeler {
    /// The timestamp format of a label set: the language's approved `stet_date_format`, else [`ISO_FORMAT`].
    pub fn date_format(&self, set: &LabelSet) -> String {
        self.store().readable_approved(&set.language, "stet_date_format").and_then(|e| e.message.plain().map(str::to_string)).unwrap_or_else(|| ISO_FORMAT.to_string())
    }

    /// "Generated on 12/08/2026 09:05:07": the message `doc_generated_on` of the set with the time in the set's format.
    pub fn generated_on(&self, set: &LabelSet, now: &Moment) -> String {
        let stamp = strftime(&self.date_format(set), now);
        set.fmt("doc_generated_on", &[("timestamp", stamp.as_str().into())])
    }
}

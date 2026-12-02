//! WordprocessingML text the way python-docx 1.2.0 reads it: a paragraph's text is its direct `w:r` and `w:hyperlink` children's, a run's text is its
//! direct `w:t`, `w:tab`, `w:br`, `w:cr`, `w:noBreakHyphen` and `w:ptab` children's; everything else (text inside `w:ins`, `w:smartTag`, `w:fldSimple`, a
//! content control within a paragraph) is not read.

use roxmltree::Node;

pub const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";

pub fn is_w(n: Node<'_, '_>, name: &str) -> bool {
    n.is_element() && n.tag_name().namespace() == Some(W) && n.tag_name().name() == name
}

/// An attribute in the WordprocessingML namespace (`w:val`): python-docx reads no other.
pub fn attr<'a>(n: Node<'a, '_>, name: &str) -> Option<&'a str> {
    n.attribute((W, name))
}

/// `Run.text`.
fn run_text(r: Node<'_, '_>, out: &mut String, odd_breaks: &mut usize) {
    for e in r.children().filter(|n| n.is_element() && n.tag_name().namespace() == Some(W)) {
        match e.tag_name().name() {
            "t" => out.push_str(e.text().unwrap_or("")),
            "tab" | "ptab" => out.push('\t'),
            "cr" => out.push('\n'),
            "noBreakHyphen" => out.push('-'),
            "br" => match attr(e, "type") {
                None | Some("textWrapping") => out.push('\n'),
                Some("page" | "column") => {}
                Some(_) => *odd_breaks += 1,
            },
            _ => {}
        }
    }
}

/// `Paragraph.text`; `odd_breaks` counts `w:br` of a type python-docx would refuse.
pub fn paragraph_text(p: Node<'_, '_>, odd_breaks: &mut usize) -> String {
    let mut out = String::new();
    for e in p.children().filter(|n| n.is_element() && n.tag_name().namespace() == Some(W)) {
        match e.tag_name().name() {
            "r" => run_text(e, &mut out, odd_breaks),
            "hyperlink" => {
                for r in e.children().filter(|n| is_w(*n, "r")) {
                    run_text(r, &mut out, odd_breaks);
                }
            }
            _ => {}
        }
    }
    out
}

/// How many `w:t` elements a paragraph's text is made of, and how many `w:t` it holds in all: the difference is text no consumer reads. The names of the
/// elements the lost text sits in are added to `wrappers`.
pub fn lost_text(p: Node<'_, '_>, wrappers: &mut Vec<String>) -> usize {
    fn read(n: Node<'_, '_>) -> bool {
        // a `w:t` is read when its run is a direct child of the paragraph, or of a direct `w:hyperlink` child of it
        n.parent().is_some_and(|run| {
            is_w(run, "r") && run.parent().is_some_and(|gp| gp.parent().is_some_and(|ggp| is_w(gp, "p") || (is_w(gp, "hyperlink") && is_w(ggp, "p"))))
        })
    }
    let mut lost = 0;
    for t in p.descendants().filter(|n| is_w(*n, "t") && n.text().is_some_and(|x| !x.is_empty())) {
        if !read(t) {
            lost += 1;
            let wrapper = t.ancestors().skip(1).find(|a| !is_w(*a, "r")).map_or("?", |a| a.tag_name().name()).to_string();
            if !wrappers.contains(&wrapper) {
                wrappers.push(wrapper);
            }
        }
    }
    lost
}

/// Text of everything under `n` (all `w:t`), for saying how much a skipped block held.
pub fn all_text_len(n: Node<'_, '_>) -> usize {
    n.descendants().filter(|d| is_w(*d, "t")).map(|d| d.text().unwrap_or("").chars().count()).sum()
}

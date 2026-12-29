//! Writing notes or a transcript as a Word document, so they can be shared
//! with people who do not have this app.

use std::io::{Cursor, Write};

use anyhow::Result;
use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag, TagEnd};

#[derive(Clone, Default)]
struct Run {
    text: String,
    bold: bool,
    italic: bool,
    code: bool,
    line_break: bool,
}

fn esc(s: &str) -> String {
    // Control characters are not allowed in XML 1.0.
    s.chars().filter(|c| !c.is_control() || *c == '\t').collect::<String>().replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

fn runs_xml(runs: &[Run]) -> String {
    let mut out = String::new();
    for r in runs {
        if r.line_break {
            out.push_str("<w:r><w:br/></w:r>");
            continue;
        }
        let mut props = String::new();
        if r.bold {
            props.push_str("<w:b/>");
        }
        if r.italic {
            props.push_str("<w:i/>");
        }
        if r.code {
            props.push_str(r#"<w:rFonts w:ascii="Consolas" w:hAnsi="Consolas"/>"#);
        }
        // A tab inside the text separates a list marker from its item.
        for (i, part) in r.text.split('\t').enumerate() {
            if i > 0 {
                out.push_str("<w:r><w:tab/></w:r>");
            }
            if !part.is_empty() {
                out.push_str(&format!(r#"<w:r><w:rPr>{props}</w:rPr><w:t xml:space="preserve">{}</w:t></w:r>"#, esc(part)));
            }
        }
    }
    out
}

fn para(style: Option<&str>, indent: usize, runs: &[Run]) -> String {
    let mut props = String::new();
    if let Some(style) = style {
        props.push_str(&format!(r#"<w:pStyle w:val="{style}"/>"#));
    }
    if indent > 0 {
        props.push_str(&format!(r#"<w:ind w:left="{}" w:hanging="360"/>"#, indent * 360 + 60));
    }
    format!("<w:p><w:pPr>{props}</w:pPr>{}</w:p>", runs_xml(runs))
}

fn table_xml(rows: &[Vec<Vec<Run>>]) -> String {
    let border = |side: &str| format!(r#"<w:{side} w:val="single" w:sz="4" w:space="0" w:color="999999"/>"#);
    let borders: String = ["top", "left", "bottom", "right", "insideH", "insideV"].iter().map(|s| border(s)).collect();
    let mut out = format!(r#"<w:tbl><w:tblPr><w:tblW w:w="5000" w:type="pct"/><w:tblBorders>{borders}</w:tblBorders></w:tblPr>"#);
    for (i, row) in rows.iter().enumerate() {
        out.push_str("<w:tr>");
        for cell in row {
            let mut cell = cell.clone();
            if i == 0 {
                cell.iter_mut().for_each(|r| r.bold = true);
            }
            out.push_str(&format!("<w:tc>{}</w:tc>", para(None, 0, &cell)));
        }
        out.push_str("</w:tr>");
    }
    out.push_str("</w:tbl><w:p/>");
    out
}

/// The body of the document: Markdown turned into Word paragraphs.
fn body(markdown: &str) -> String {
    let mut out = String::new();
    let mut runs: Vec<Run> = Vec::new();
    let (mut bold, mut italic) = (0u32, 0u32);
    let mut style: Option<&'static str> = None;
    // One entry per open list: the next number, or None for bullets.
    let mut lists: Vec<Option<u64>> = Vec::new();
    let mut in_code = false;
    let mut rows: Vec<Vec<Vec<Run>>> = Vec::new();
    let mut in_table = false;

    let flush = |out: &mut String, runs: &mut Vec<Run>, style: Option<&str>, depth: usize| {
        if !runs.is_empty() {
            out.push_str(&para(style, depth, runs));
            runs.clear();
        }
    };

    for event in Parser::new_ext(markdown, Options::ENABLE_TABLES | Options::ENABLE_TASKLISTS | Options::ENABLE_STRIKETHROUGH) {
        match event {
            Event::Start(tag) => match tag {
                Tag::Heading { level, .. } => {
                    flush(&mut out, &mut runs, style, lists.len());
                    style = Some(match level {
                        HeadingLevel::H1 => "Heading1",
                        HeadingLevel::H2 => "Heading2",
                        _ => "Heading3",
                    });
                }
                Tag::List(start) => {
                    // Text of an item that comes before its nested list.
                    flush(&mut out, &mut runs, style, lists.len());
                    lists.push(start);
                }
                Tag::Item => {
                    flush(&mut out, &mut runs, style, lists.len());
                    let marker = match lists.last_mut() {
                        Some(Some(n)) => {
                            *n += 1;
                            format!("{}.\t", *n - 1)
                        }
                        _ => "•\t".to_string(),
                    };
                    runs.push(Run { text: marker, ..Default::default() });
                }
                Tag::Strong => bold += 1,
                Tag::Emphasis => italic += 1,
                Tag::CodeBlock(_) => {
                    flush(&mut out, &mut runs, style, lists.len());
                    in_code = true;
                }
                Tag::Table(_) => {
                    flush(&mut out, &mut runs, style, lists.len());
                    in_table = true;
                    rows.clear();
                }
                Tag::TableHead | Tag::TableRow => rows.push(Vec::new()),
                _ => {}
            },
            Event::End(tag) => match tag {
                TagEnd::Heading(_) => {
                    flush(&mut out, &mut runs, style, 0);
                    style = None;
                }
                TagEnd::Paragraph | TagEnd::Item => flush(&mut out, &mut runs, style, lists.len()),
                TagEnd::List(_) => {
                    flush(&mut out, &mut runs, style, lists.len());
                    lists.pop();
                }
                TagEnd::Strong => bold = bold.saturating_sub(1),
                TagEnd::Emphasis => italic = italic.saturating_sub(1),
                TagEnd::CodeBlock => {
                    flush(&mut out, &mut runs, style, lists.len());
                    in_code = false;
                }
                TagEnd::TableCell => {
                    if let Some(row) = rows.last_mut() {
                        row.push(std::mem::take(&mut runs));
                    }
                }
                TagEnd::Table => {
                    out.push_str(&table_xml(&rows));
                    in_table = false;
                }
                _ => {}
            },
            Event::Text(text) => {
                if in_code {
                    for (i, line) in text.trim_end_matches('\n').split('\n').enumerate() {
                        if i > 0 {
                            runs.push(Run { line_break: true, ..Default::default() });
                        }
                        runs.push(Run { text: line.replace('\t', "    "), code: true, ..Default::default() });
                    }
                } else {
                    runs.push(Run { text: text.replace('\t', " "), bold: bold > 0, italic: italic > 0, ..Default::default() });
                }
            }
            // Angle brackets in notes are meant literally, not as HTML.
            Event::Html(text) | Event::InlineHtml(text) => runs.push(Run { text: text.replace('\t', " "), bold: bold > 0, italic: italic > 0, ..Default::default() }),
            Event::Code(text) => runs.push(Run { text: text.replace('\t', " "), bold: bold > 0, italic: italic > 0, code: true, ..Default::default() }),
            Event::TaskListMarker(done) => {
                // Replace the bullet with a box.
                if let Some(marker) = runs.last_mut() {
                    marker.text = if done { "☑\t".into() } else { "☐\t".into() };
                }
            }
            Event::SoftBreak => runs.push(Run { text: " ".into(), ..Default::default() }),
            Event::HardBreak => runs.push(Run { line_break: true, ..Default::default() }),
            Event::Rule => {
                flush(&mut out, &mut runs, style, lists.len());
                out.push_str(r#"<w:p><w:pPr><w:pBdr><w:bottom w:val="single" w:sz="6" w:space="1" w:color="999999"/></w:pBdr></w:pPr></w:p>"#);
            }
            _ => {}
        }
        let _ = in_table;
    }
    flush(&mut out, &mut runs, style, lists.len());
    out
}

const CONTENT_TYPES: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/><Override PartName="/word/footer1.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.footer+xml"/><Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/></Types>"#;
const RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#;
const DOC_RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/footer" Target="footer1.xml"/></Relationships>"#;
const STYLES: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Calibri" w:hAnsi="Calibri" w:cs="Calibri"/><w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr></w:rPrDefault><w:pPrDefault><w:pPr><w:spacing w:after="120" w:line="276" w:lineRule="auto"/></w:pPr></w:pPrDefault></w:docDefaults><w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/></w:style><w:style w:type="paragraph" w:styleId="Title"><w:name w:val="Title"/><w:basedOn w:val="Normal"/><w:pPr><w:spacing w:after="60"/></w:pPr><w:rPr><w:b/><w:sz w:val="40"/><w:szCs w:val="40"/></w:rPr></w:style><w:style w:type="paragraph" w:styleId="Subtitle"><w:name w:val="Subtitle"/><w:basedOn w:val="Normal"/><w:pPr><w:spacing w:after="320"/></w:pPr><w:rPr><w:color w:val="666666"/><w:sz w:val="20"/></w:rPr></w:style><w:style w:type="paragraph" w:styleId="Closing"><w:name w:val="Closing"/><w:basedOn w:val="Normal"/><w:pPr><w:pBdr><w:top w:val="single" w:sz="6" w:space="8" w:color="999999"/></w:pBdr><w:spacing w:before="480" w:after="0"/></w:pPr><w:rPr><w:color w:val="444444"/><w:sz w:val="18"/><w:szCs w:val="18"/></w:rPr></w:style><w:style w:type="paragraph" w:styleId="Footer"><w:name w:val="footer"/><w:basedOn w:val="Normal"/><w:pPr><w:tabs><w:tab w:val="right" w:pos="9306"/></w:tabs><w:spacing w:after="0"/></w:pPr><w:rPr><w:color w:val="666666"/><w:sz w:val="17"/><w:szCs w:val="17"/></w:rPr></w:style><w:style w:type="paragraph" w:styleId="Heading1"><w:name w:val="heading 1"/><w:basedOn w:val="Normal"/><w:pPr><w:keepNext/><w:spacing w:before="320" w:after="120"/><w:outlineLvl w:val="0"/></w:pPr><w:rPr><w:b/><w:sz w:val="32"/><w:szCs w:val="32"/></w:rPr></w:style><w:style w:type="paragraph" w:styleId="Heading2"><w:name w:val="heading 2"/><w:basedOn w:val="Normal"/><w:pPr><w:keepNext/><w:spacing w:before="280" w:after="100"/><w:outlineLvl w:val="1"/></w:pPr><w:rPr><w:b/><w:sz w:val="26"/><w:szCs w:val="26"/></w:rPr></w:style><w:style w:type="paragraph" w:styleId="Heading3"><w:name w:val="heading 3"/><w:basedOn w:val="Normal"/><w:pPr><w:keepNext/><w:spacing w:before="200" w:after="80"/><w:outlineLvl w:val="2"/></w:pPr><w:rPr><w:b/><w:sz w:val="23"/><w:szCs w:val="23"/></w:rPr></w:style></w:styles>"#;

/// The line that closes an exported document.
pub const MADE_WITH: &str = "prepared with Potluck · potluck.mguptahub.com";

/// A Word document of `markdown`. Notes that open with a heading of their
/// own are titled by it; anything else is titled `title`. `foot` goes at the
/// foot of every page, across from the page's number. `kind` is what the
/// document holds: "Notes" or "Transcript".
pub fn docx(kind: &str, title: &str, foot: &str, markdown: &str) -> Result<Vec<u8>> {
    let text = |s: &str| vec![Run { text: s.replace('\t', " "), ..Default::default() }];
    let own = markdown.trim_start().starts_with("# ");
    let top = if own { String::new() } else { para(Some("Title"), 0, &text(title)) };
    let document = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><w:body>{top}{}{}<w:sectPr><w:footerReference w:type="default" r:id="rId2"/><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1300" w:right="1300" w:bottom="1300" w:left="1300" w:header="708" w:footer="708" w:gutter="0"/></w:sectPr></w:body></w:document>"#,
        body(markdown),
        // The name of the app that made the document, under a rule.
        para(Some("Closing"), 0, &text(&format!("{kind} {MADE_WITH}")))
    );
    let field = |name: &str| format!(r#"<w:fldSimple w:instr=" {name} "><w:r><w:t>1</w:t></w:r></w:fldSimple>"#);
    let footer = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:ftr xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:p><w:pPr><w:pStyle w:val="Footer"/></w:pPr><w:r><w:t xml:space="preserve">{}</w:t></w:r><w:r><w:tab/></w:r><w:r><w:t xml:space="preserve">Page </w:t></w:r>{}<w:r><w:t xml:space="preserve"> of </w:t></w:r>{}</w:p></w:ftr>"#,
        esc(&foot.replace('\t', " ")),
        field("PAGE"),
        field("NUMPAGES")
    );
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for (name, content) in [("[Content_Types].xml", CONTENT_TYPES), ("_rels/.rels", RELS), ("word/_rels/document.xml.rels", DOC_RELS), ("word/styles.xml", STYLES), ("word/footer1.xml", footer.as_str()), ("word/document.xml", document.as_str())] {
        zip.start_file(name, options)?;
        zip.write_all(content.as_bytes())?;
    }
    Ok(zip.finish()?.into_inner())
}

/// A file name that is safe on both macOS and Windows.
pub fn file_name(title: &str) -> String {
    let name: String = title.chars().map(|c| if c.is_control() || r#"/\:*?"<>|"#.contains(c) { ' ' } else { c }).collect();
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    let name: String = name.trim_matches('.').chars().take(100).collect();
    if name.is_empty() { "Recording".into() } else { name }
}

/// Writes a line at the foot of every page of a PDF: `left` at the left
/// margin, and "Page 2 of 5" at the right. `side` and `up` are where it
/// sits, in points from the edges of the paper.
pub fn foot_pages(pdf: &[u8], left: &str, side: f32, up: f32) -> Result<Vec<u8>> {
    use lopdf::{Dictionary, Document, Object, Stream};
    const FONT: &str = "PotluckFoot";
    const SIZE: f32 = 8.5;
    // Text as the standard Latin encoding holds it; anything else is left out.
    fn latin(text: &str) -> Vec<u8> {
        let mut out = Vec::new();
        for c in text.chars() {
            let byte = match c {
                '(' | ')' | '\\' => {
                    out.push(b'\\');
                    c as u8
                }
                ' '..='~' => c as u8,
                '\u{a0}' | '\u{202f}' | '\u{2009}' => b' ',
                '\u{2013}' => 0x96,
                '\u{2014}' => 0x97,
                '\u{a1}'..='\u{ff}' => c as u32 as u8,
                _ => continue,
            };
            out.push(byte);
        }
        out
    }
    // Helvetica's widths for the letters of "Page 2 of 5", in thousandths.
    let width = |text: &str| text.chars().map(|c| match c { ' ' | 'f' => 278.0, 'P' => 667.0, _ => 556.0 }).sum::<f32>() * SIZE / 1000.0;
    let mut doc = Document::load_mem(pdf)?;
    let pages: Vec<lopdf::ObjectId> = doc.get_pages().into_values().collect();
    let mut font = Dictionary::new();
    for (key, value) in [("Type", "Font"), ("Subtype", "Type1"), ("BaseFont", "Helvetica"), ("Encoding", "WinAnsiEncoding")] {
        font.set(key, Object::Name(value.as_bytes().to_vec()));
    }
    let font = doc.add_object(font);
    // The page's own drawing is fenced off, so the line lands where it is put.
    let open = doc.add_object(Stream::new(Dictionary::new(), b"q\n".to_vec()));
    for (n, &page) in pages.iter().enumerate() {
        // The paper's size, from the page or from the tree above it.
        let mut at = page;
        let mut paper = [0.0, 0.0, 595.0, 842.0];
        for _ in 0..8 {
            let Ok(dict) = doc.get_dictionary(at) else { break };
            let found = dict.get(b"MediaBox").ok().and_then(|b| match b {
                Object::Reference(id) => doc.get_object(*id).ok(),
                other => Some(other),
            });
            if let Some(Object::Array(b)) = found {
                let nums: Vec<f32> = b.iter().filter_map(|v| v.as_float().ok()).collect();
                if nums.len() == 4 {
                    paper = [nums[0], nums[1], nums[2], nums[3]];
                }
                break;
            }
            match dict.get(b"Parent").and_then(Object::as_reference) {
                Ok(parent) => at = parent,
                Err(_) => break,
            }
        }
        let right = format!("Page {} of {}", n + 1, pages.len());
        let y = paper[1] + up;
        let mut text = format!("Q\nq\nBT\n/{FONT} {SIZE} Tf\n0.42 g\n1 0 0 1 {:.2} {y:.2} Tm\n(", paper[0] + side).into_bytes();
        text.extend(latin(left));
        text.extend(format!(") Tj\n1 0 0 1 {:.2} {y:.2} Tm\n({right}) Tj\nET\nQ\n", paper[2] - side - width(&right)).into_bytes());
        let close = doc.add_object(Stream::new(Dictionary::new(), text));
        // The font goes among the page's own.
        let shared = match doc.get_or_create_resources(page)?.as_dict_mut()?.get(b"Font") {
            Ok(Object::Reference(id)) => Some(*id),
            _ => None,
        };
        match shared {
            Some(id) => doc.get_dictionary_mut(id)?.set(FONT, font),
            None => {
                let resources = doc.get_or_create_resources(page)?.as_dict_mut()?;
                if !resources.has(b"Font") {
                    resources.set("Font", Dictionary::new());
                }
                resources.get_mut(b"Font")?.as_dict_mut()?.set(FONT, font);
            }
        }
        let dict = doc.get_dictionary_mut(page)?;
        let mut all = vec![Object::Reference(open)];
        match dict.get(b"Contents") {
            Ok(Object::Array(parts)) => all.extend(parts.iter().cloned()),
            Ok(part) => all.push(part.clone()),
            Err(_) => {}
        }
        all.push(Object::Reference(close));
        dict.set("Contents", all);
    }
    let mut out = Vec::new();
    doc.save_to(&mut out)?;
    Ok(out)
}

/// Whether a PDF's pages have nothing drawn on them. A page with even a
/// line of text carries hundreds of bytes of drawing; an empty one, a few.
pub fn is_blank(pdf: &[u8]) -> Result<bool> {
    let doc = lopdf::Document::load_mem(pdf)?;
    let pages = doc.get_pages();
    let drawn: usize = pages.values().map(|&id| doc.get_page_content(id).len()).sum();
    Ok(pages.is_empty() || drawn < 200 * pages.len())
}

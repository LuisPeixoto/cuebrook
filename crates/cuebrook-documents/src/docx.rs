use std::io::{Cursor, Write as _};

use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use crate::{Document, DocumentError, clock, is_rtl};

fn plain(text: &str) -> String {
    let safe = text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;");
    // XML has no place for these, and Word refuses the whole file when there is one.
    safe.chars().filter(|c| !c.is_control() || matches!(c, '\n' | '\t')).collect()
}

/// A stretch of text with a style of its own.
fn run(text: &str, style: &str, rtl: bool) -> String {
    let rtl = if rtl { "<w:rtl/>" } else { "" };
    let lines: Vec<_> =
        plain(text).split('\n').map(|line| format!("<w:t xml:space=\"preserve\">{line}</w:t>")).collect();
    format!("<w:r><w:rPr>{style}{rtl}</w:rPr>{}</w:r>", lines.join("<w:br/>"))
}

fn paragraph(style: &str, rtl: bool, runs: &str) -> String {
    let side = if rtl { "<w:bidi/>" } else { "" };
    format!("<w:p><w:pPr><w:pStyle w:val=\"{style}\"/>{side}</w:pPr>{runs}</w:p>")
}

const TYPES: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/><Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/><Override PartName="/docProps/core.xml" ContentType="application/vnd.openxmlformats-package.core-properties+xml"/></Types>"#;
const LINKS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties" Target="docProps/core.xml"/></Relationships>"#;
const DOCUMENT_LINKS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/></Relationships>"#;
const STYLES: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Calibri" w:hAnsi="Calibri" w:cs="Arial" w:eastAsia="Microsoft YaHei"/><w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr></w:rPrDefault></w:docDefaults><w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/><w:pPr><w:spacing w:after="160" w:line="276" w:lineRule="auto"/></w:pPr></w:style><w:style w:type="paragraph" w:styleId="Title"><w:name w:val="Title"/><w:basedOn w:val="Normal"/><w:pPr><w:spacing w:after="60"/></w:pPr><w:rPr><w:b/><w:sz w:val="40"/><w:szCs w:val="40"/></w:rPr></w:style><w:style w:type="paragraph" w:styleId="Subtitle"><w:name w:val="Subtitle"/><w:basedOn w:val="Normal"/><w:pPr><w:spacing w:after="360"/></w:pPr><w:rPr><w:color w:val="595959"/></w:rPr></w:style><w:style w:type="paragraph" w:styleId="Beside"><w:name w:val="Beside"/><w:basedOn w:val="Normal"/><w:pPr><w:ind w:left="360"/></w:pPr><w:rPr><w:color w:val="404040"/></w:rPr></w:style></w:styles>"#;

/// A document of Word, that LibreOffice and Google Docs open too.
pub fn docx(document: &Document) -> Result<Vec<u8>, DocumentError> {
    let mut body = paragraph("Title", false, &run(&document.title, "", false));
    if !document.subtitle.is_empty() {
        body += &paragraph("Subtitle", false, &run(&document.subtitle, "", false));
    }
    let rtl = is_rtl(&document.language);
    for row in &document.rows {
        let mut runs = String::new();
        if document.times {
            runs += &run(&format!("{}  ", clock(row.from)), "<w:color w:val=\"767676\"/>", false);
        }
        if document.speakers && !row.speaker.is_empty() {
            runs += &run(&format!("{}: ", row.speaker), "<w:b/>", rtl);
        }
        runs += &run(&row.text, "", rtl);
        body += &paragraph("Normal", rtl, &runs);
        if let Some(beside) = &row.beside {
            let rtl = document.beside_language.as_deref().is_some_and(is_rtl);
            body += &paragraph("Beside", rtl, &run(beside, "", rtl));
        }
    }
    let text = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"><w:body>{body}<w:sectPr><w:pgSz w:w=\"11906\" w:h=\"16838\"/><w:pgMar w:top=\"1134\" w:right=\"1134\" w:bottom=\"1134\" w:left=\"1134\" w:header=\"709\" w:footer=\"709\" w:gutter=\"0\"/></w:sectPr></w:body></w:document>"
    );
    let core = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<cp:coreProperties xmlns:cp=\"http://schemas.openxmlformats.org/package/2006/metadata/core-properties\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\"><dc:title>{}</dc:title><dc:language>{}</dc:language></cp:coreProperties>",
        plain(&document.title),
        plain(&document.language)
    );
    let mut out = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, text) in [
        ("[Content_Types].xml", TYPES),
        ("_rels/.rels", LINKS),
        ("word/_rels/document.xml.rels", DOCUMENT_LINKS),
        ("word/styles.xml", STYLES),
        ("word/document.xml", &text),
        ("docProps/core.xml", &core),
    ] {
        out.start_file(name, SimpleFileOptions::default()).map_err(|_| DocumentError::NotWritten)?;
        out.write_all(text.as_bytes()).map_err(|_| DocumentError::NotWritten)?;
    }
    Ok(out.finish().map_err(|_| DocumentError::NotWritten)?.into_inner())
}

#[cfg(test)]
mod tests {
    use std::io::Read as _;

    use super::*;

    #[test]
    fn what_was_said_is_in_the_file_and_breaks_nothing() {
        let bytes = docx(&crate::example()).unwrap();
        let mut file = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
        let mut text = String::new();
        file.by_name("word/document.xml").unwrap().read_to_string(&mut text).unwrap();
        for part in ["00:14:24  ", "Marina: ", "&lt;first&gt; notice &amp; why?", "河流不会等", "<w:bidi/>", "<w:rtl/>"]
        {
            assert!(text.contains(part), "{part}");
        }
        assert!(!run("a\u{1}b\nc", "", false).contains('\u{1}') && run("a\nb", "", false).contains("<w:br/>"));
    }
}

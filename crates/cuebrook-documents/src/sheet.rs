use rust_xlsxwriter::{Format, FormatAlign, Workbook};

use crate::{Document, DocumentError};

/// A spreadsheet with one row for each passage, and times that a formula can add.
pub fn xlsx(document: &Document) -> Result<Vec<u8>, DocumentError> {
    write(document).map_err(|_| DocumentError::NotWritten)
}

fn write(document: &Document) -> Result<Vec<u8>, rust_xlsxwriter::XlsxError> {
    let mut book = Workbook::new();
    let head = Format::new().set_bold();
    let time = Format::new().set_num_format("[hh]:mm:ss.000").set_align(FormatAlign::Top);
    let text = Format::new().set_text_wrap().set_align(FormatAlign::Top);
    let sheet = book.add_worksheet();
    let two = document.rows.iter().any(|row| row.beside.is_some());
    let columns = if two { 5 } else { 4 };
    for (at, name) in (0_u16..).zip(&document.columns[..columns]) {
        sheet.write_with_format(0, at, name, &head)?;
    }
    for (at, width) in [(0, 14), (1, 14), (2, 20), (3, 70), (4, 70)] {
        sheet.set_column_width(at, width)?;
    }
    #[allow(clippy::cast_precision_loss, reason = "a day has few milliseconds")]
    let day = |at: u64| at as f64 / 86_400_000.0;
    let mut last = 0;
    // The format has a limit of rows, and a cell has one of letters.
    for (at, row) in (1_u32..1_048_575).zip(&document.rows) {
        let cell = |text: &str| -> String { text.chars().take(32_000).collect() };
        sheet.write_number_with_format(at, 0, day(row.from), &time)?;
        sheet.write_number_with_format(at, 1, day(row.to), &time)?;
        // Written as text: what someone said is never a formula.
        sheet.write_string_with_format(at, 2, cell(&row.speaker), &text)?;
        sheet.write_string_with_format(at, 3, cell(&row.text), &text)?;
        if let Some(beside) = &row.beside {
            sheet.write_string_with_format(at, 4, cell(beside), &text)?;
        }
        last = at;
    }
    sheet.set_freeze_panes(1, 0)?;
    sheet.autofilter(0, 0, last, u16::try_from(columns - 1).unwrap_or(3))?;
    book.save_to_buffer()
}

#[cfg(test)]
mod tests {
    use std::io::{Cursor, Read as _};

    use super::*;

    #[test]
    fn a_text_that_looks_like_a_formula_is_only_text() {
        let bytes = xlsx(&crate::example()).unwrap();
        let mut file = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
        let mut read = |name: &str| {
            let mut text = String::new();
            file.by_name(name).unwrap().read_to_string(&mut text).unwrap();
            text
        };
        assert!(read("xl/sharedStrings.xml").contains("=1+1 is what he said."));
        let sheet = read("xl/worksheets/sheet1.xml");
        assert!(!sheet.contains("<f>") && sheet.contains("autoFilter ref=\"A1:E3\""), "{sheet}");
    }
}

use std::io::Write;
use brex_core::documents::{
    build_document_route, extract_document_path_from_route, is_document_viewer_extension,
    is_native_browser_file_extension, parse_document, DocumentCategory,
};
use brex_core::excel_eval::{evaluate_formula, function_catalog};
use flate2::write::ZlibEncoder;
use flate2::Compression;
use zip::write::SimpleFileOptions;
use zip::ZipWriter;

fn temp_file(name: &str, bytes: &[u8]) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("brex_doc_test_{}", uuid::Uuid::new_v4().simple()));
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join(name);
    std::fs::write(&p, bytes).unwrap();
    p
}

fn build_zip(entries: &[(&str, &str)]) -> Vec<u8> {
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut zw = ZipWriter::new(&mut buf);
        for (name, body) in entries {
            zw.start_file(*name, SimpleFileOptions::default()).unwrap();
            zw.write_all(body.as_bytes()).unwrap();
        }
        zw.finish().unwrap();
    }
    buf.into_inner()
}

#[test]
fn parses_docx_headings_paragraphs_lists_and_tables() {
    let doc_xml = r#"<?xml version="1.0" encoding="UTF-8"?>
    <w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
      <w:body>
        <w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:t>Annual Report</w:t></w:r></w:p>
        <w:p><w:r><w:rPr><w:b/></w:rPr><w:t>Revenue</w:t></w:r><w:r><w:t> grew 42% <script>alert(1)</script>.</w:t></w:r></w:p>
        <w:p><w:pPr><w:numPr><w:ilvl w:val="0"/></w:numPr></w:pPr><w:r><w:t>Bullet item</w:t></w:r></w:p>
        <w:tbl><w:tr><w:tc><w:p><w:r><w:t>Quarter</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>ARR</w:t></w:r></w:p></w:tc></w:tr></w:tbl>
      </w:body>
    </w:document>"#;
    let core_xml = r#"<?xml version="1.0"?><cp:coreProperties xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties"><dc:title>FY26 Deck</dc:title><dc:creator>Brexther</dc:creator></cp:coreProperties>"#;
    let bytes = build_zip(&[("word/document.xml", doc_xml), ("docProps/core.xml", core_xml)]);
    let p = temp_file("report.docx", &bytes);
    let parsed = parse_document(&p).unwrap();
    assert_eq!(parsed.category, DocumentCategory::Word);
    assert_eq!(parsed.title, "FY26 Deck");
    assert_eq!(parsed.author.as_deref(), Some("Brexther"));
    assert_eq!(parsed.blocks.len(), 4);
    assert_eq!(parsed.blocks[0].kind, "h1");
    assert!(!parsed.blocks[1].html.as_deref().unwrap_or("").contains("<script>"));
    assert_eq!(parsed.blocks[2].kind, "list");
    assert_eq!(parsed.blocks[3].kind, "table");
    let _ = std::fs::remove_dir_all(p.parent().unwrap());
}

#[test]
fn parses_xlsx_and_csv_spreadsheets() {
    // Valid minimal XLSX workbook
    let content_types = r#"<?xml version="1.0"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/></Types>"#;
    let rels = r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>"#;
    let wb_rels = r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#;
    let workbook = r#"<?xml version="1.0"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Revenue" sheetId="1" r:id="rId1"/></sheets></workbook>"#;
    let sheet1 = r#"<?xml version="1.0"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1"><c r="A1" t="inlineStr"><is><t>Month</t></is></c><c r="B1" t="inlineStr"><is><t>Total</t></is></c></row><row r="2"><c r="A2" t="inlineStr"><is><t>Jan</t></is></c><c r="B2"><v>1250</v></c></row></sheetData></worksheet>"#;

    let xlsx = build_zip(&[
        ("[Content_Types].xml", content_types),
        ("_rels/.rels", rels),
        ("xl/_rels/workbook.xml.rels", wb_rels),
        ("xl/workbook.xml", workbook),
        ("xl/worksheets/sheet1.xml", sheet1),
    ]);
    let p_xlsx = temp_file("finance.xlsx", &xlsx);
    let parsed_xlsx = parse_document(&p_xlsx).unwrap();
    assert_eq!(parsed_xlsx.category, DocumentCategory::Spreadsheet);
    assert_eq!(parsed_xlsx.sheets[0].name, "Revenue");
    assert_eq!(parsed_xlsx.sheets[0].rows[1], vec!["Jan", "1250"]);
    let _ = std::fs::remove_dir_all(p_xlsx.parent().unwrap());

    let p_csv = temp_file("items.csv", b"Name,Qty,Note\r\nWidget,4,\"Quoted, comma\"");
    let parsed_csv = parse_document(&p_csv).unwrap();
    assert_eq!(parsed_csv.sheets[0].rows[1], vec!["Widget", "4", "Quoted, comma"]);
    let _ = std::fs::remove_dir_all(p_csv.parent().unwrap());
}

#[test]
fn parses_pdf_compressed_stream_rtf_pptx_epub_and_routes() {
    // PDF with compressed FlateDecode content stream
    let mut enc = ZlibEncoder::new(Vec::new(), Compression::default());
    enc.write_all(b"BT /F1 12 Tf (Hello PDF World) Tj ET").unwrap();
    let z = enc.finish().unwrap();
    let mut pdf = Vec::new();
    pdf.extend_from_slice(b"%PDF-1.4\n1 0 obj << /Title (Quarterly Brief) >> endobj\n2 0 obj << /Type /Page >> endobj\n3 0 obj << /Filter /FlateDecode >>\nstream\n");
    pdf.extend_from_slice(&z);
    pdf.extend_from_slice(b"\nendstream\nendobj\n%%EOF");
    let p_pdf = temp_file("brief.pdf", &pdf);
    let parsed_pdf = parse_document(&p_pdf).unwrap();
    assert_eq!(parsed_pdf.category, DocumentCategory::Pdf);
    assert_eq!(parsed_pdf.title, "Quarterly Brief");
    assert!(parsed_pdf.raw_text.contains("Hello PDF World"));
    let _ = std::fs::remove_dir_all(p_pdf.parent().unwrap());

    // RTF
    let p_rtf = temp_file("memo.rtf", br#"{\rtf1\ansi{\fonttbl\f0 Arial;}Hello \b RTF\par Second line}"#);
    let parsed_rtf = parse_document(&p_rtf).unwrap();
    assert_eq!(parsed_rtf.category, DocumentCategory::Word);
    assert!(parsed_rtf.raw_text.contains("Hello RTF"));
    assert!(parsed_rtf.raw_text.contains("Second line"));
    let _ = std::fs::remove_dir_all(p_rtf.parent().unwrap());

    // PPTX
    let slide1 = r#"<?xml version="1.0"?><p:sld xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"><p:cSld><p:spTree><p:sp><p:nvSpPr><p:nvPr><p:ph type="title"/></p:nvPr></p:nvSpPr><p:txBody><a:p><a:r><a:t>Pitch Deck</a:t></a:r></a:p></p:txBody></p:sp><p:sp><p:txBody><a:p><a:r><a:t>Key takeaway</a:t></a:r></a:p></p:txBody></p:sp></p:spTree></p:cSld></p:sld>"#;
    let pptx = build_zip(&[("ppt/slides/slide1.xml", slide1)]);
    let p_pptx = temp_file("deck.pptx", &pptx);
    let parsed_pptx = parse_document(&p_pptx).unwrap();
    assert_eq!(parsed_pptx.category, DocumentCategory::Presentation);
    assert_eq!(parsed_pptx.slides[0].title, "Pitch Deck");
    assert_eq!(parsed_pptx.slides[0].body, vec!["Key takeaway"]);
    let _ = std::fs::remove_dir_all(p_pptx.parent().unwrap());

    // Route & extension helpers
    let route = build_document_route(std::path::Path::new(r"C:\Users\demo\Q4 Budget.xlsx"));
    assert!(route.starts_with("search://doc?path="));
    assert_eq!(extract_document_path_from_route(&route).as_deref(), Some(r"C:\Users\demo\Q4 Budget.xlsx"));
    assert!(is_document_viewer_extension("docx"));
    assert!(is_document_viewer_extension("xlsx"));
    assert!(is_document_viewer_extension("doc"));
    assert!(is_native_browser_file_extension("pdf"));
}

#[test]
fn evaluates_uncached_xlsx_formulas_and_cross_sheet_refs() {
    let content_types = r#"<?xml version="1.0"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/><Override PartName="/xl/worksheets/sheet2.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/></Types>"#;
    let rels = r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>"#;
    let wb_rels = r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet2.xml"/></Relationships>"#;
    let workbook = r#"<?xml version="1.0"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Revenue" sheetId="1" r:id="rId1"/><sheet name="Summary" sheetId="2" r:id="rId2"/></sheets></workbook>"#;
    // Notice B5, C5, D5 contain formulas WITHOUT cached <v> values
    let sheet1 = r#"<?xml version="1.0"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1"><c r="A1" t="inlineStr"><is><t>Month</t></is></c><c r="B1" t="inlineStr"><is><t>Amount</t></is></c><c r="C1" t="inlineStr"><is><t>Avg</t></is></c><c r="D1" t="inlineStr"><is><t>Status</t></is></c></row><row r="2"><c r="A2" t="inlineStr"><is><t>Jan</t></is></c><c r="B2"><v>100</v></c></row><row r="3"><c r="A3" t="inlineStr"><is><t>Feb</t></is></c><c r="B3"><v>150</v></c></row><row r="4"><c r="A4" t="inlineStr"><is><t>Mar</t></is></c><c r="B4"><v>200</v></c></row><row r="5"><c r="A5" t="inlineStr"><is><t>Total</t></is></c><c r="B5"><f>SUM(B2:B4)</f></c><c r="C5"><f>AVERAGE(B2:B4)</f></c><c r="D5"><f>IF(B5>300,"Target Met","Below")</f></c></row></sheetData></worksheet>"#;
    let sheet2 = r#"<?xml version="1.0"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1"><c r="A1" t="inlineStr"><is><t>Label</t></is></c><c r="B1" t="inlineStr"><is><t>Projected</t></is></c></row><row r="2"><c r="A2" t="inlineStr"><is><t>Target</t></is></c><c r="B2"><f>Revenue!B5*1.1</f></c></row></sheetData></worksheet>"#;

    let xlsx = build_zip(&[
        ("[Content_Types].xml", content_types),
        ("_rels/.rels", rels),
        ("xl/_rels/workbook.xml.rels", wb_rels),
        ("xl/workbook.xml", workbook),
        ("xl/worksheets/sheet1.xml", sheet1),
        ("xl/worksheets/sheet2.xml", sheet2),
    ]);
    let p_xlsx = temp_file("formulas.xlsx", &xlsx);
    let parsed = parse_document(&p_xlsx).unwrap();
    let s0 = &parsed.sheets[0];
    assert_eq!(s0.formulas.get("4,1").map(String::as_str), Some("=SUM(B2:B4)"));
    assert_eq!(s0.rows[4][1], "450");
    assert_eq!(s0.rows[4][2], "150");
    assert_eq!(s0.rows[4][3], "Target Met");
    assert_eq!(parsed.sheets[1].rows[1][1], "495");

    // Live interactive formula evaluations across sheet families
    assert_eq!(evaluate_formula("=SUMIF(B2:B4,\">120\")", &parsed.sheets, 0, 0, 0).unwrap(), "350");
    assert_eq!(evaluate_formula("=COUNTIF(B2:B4,\">=150\")", &parsed.sheets, 0, 0, 0).unwrap(), "2");
    assert_eq!(evaluate_formula("=VLOOKUP(\"Feb\",A2:B4,2,FALSE)", &parsed.sheets, 0, 0, 0).unwrap(), "150");
    assert_eq!(evaluate_formula("=INDEX(B2:B4,MATCH(\"Mar\",A2:A4,0))", &parsed.sheets, 0, 0, 0).unwrap(), "200");
    assert_eq!(evaluate_formula("=IFERROR(1/0,\"Safe\")", &parsed.sheets, 0, 0, 0).unwrap(), "Safe");
    assert_eq!(evaluate_formula("=IFERROR(1/0+1,\"Safe\")", &parsed.sheets, 0, 0, 0).unwrap(), "Safe");
    assert_eq!(evaluate_formula("=IFERROR(-\"abc\",\"Safe\")", &parsed.sheets, 0, 0, 0).unwrap(), "Safe");
    assert_eq!(evaluate_formula("=IFERROR(Revenue!BADCELL,\"Safe\")", &parsed.sheets, 0, 0, 0).unwrap(), "Safe");
    assert_eq!(evaluate_formula("=ISERROR(1/0+2)", &parsed.sheets, 0, 0, 0).unwrap(), "TRUE");
    assert_eq!(evaluate_formula("=IFNA(VLOOKUP(\"Missing\",A2:B4,2,FALSE),\"None\")", &parsed.sheets, 0, 0, 0).unwrap(), "None");
    assert_eq!(evaluate_formula("=ROUND(PMT(0.06/12,12,-1200),2)", &parsed.sheets, 0, 0, 0).unwrap(), "103.28");
    assert_eq!(evaluate_formula("=TEXTJOIN(\"-\",TRUE,A2:A4)", &parsed.sheets, 0, 0, 0).unwrap(), "Jan-Feb-Mar");
    assert!(function_catalog().len() >= 75);
    let _ = std::fs::remove_dir_all(p_xlsx.parent().unwrap());

    let p_csv_lit = temp_file("literals.csv", b"Cmd,Val,Note\r\n==keep,=1+2,=notaformula\r\n");
    let parsed_csv_lit = parse_document(&p_csv_lit).unwrap();
    assert_eq!(parsed_csv_lit.sheets[0].rows[1][0], "==keep");
    assert_eq!(parsed_csv_lit.sheets[0].rows[1][1], "3");
    assert_eq!(parsed_csv_lit.sheets[0].rows[1][2], "=notaformula");
    let _ = std::fs::remove_dir_all(p_csv_lit.parent().unwrap());
}

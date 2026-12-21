"""Generate small, public-domain synthetic documents. No user data or office suite."""
import csv
import io
import pathlib
import zipfile

root = pathlib.Path(__file__).resolve().parent.parent / "tests" / "fixtures"
root.mkdir(parents=True, exist_ok=True)

def package(name, parts):
    with zipfile.ZipFile(root / name, "w", zipfile.ZIP_DEFLATED) as archive:
        for path, data in parts.items():
            info = zipfile.ZipInfo(path, (2026, 1, 1, 0, 0, 0))
            info.compress_type = zipfile.ZIP_DEFLATED
            archive.writestr(info, data)

package("sample.docx", {
    "[Content_Types].xml": '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>',
    "_rels/.rels": '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>',
    "word/document.xml": '<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:r><w:rPr><w:b/><w:sz w:val="40"/></w:rPr><w:t>DuxViewer test document</w:t></w:r></w:p><w:p><w:r><w:t>Synthetic fixture. Search for duck.</w:t></w:r></w:p><w:p><w:pPr><w:bidi/></w:pPr><w:r><w:t>مرحبا بالعالم</w:t></w:r></w:p><w:tbl><w:tblPr/><w:tblGrid><w:gridCol w:w="3000"/><w:gridCol w:w="3000"/></w:tblGrid><w:tr><w:tc><w:tcPr/><w:p><w:r><w:t>Name</w:t></w:r></w:p></w:tc><w:tc><w:tcPr/><w:p><w:r><w:t>Value</w:t></w:r></w:p></w:tc></w:tr></w:tbl><w:p><w:r><w:br w:type="page"/><w:t>Second page duck.</w:t></w:r></w:p><w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440"/></w:sectPr></w:body></w:document>',
})

package("sample.xlsx", {
    "[Content_Types].xml": '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/><Override PartName="/xl/worksheets/sheet2.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/><Override PartName="/xl/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml"/></Types>',
    "_rels/.rels": '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>',
    "xl/workbook.xml": '<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Data" sheetId="1" r:id="rId1"/><sheet name="Empty" sheetId="2" r:id="rId2"/></sheets></workbook>',
    "xl/_rels/workbook.xml.rels": '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet2.xml"/><Relationship Id="rId3" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/></Relationships>',
    "xl/styles.xml": '<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><fonts count="1"><font><sz val="11"/><name val="Arial"/></font></fonts><fills count="1"><fill><patternFill patternType="none"/></fill></fills><borders count="1"><border/></borders><cellStyleXfs count="1"><xf/></cellStyleXfs><cellXfs count="2"><xf numFmtId="0"/><xf numFmtId="14" applyNumberFormat="1"/></cellXfs></styleSheet>',
    "xl/worksheets/sheet1.xml": '<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><dimension ref="A1:C5"/><sheetData><row r="1"><c r="A1" t="inlineStr"><is><t>Duck</t></is></c><c r="B1"><v>21</v></c></row><row r="2"><c r="B2"><f>B1*2</f><v>42</v></c><c r="C2" s="1"><v>45658</v></c></row><row r="4"><c r="B4"><f>B1*3</f></c></row><row r="5"><c r="C5" t="inlineStr"><is><t>Last cell</t></is></c></row></sheetData></worksheet>',
    "xl/worksheets/sheet2.xml": '<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData/></worksheet>',
})

with (root / "sample.csv").open("w", newline="", encoding="utf-8") as output:
    writer = csv.writer(output)
    writer.writerow(["Name", "Value", "Notes"])
    writer.writerow(["Duck", "42", 'Quoted "text", with comma'])
    writer.writerow(["Multiline", "", "first line\nsecond line"])
    writer.writerow(["Arabic", "123", "مرحبا بالعالم"])

objects = [b"<< /Type /Catalog /Pages 2 0 R >>", b"<< /Type /Pages /Kids [3 0 R 6 0 R] /Count 2 >>", b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>", b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>"]
stream = b"BT /F1 24 Tf 70 750 Td (DuxViewer duck fixture) Tj ET"
objects.append(b"<< /Length " + str(len(stream)).encode() + b" >>\nstream\n" + stream + b"\nendstream")
objects.append(b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /Font << /F1 4 0 R >> >> /Contents 7 0 R >>")
stream = b"BT /F1 18 Tf 70 750 Td (Second page duck) Tj ET"
objects.append(b"<< /Length " + str(len(stream)).encode() + b" >>\nstream\n" + stream + b"\nendstream")

def write_pdf(name, objects):
    output = io.BytesIO()
    output.write(b"%PDF-1.4\n")
    offsets = [0]
    for index, obj in enumerate(objects, 1):
        offsets.append(output.tell())
        output.write(f"{index} 0 obj\n".encode() + obj + b"\nendobj\n")
    xref = output.tell()
    output.write(f"xref\n0 {len(offsets)}\n0000000000 65535 f \n".encode())
    for offset in offsets[1:]:
        output.write(f"{offset:010d} 00000 n \n".encode())
    output.write(f"trailer\n<< /Size {len(offsets)} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n".encode())
    (root / name).write_bytes(output.getvalue())

write_pdf("sample.pdf", objects)

objects[0] = b"<< /Type /Catalog /Pages 2 0 R /Dests << /Reference [6 0 R /Fit] >> >>"
objects[2] = objects[2][:-2] + b"/Annots [8 0 R 12 0 R 9 0 R 10 0 R 11 0 R 13 0 R] >>"
stream = (
    b"BT /F1 24 Tf 70 750 Td (Linked page preview) Tj ET\n"
    b"BT /F1 16 Tf 70 625 Td (Scroll down a little, then click an internal link.) Tj ET\n"
    b"0 0.2 0.7 rg BT /F1 18 Tf 70 530 Td (Direct link to page 2) Tj "
    b"0 -50 Td (Named link to page 2) Tj 0 -50 Td (Example.org link) Tj "
    b"0 -50 Td (Unresolved link) Tj ET\n"
    b"0 0 0 rg BT /F1 16 Tf 70 345 Td (Drag across this line to select regular text.) Tj ET"
)
objects[4] = b"<< /Length " + str(len(stream)).encode() + b" >>\nstream\n" + stream + b"\nendstream"
objects.extend([
    b"<< /Type /Annot /Subtype /Link /Rect [69 525 243 550] /Border [0 0 0] /Dest [6 0 R /Fit] >>",
    b"<< /Type /Annot /Subtype /Link /Rect [69 475 254 500] /Border [0 0 0] /A << /S /GoTo /D /Reference >> >>",
    b"<< /Type /Annot /Subtype /Link /Rect [69 425 224 450] /Border [0 0 0] /A << /S /URI /URI (https://example.org/) >> >>",
    b"<< /Type /Annot /Subtype /Link /Rect [69 375 208 400] /Border [0 0 0] /Dest /Missing >>",
    b"<< /Type /Annot /Subtype /Square /Rect [69 275 208 300] /F 2 >>",
    b"<< /Type /Annot /Subtype /Link /Rect [69 225 208 250] /F 2 /Dest [6 0 R /Fit] >>",
])
write_pdf("linked-pages.pdf", objects)

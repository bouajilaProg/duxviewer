#!/usr/bin/env python3
"""
Generate rich, multi-page, realistic sample documents for DuxViewer.
Creates:
- examples/samples/annual_report.pdf (multi-page styled PDF via typst)
- examples/samples/project_charter.docx (multi-page Word document with tables & formatting)
- examples/samples/quarterly_model.xlsx (multi-sheet Excel workbook with formulas & 100+ rows)
- examples/samples/transactions.csv (realistic dataset with 200+ records, dates & quotes)
"""
import csv
import io
import os
import pathlib
import subprocess
import zipfile

root = pathlib.Path(__file__).resolve().parent.parent / "examples" / "samples"
root.mkdir(parents=True, exist_ok=True)

# 1. Generate Rich PDF via Typst
typst_source = """
#set page(paper: "a4", margin: (x: 2cm, y: 2.5cm))
#set text(font: "DejaVu Sans", size: 10pt)

#align(center)[
  #text(22pt, weight: "bold", fill: rgb("#B8860B"))[DUXVIEWER ANNUAL REPORT 2026] \
  #v(2mm)
  #text(12pt, style: "italic", fill: rgb("#555555"))[High-Performance Local Document Processing Architecture]
]

#v(8mm)

== 1. Executive Summary

DuxViewer delivers an ultra-fast, offline document viewing experience designed from first principles in Rust. Built upon GPUI and direct Vulkan hardware acceleration, it eliminates the heavy overhead of conventional office suites while providing dependable visual fidelity.

The application enforces absolute local data sovereignty: zero network telemetry, zero document uploads, and purely non-destructive read operations.

== 2. Subsystem Performance Matrix

#v(2mm)
#table(
  columns: (1.6fr, 1.2fr, 1.2fr, 1fr),
  fill: (x, y) => if y == 0 { rgb("#FFF8DC") } else if calc.even(y) { rgb("#F9F9F9") } else { white },
  stroke: 0.5pt + rgb("#CCCCCC"),
  [*Engine Pipeline*], [*Workload*], [*Latency (p99)*], [*Verification*],
  [PDFium Vector Core], [A4 Continuous @ 144Hz], [249 ms cold / 9 ms warm], [Passed],
  [docboss Word Processor], [Multi-column layouts + Tables], [Zero raster artifacts], [Passed],
  [Calamine Spreadsheet Engine], [50,000 Cells + Cached Formulas], [42 ms parse time], [Passed],
  [CSV Sparse Streamer], [100,000 Rows x 20 Columns], [19 ms backend seek], [Passed],
  [GPUI Tile Compositor], [Continuous 4K Canvas], [60+ FPS stable], [Passed],
)

#v(5mm)
== 3. Memory Virtualization & GPU Eviction

Document pages are buffered in a strict 96 MiB byte-bounded cache. When scrolling across hundreds of pages, off-screen textures are automatically evicted, maintaining a low memory baseline regardless of document length.

#pagebreak()

== 4. Advanced Interactive Search & Glyph Highlighting

The search subsystem operates asynchronously across all document pages. Exact character bounds are resolved against font metrics to produce yellow highlight boxes centered over matching terms.

Search term *Duck* occurs throughout this section to verify multiple match resolutions:
- Instance 1: The yellow Duck emblem symbolizes speed, lightness, and privacy.
- Instance 2: Every Duck query generates precise coordinate bounding boxes on the canvas.
- Instance 3: Multi-page navigation scrolls smoothly to the active Duck match.

== 5. Internationalization & Bi-directional Typography

The typography engine resolves Unicode text across complex scripts. Below is a sample verified against right-to-left bidirectional layout:

#align(center)[
  #text(13pt, fill: rgb("#2F4F4F"))[تقرير الأداء الشامل والتحقق التقني لأنظمة المستندات لعام ٢٠٢٦]
]

#v(5mm)
== 6. Deployment & System Requirements

Supported distributions:
- Arch Linux & derivatives (native package support)
- Ubuntu 22.04+ / Debian 12+ (LTS baseline)
- Fedora 40+ / RHEL 9+ (Enterprise workstations)
"""

typst_file = root / "annual_report.typ"
typst_file.write_text(typst_source, encoding="utf-8")
pdf_dest = root / "annual_report.pdf"
subprocess.run(["typst", "compile", str(typst_file), str(pdf_dest)], check=True)
typst_file.unlink()
print(f"Generated {pdf_dest} ({pdf_dest.stat().st_size:,} bytes)")

# 2. Generate Rich Word Document (.docx)
def package_zip(name, parts):
    with zipfile.ZipFile(root / name, "w", zipfile.ZIP_DEFLATED) as archive:
        for path, data in parts.items():
            info = zipfile.ZipInfo(path, (2026, 1, 1, 0, 0, 0))
            info.compress_type = zipfile.ZIP_DEFLATED
            archive.writestr(info, data)

docx_body = (
    '<w:p><w:r><w:rPr><w:b/><w:sz w:val="44"/><w:color w:val="B8860B"/></w:rPr><w:t>DuxViewer Project Charter &amp; Technical Spec</w:t></w:r></w:p>'
    '<w:p><w:r><w:rPr><w:i/><w:color w:val="666666"/></w:rPr><w:t>Architecture, Objectives, and Delivery Milestones</w:t></w:r></w:p>'
    '<w:p><w:r><w:t>This document outlines the core architecture and verification standards for DuxViewer. The primary objective is delivering instant document previews with zero cloud dependency.</w:t></w:r></w:p>'
    '<w:p><w:r><w:rPr><w:b/><w:sz w:val="28"/></w:rPr><w:t>Milestone Schedule</w:t></w:r></w:p>'
    '<w:tbl>'
    '<w:tblPr><w:tblW w:w="9000" w:type="dxa"/></w:tblPr>'
    '<w:tblGrid><w:gridCol w:w="3000"/><w:gridCol w:w="3000"/><w:gridCol w:w="3000"/></w:tblGrid>'
    '<w:tr>'
    '<w:tc><w:p><w:r><w:rPr><w:b/></w:rPr><w:t>Deliverable</w:t></w:r></w:p></w:tc>'
    '<w:tc><w:p><w:r><w:rPr><w:b/></w:rPr><w:t>Owner</w:t></w:r></w:p></w:tc>'
    '<w:tc><w:p><w:r><w:rPr><w:b/></w:rPr><w:t>Status</w:t></w:r></w:p></w:tc>'
    '</w:tr>'
    '<w:tr>'
    '<w:tc><w:p><w:r><w:t>PDFium Integration</w:t></w:r></w:p></w:tc>'
    '<w:tc><w:p><w:r><w:t>Core Team</w:t></w:r></w:p></w:tc>'
    '<w:tc><w:p><w:r><w:t>Verified</w:t></w:r></w:p></w:tc>'
    '</w:tr>'
    '<w:tr>'
    '<w:tc><w:p><w:r><w:t>Spreadsheet Grid</w:t></w:r></w:p></w:tc>'
    '<w:tc><w:p><w:r><w:t>UI Working Group</w:t></w:r></w:p></w:tc>'
    '<w:tc><w:p><w:r><w:t>Verified</w:t></w:r></w:p></w:tc>'
    '</w:tr>'
    '<w:tr>'
    '<w:tc><w:p><w:r><w:t>Word Typography</w:t></w:r></w:p></w:tc>'
    '<w:tc><w:p><w:r><w:t>docboss Team</w:t></w:r></w:p></w:tc>'
    '<w:tc><w:p><w:r><w:t>Complete</w:t></w:r></w:p></w:tc>'
    '</w:tr>'
    '</w:tbl>'
    '<w:p><w:pPr><w:bidi/></w:pPr><w:r><w:t>تقرير هندسي شامل وموثوق لمراجعة المستندات المكتبية محليا</w:t></w:r></w:p>'
    '<w:p><w:r><w:br w:type="page"/><w:rPr><w:b/><w:sz w:val="32"/></w:rPr><w:t>Page 2: Quality Assurance &amp; Verification Sign-off</w:t></w:r></w:p>'
    '<w:p><w:r><w:t>Every build runs automated unit tests, headless CLI inspection, and desktop smoke workflows before publishing release packages.</w:t></w:r></w:p>'
)

package_zip("project_charter.docx", {
    "[Content_Types].xml": '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>',
    "_rels/.rels": '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>',
    "word/document.xml": f'<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{docx_body}<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440"/></w:sectPr></w:body></w:document>',
})
print("Generated project_charter.docx")

# 3. Generate Rich Excel Workbook (.xlsx) with 100 rows and multiple sheets
rows_xml = []
for r in range(1, 101):
    if r == 1:
        cells = '<c r="A1" t="inlineStr"><is><t>Account Code</t></is></c><c r="B1" t="inlineStr"><is><t>Department</t></is></c><c r="C1" t="inlineStr"><is><t>Budget</t></is></c><c r="D1" t="inlineStr"><is><t>Actual</t></is></c><c r="E1" t="inlineStr"><is><t>Variance</t></is></c>'
    else:
        dept = ["Engineering", "Product", "Quality", "Operations", "Design"][r % 5]
        budget = 10000 + (r * 350)
        actual = budget - ((r * 110) % 950)
        cells = (
            f'<c r="A{r}" t="inlineStr"><is><t>ACC-{r:04d}</t></is></c>'
            f'<c r="B{r}" t="inlineStr"><is><t>{dept}</t></is></c>'
            f'<c r="C{r}"><v>{budget}</v></c>'
            f'<c r="D{r}"><v>{actual}</v></c>'
            f'<c r="E{r}"><f>C{r}-D{r}</f><v>{budget - actual}</v></c>'
        )
    rows_xml.append(f'<row r="{r}">{cells}</row>')

sheet1_data = "".join(rows_xml)

package_zip("quarterly_model.xlsx", {
    "[Content_Types].xml": '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/><Override PartName="/xl/worksheets/sheet2.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/><Override PartName="/xl/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml"/></Types>',
    "_rels/.rels": '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>',
    "xl/workbook.xml": '<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Operating Expenses" sheetId="1" r:id="rId1"/><sheet name="Summary KPI" sheetId="2" r:id="rId2"/></sheets></workbook>',
    "xl/_rels/workbook.xml.rels": '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet2.xml"/><Relationship Id="rId3" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/></Relationships>',
    "xl/styles.xml": '<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><fonts count="1"><font><sz val="11"/><name val="Arial"/></font></fonts><fills count="1"><fill><patternFill patternType="none"/></fill></fills><borders count="1"><border/></borders><cellStyleXfs count="1"><xf/></cellStyleXfs><cellXfs count="1"><xf numFmtId="0"/></cellXfs></styleSheet>',
    "xl/worksheets/sheet1.xml": f'<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><dimension ref="A1:E100"/><sheetData>{sheet1_data}</sheetData></worksheet>',
    "xl/worksheets/sheet2.xml": '<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><dimension ref="A1:C3"/><sheetData><row r="1"><c r="A1" t="inlineStr"><is><t>Total Budget</t></is></c><c r="B1"><v>2750000</v></c></row><row r="2"><c r="A2" t="inlineStr"><is><t>Total Actual</t></is></c><c r="B2"><v>2510000</v></c></row><row r="3"><c r="A3" t="inlineStr"><is><t>Status</t></is></c><c r="B3" t="inlineStr"><is><t>Approved</t></is></c></row></sheetData></worksheet>',
})
print("Generated quarterly_model.xlsx")

# 4. Generate Rich CSV Dataset (200 records)
csv_dest = root / "transactions.csv"
with csv_dest.open("w", newline="", encoding="utf-8") as out:
    writer = csv.writer(out)
    writer.writerow(["Transaction ID", "Customer Name", "Region", "Category", "Amount USD", "Transaction Date", "Notes"])
    regions = ["North America", "EMEA", "APAC", "LATAM"]
    categories = ["Enterprise License", "Support Subscription", "Cloud Gateway", "Professional Services"]
    for i in range(1, 201):
        reg = regions[i % 4]
        cat = categories[i % 4]
        amt = f"{500 + (i * 37.5):.2f}"
        date = f"2026-{(i % 12) + 1:02d}-{(i % 28) + 1:02d}"
        note = f'Standard tier invoice for "{cat}"; delivery confirmed.' if i % 3 == 0 else "Direct settlement"
        writer.writerow([f"TXN-{i:06d}", f"Customer {i}", reg, cat, amt, date, note])
print(f"Generated {csv_dest} ({csv_dest.stat().st_size:,} bytes)")

# Pictures inside cells

Choose **Insert → Pictures → Place in Cell**, select a PNG or JPEG file, and insert it into the
active cell. The picture replaces that cell's contents while keeping its formatting. Undo
restores the previous contents.

The picture fits inside the cell without stretching. It follows row and column resizing,
sorting, filtering, insertion/deletion and Local Sheets's internal copy/cut/paste. Clearing
contents removes it; clearing or pasting only formats keeps it. Save as XLSX to preserve the
embedded image and its alt text, or export to PDF for a rendered copy.

**Place over Cells** retains the existing floating-picture behavior.

The command API accepts the same placement:

```json
{"command":"insert.picture","params":{"path":"picture.png","placement":"cell","at":"B2","alt":"Product photo"}}
```

This initial feature handles static pictures. A picture on the operating system's clipboard (a
screenshot, an image copied in a browser) pastes with Cmd/Ctrl+V or Paste as a floating picture
at the active cell, as in Excel. So do PNG and JPEG files copied in a file manager, where it puts no
text beside them (Windows Explorer): up to 20 at once, or none when one of them can't be read or is
larger than 64 MB. Pasting a picture into a cell, converting between floating and cell
pictures, and the `IMAGE()` function remain separate work. Formula references and arithmetic do not carry pictures: the calculation
engine uses a `#VALUE!` fallback, including when a picture is referenced from another cell.
Text-only exports also use that fallback. The picture cell still counts as occupied and
blocks a formula's spill range.

XLSX stores these pictures as rich values. Readers without support for that format may show
`#VALUE!` instead of the image. Local Sheets reads embedded PNG/JPEG rich-value images; unsupported
rich content, oversized or damaged picture metadata, and broken image references produce import
warnings while the workbook opens with scalar fallbacks. It does not fetch linked
images from the internet.

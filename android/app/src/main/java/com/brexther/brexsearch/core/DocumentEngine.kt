package com.brexther.brexsearch.core

import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.pdf.PdfRenderer
import android.net.Uri
import android.os.ParcelFileDescriptor
import android.provider.OpenableColumns
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.xml.sax.Attributes
import org.xml.sax.helpers.DefaultHandler
import javax.xml.parsers.SAXParserFactory
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.io.File
import java.io.FileOutputStream
import java.nio.charset.StandardCharsets
import java.security.MessageDigest
import java.util.Locale
import java.util.zip.Inflater
import java.util.zip.ZipInputStream

enum class DocumentKind {
    PDF,
    WORD,
    SPREADSHEET,
    PRESENTATION,
    EBOOK,
    MARKDOWN,
    CODE,
    TEXT,
    UNKNOWN,
}

data class DocBlock(
    val kind: String,
    val text: String = "",
    val items: List<String> = emptyList(),
    val rows: List<List<String>> = emptyList(),
)

data class DocSheet(
    val name: String,
    val rows: List<List<String>>,
    val totalRows: Int,
    val totalCols: Int,
    val truncated: Boolean,
    val formulas: Map<String, String> = emptyMap(),
)

data class DocSlide(
    val number: Int,
    val title: String,
    val body: List<String>,
    val notes: String? = null,
)

data class ParsedLocalDocument(
    val uri: String,
    val fileName: String,
    val extension: String,
    val kind: DocumentKind,
    val formatLabel: String,
    val title: String,
    val sizeBytes: Long,
    val pageCount: Int,
    val blocks: List<DocBlock> = emptyList(),
    val sheets: List<DocSheet> = emptyList(),
    val slides: List<DocSlide> = emptyList(),
    val rawText: String = "",
    val warning: String? = null,
    val isPdfVisual: Boolean = false,
)

object DocumentEngine {
    private const val MAX_FILE_BYTES = 40 * 1024 * 1024
    private const val MAX_ENTRY_BYTES = 12 * 1024 * 1024
    private const val MAX_TOTAL_ZIP_BYTES = 48L * 1024 * 1024
    private const val MAX_SHEET_ROWS = 2500
    private const val MAX_SHEET_COLS = 80
    private const val MAX_RAW_CHARS = 90_000

    val SUPPORTED_PICKER_MIMES = arrayOf("*/*")

    fun isSupportedDocumentNameOrMime(fileName: String, mime: String?): Boolean {
        val ext = fileName.substringAfterLast('.', "").lowercase(Locale.ROOT)
        if (ext in DOCUMENT_EXTENSIONS) return true
        val m = mime?.lowercase(Locale.ROOT).orEmpty()
        return m == "application/pdf" ||
            m.contains("wordprocessingml") ||
            m.contains("spreadsheetml") ||
            m.contains("presentationml") ||
            m == "application/msword" ||
            m == "application/vnd.ms-excel" ||
            m == "application/vnd.ms-powerpoint" ||
            m.contains("opendocument") ||
            m == "application/epub+zip" ||
            m == "application/rtf" ||
            m == "text/rtf" ||
            m.startsWith("text/") ||
            m == "application/json" ||
            m == "application/xml"
    }

    private val DOCUMENT_EXTENSIONS = setOf(
        "pdf", "doc", "docx", "docm", "odt", "rtf",
        "xls", "xlsx", "xlsm", "ods", "csv", "tsv",
        "ppt", "pptx", "pptm", "odp", "epub",
        "md", "markdown", "txt", "log", "json", "jsonl", "xml",
        "yaml", "yml", "toml", "ini", "sql", "py", "js", "ts", "tsx", "jsx", "kt", "java", "rs",
    )

    suspend fun openUri(context: Context, uri: Uri): Result<ParsedLocalDocument> = withContext(Dispatchers.IO) {
        runCatching {
            val resolvedName = resolveDisplayName(context, uri)
            val mime = runCatching { context.contentResolver.getType(uri) }.getOrNull().orEmpty()
            val bytes = readUriBytesCapped(context, uri)
            val ext = inferExtension(resolvedName, mime, bytes)
            if (ext == "pdf") {
                val hasPdfHeader = bytes.size >= 5 && String(bytes, 0, 5, StandardCharsets.US_ASCII) == "%PDF-"
                val cachedFile = stagePdfCacheFile(context, uri, bytes)
                val renderedPages = inspectPdfPageCountFileOrNull(cachedFile)
                val extracted = extractPdfText(bytes)
                val isCorrupt = !hasPdfHeader && renderedPages == null && extracted.isBlank()
                if (isCorrupt) error("PDF appears corrupt or unsupported")
                val fallbackPages = "\\/Type\\s*\\/Page\\b".toRegex()
                    .findAll(String(bytes, StandardCharsets.ISO_8859_1)).count().coerceAtLeast(1)
                return@runCatching ParsedLocalDocument(
                    uri = cachedFile.toURI().toString(),
                    fileName = resolvedName,
                    extension = "pdf",
                    kind = DocumentKind.PDF,
                    formatLabel = "PDF Document",
                    title = resolvedName.substringBeforeLast('.').ifBlank { resolvedName },
                    sizeBytes = bytes.size.toLong(),
                    pageCount = (renderedPages ?: fallbackPages).coerceAtLeast(1),
                    rawText = extracted.take(MAX_RAW_CHARS),
                    isPdfVisual = renderedPages != null,
                    warning = if (renderedPages == null) {
                        "PDF renderer could not open pages directly (encrypted or malformed); displaying extracted text."
                    } else null,
                )
            }
            parseBytes(resolvedName, bytes, uriString = uri.toString(), mime = mime)
        }
    }

    suspend fun renderPdfPage(
        context: Context,
        cachedOrFileUri: String,
        pageIndex: Int,
        targetWidthPx: Int,
    ): Bitmap? = withContext(Dispatchers.IO) {
        runCatching {
            val file = uriToLocalFile(context, cachedOrFileUri) ?: return@runCatching null
            ParcelFileDescriptor.open(file, ParcelFileDescriptor.MODE_READ_ONLY).use { pfd ->
                PdfRenderer(pfd).use { renderer ->
                    if (pageIndex < 0 || pageIndex >= renderer.pageCount) return@runCatching null
                    renderer.openPage(pageIndex).use { page ->
                        val width = targetWidthPx.coerceIn(480, 1800)
                        val ratio = page.height.toFloat() / page.width.coerceAtLeast(1).toFloat()
                        val height = (width * ratio).toInt().coerceIn(320, 3200)
                        val bmp = Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888)
                        Canvas(bmp).drawColor(android.graphics.Color.WHITE)
                        page.render(bmp, null, null, PdfRenderer.Page.RENDER_MODE_FOR_DISPLAY)
                        bmp
                    }
                }
            }
        }.getOrNull()
    }

    /** Pure-JVM parser for DOCX, DOC, ODT, RTF, XLSX, XLSM, XLS, ODS, CSV, TSV, PPTX, PPT, ODP, EPUB, PDF text, Markdown, Code & Text. */
    fun parseBytes(
        fileName: String,
        bytes: ByteArray,
        uriString: String = "",
        mime: String = "",
    ): ParsedLocalDocument {
        val ext = inferExtension(fileName, mime, bytes)
        val baseTitle = fileName.substringBeforeLast('.').ifBlank { fileName }
        val size = bytes.size.toLong()

        return when (ext) {
            "pdf" -> {
                val text = extractPdfText(bytes)
                val pages = "\\/Type\\s*\\/Page\\b".toRegex().findAll(String(bytes, StandardCharsets.ISO_8859_1)).count().coerceAtLeast(1)
                ParsedLocalDocument(
                    uri = uriString,
                    fileName = fileName,
                    extension = "pdf",
                    kind = DocumentKind.PDF,
                    formatLabel = "PDF Document",
                    title = baseTitle,
                    sizeBytes = size,
                    pageCount = pages,
                    rawText = text.take(MAX_RAW_CHARS),
                    blocks = textToParagraphBlocks(text),
                    isPdfVisual = false,
                )
            }
            "docx", "docm" -> parseDocx(uriString, fileName, ext, baseTitle, size, bytes)
            "odt" -> parseOdt(uriString, fileName, baseTitle, size, bytes)
            "rtf" -> parseRtf(uriString, fileName, baseTitle, size, bytes)
            "xlsx", "xlsm" -> parseXlsx(uriString, fileName, ext, baseTitle, size, bytes)
            "ods" -> parseOds(uriString, fileName, baseTitle, size, bytes)
            "csv", "tsv" -> parseDelimited(uriString, fileName, ext, baseTitle, size, bytes)
            "pptx", "pptm" -> parsePptx(uriString, fileName, ext, baseTitle, size, bytes)
            "odp" -> parseOdp(uriString, fileName, baseTitle, size, bytes)
            "epub" -> parseEpub(uriString, fileName, baseTitle, size, bytes)
            "doc", "xls", "ppt" -> parseLegacyBinaryOffice(uriString, fileName, ext, baseTitle, size, bytes)
            "md", "markdown" -> parseMarkdown(uriString, fileName, ext, baseTitle, size, bytes)
            "json", "jsonl", "xml", "yaml", "yml", "toml", "ini", "sql",
            "py", "js", "ts", "tsx", "jsx", "kt", "java", "rs" -> parseCodeOrData(uriString, fileName, ext, baseTitle, size, bytes)
            else -> parsePlainOrScan(uriString, fileName, ext, baseTitle, size, bytes)
        }
    }

    private fun parseDocx(
        uri: String,
        fileName: String,
        ext: String,
        title: String,
        size: Long,
        bytes: ByteArray,
    ): ParsedLocalDocument {
        val entries = readZipEntries(bytes) { it == "word/document.xml" }
        val docXml = entries["word/document.xml"]
            ?: return parsePlainOrScan(uri, fileName, ext, title, size, bytes)

        val blocks = mutableListOf<DocBlock>()
        val raw = StringBuilder()

        var inParagraph = false
        var inTable = false
        var inRow = false
        var inCell = false
        var inText = false
        var pStyle = ""
        var isBullet = false
        val pText = StringBuilder()
        val listAcc = mutableListOf<String>()
        val tableRows = mutableListOf<MutableList<String>>()
        val currentRow = mutableListOf<String>()
        val cellText = StringBuilder()

        fun flushList() {
            if (listAcc.isNotEmpty()) {
                blocks += DocBlock(kind = "list", items = listAcc.toList())
                listAcc.forEach { raw.append("• ").append(it).append('\n') }
                listAcc.clear()
            }
        }

        parseXmlSax(
            bytes = docXml,
            onStart = { name, attrs ->
                when (name) {
                    "tbl" -> { flushList(); inTable = true; tableRows.clear() }
                    "tr" -> if (inTable) { inRow = true; currentRow.clear() }
                    "tc" -> if (inRow) { inCell = true; cellText.clear() }
                    "p" -> { inParagraph = true; pStyle = ""; isBullet = false; pText.clear() }
                    "pStyle" -> if (inParagraph) { pStyle = attrs.attr("val").orEmpty() }
                    "numPr" -> if (inParagraph) { isBullet = true }
                    "br", "cr" -> if (inCell) cellText.append('\n') else if (inParagraph) pText.append('\n')
                    "tab" -> if (inCell) cellText.append('\t') else if (inParagraph) pText.append('\t')
                    "t", "delText", "instrText" -> inText = true
                }
            },
            onText = { txt ->
                if (inText && inParagraph) {
                    pText.append(txt)
                } else if (inText && inCell) {
                    cellText.append(txt)
                }
            },
            onEnd = { name ->
                when (name) {
                    "t", "delText", "instrText" -> inText = false
                    "p" -> {
                        val line = pText.toString().trim()
                        inParagraph = false
                        if (inCell) {
                            if (line.isNotEmpty()) {
                                if (cellText.isNotEmpty() && !cellText.endsWith("\n") && !cellText.endsWith(" ")) {
                                    cellText.append(' ')
                                }
                                cellText.append(line)
                            }
                        } else if (line.isNotEmpty()) {
                            val st = pStyle.lowercase(Locale.ROOT)
                            if (isBullet || st.contains("list")) {
                                listAcc += line
                            } else {
                                flushList()
                                val kind = when {
                                    st == "title" || st.contains("heading1") || st == "1" -> "h1"
                                    st.contains("heading2") || st == "2" -> "h2"
                                    st.contains("heading") || st == "3" -> "h3"
                                    else -> "p"
                                }
                                blocks += DocBlock(kind = kind, text = line)
                                raw.append(line).append("\n\n")
                            }
                        }
                        inParagraph = false
                    }
                    "tc" -> if (inRow) { currentRow += cellText.toString().trim(); inCell = false }
                    "tr" -> if (inTable) {
                        if (currentRow.any { it.isNotEmpty() }) tableRows += currentRow.toMutableList()
                        inRow = false
                    }
                    "tbl" -> if (inTable) {
                        if (tableRows.isNotEmpty()) {
                            blocks += DocBlock(kind = "table", rows = tableRows.map { it.toList() })
                            tableRows.forEach { raw.append(it.joinToString("\t")).append('\n') }
                            raw.append('\n')
                        }
                        inTable = false
                    }
                }
            },
        )
        flushList()

        val finalTitle = blocks.firstOrNull { it.kind == "h1" }?.text?.takeIf { it.length in 2..90 } ?: title
        return ParsedLocalDocument(
            uri = uri,
            fileName = fileName,
            extension = ext,
            kind = DocumentKind.WORD,
            formatLabel = "Word (${ext.uppercase(Locale.ROOT)})",
            title = finalTitle,
            sizeBytes = size,
            pageCount = 1,
            blocks = blocks,
            rawText = raw.toString().take(MAX_RAW_CHARS),
        )
    }

    private fun parseXlsx(
        uri: String,
        fileName: String,
        ext: String,
        title: String,
        size: Long,
        bytes: ByteArray,
    ): ParsedLocalDocument {
        val entries = readZipEntries(bytes) {
            it == "xl/sharedStrings.xml" ||
                it == "xl/workbook.xml" ||
                it == "xl/_rels/workbook.xml.rels" ||
                it.startsWith("xl/worksheets/")
        }

        val sharedStrings = entries["xl/sharedStrings.xml"]?.let(::parseSharedStrings).orEmpty()
        val relTargets = entries["xl/_rels/workbook.xml.rels"]?.let(::parseWorkbookRels).orEmpty()
        val orderedSheets = entries["xl/workbook.xml"]?.let { parseWorkbookSheetList(it, relTargets) }
            .orEmpty()
            .ifEmpty {
                entries.keys
                    .filter { it.startsWith("xl/worksheets/") && it.endsWith(".xml") }
                    .sorted()
                    .mapIndexed { idx, p -> "Sheet ${idx + 1}" to p }
            }

        val sheets = mutableListOf<DocSheet>()
        val raw = StringBuilder()

        for ((sheetName, relPath) in orderedSheets) {
            val normPath = normalizeZipRelativePath("xl", relPath)
            val xml = entries[normPath] ?: entries[relPath] ?: continue
            val (rows, formulas) = parseWorksheetXml(xml, sharedStrings)
            val cols = maxOf(
                rows.maxOfOrNull { it.size } ?: 0,
                (formulas.keys.mapNotNull { it.substringAfter(',').toIntOrNull() }.maxOrNull()?.plus(1)) ?: 0,
            )
            val rowCount = maxOf(
                rows.size,
                (formulas.keys.mapNotNull { it.substringBefore(',').toIntOrNull() }.maxOrNull()?.plus(1)) ?: 0,
            )
            val truncated = rowCount > MAX_SHEET_ROWS || cols > MAX_SHEET_COLS
            val bounded = rows.take(MAX_SHEET_ROWS).map { r ->
                if (r.size > MAX_SHEET_COLS) r.take(MAX_SHEET_COLS) else r
            }
            sheets += DocSheet(
                name = sheetName,
                rows = bounded,
                totalRows = rowCount,
                totalCols = cols.coerceAtMost(MAX_SHEET_COLS),
                truncated = truncated,
                formulas = formulas,
            )
        }

        val evaluatedSheets = ExcelFormulaEngine.populateMissingFormulaValues(sheets)
        evaluatedSheets.forEach { sh ->
            raw.append("### ").append(sh.name).append('\n')
            sh.rows.take(150).forEach { r -> raw.append(r.joinToString("\t")).append('\n') }
            raw.append('\n')
        }

        return ParsedLocalDocument(
            uri = uri,
            fileName = fileName,
            extension = ext,
            kind = DocumentKind.SPREADSHEET,
            formatLabel = "Excel (${ext.uppercase(Locale.ROOT)})",
            title = title,
            sizeBytes = size,
            pageCount = evaluatedSheets.size.coerceAtLeast(1),
            sheets = evaluatedSheets,
            rawText = raw.toString().take(MAX_RAW_CHARS),
        )
    }

    private fun parseSharedStrings(bytes: ByteArray): List<String> {
        val out = mutableListOf<String>()
        var inSi = false
        var inT = false
        var inRPh = false
        val sb = StringBuilder()
        parseXmlSax(
            bytes = bytes,
            onStart = { name, _ ->
                when (name) {
                    "si" -> { inSi = true; inRPh = false; sb.clear() }
                    "rPh" -> if (inSi) inRPh = true
                    "t" -> if (inSi && !inRPh) inT = true
                }
            },
            onText = { if (inSi && inT && !inRPh) sb.append(it) },
            onEnd = { name ->
                when (name) {
                    "t" -> inT = false
                    "rPh" -> inRPh = false
                    "si" -> { out += sb.toString(); inSi = false; inT = false; inRPh = false }
                }
            },
        )
        return out
    }

    private fun normalizeZipRelativePath(baseDir: String, rawTarget: String): String {
        val clean = rawTarget.trim().replace('\\', '/')
        val combined = if (clean.startsWith("/")) {
            clean.removePrefix("/")
        } else if (baseDir.isBlank()) {
            clean
        } else {
            "${baseDir.trimEnd('/')}/$clean"
        }
        val stack = ArrayDeque<String>()
        for (seg in combined.split('/')) {
            when (seg) {
                "", "." -> Unit
                ".." -> if (stack.isNotEmpty()) stack.removeLast()
                else -> stack.addLast(seg)
            }
        }
        return stack.joinToString("/")
    }

    private fun parseWorkbookRels(bytes: ByteArray): Map<String, String> {
        val map = mutableMapOf<String, String>()
        parseXmlSax(
            bytes = bytes,
            onStart = { name, attrs ->
                if (name == "Relationship") {
                    val id = attrs.attr("Id")
                    val target = attrs.attr("Target")
                    if (!id.isNullOrBlank() && !target.isNullOrBlank()) {
                        map[id] = target.removePrefix("/")
                    }
                }
            },
        )
        return map
    }

    private fun parseWorkbookSheetList(bytes: ByteArray, rels: Map<String, String>): List<Pair<String, String>> {
        val list = mutableListOf<Pair<String, String>>()
        var idx = 1
        parseXmlSax(
            bytes = bytes,
            onStart = { name, attrs ->
                if (name == "sheet") {
                    val sheetName = attrs.attr("name") ?: "Sheet $idx"
                    val rid = attrs.attr("id")
                    val target = (rid?.let { rels[it] }) ?: "worksheets/sheet$idx.xml"
                    list += sheetName to target
                    idx++
                }
            },
        )
        return list
    }

    private fun parseWorksheetXml(bytes: ByteArray, shared: List<String>): Pair<List<List<String>>, Map<String, String>> {
        val rows = mutableListOf<MutableList<String>>()
        val formulas = LinkedHashMap<String, String>()
        var currentRow = mutableListOf<String>()
        var currentRowIdx = -1
        var cellType = ""
        var cellColIdx = -1
        val valText = StringBuilder()
        val fText = StringBuilder()
        var inInlineText = false
        var inVal = false
        var inFormula = false

        parseXmlSax(
            bytes = bytes,
            onStart = { name, attrs ->
                when (name) {
                    "row" -> {
                        currentRowIdx = (attrs.attr("r")?.toIntOrNull()?.minus(1)) ?: rows.size
                        while (rows.size <= currentRowIdx && rows.size < MAX_SHEET_ROWS) {
                            rows.add(mutableListOf())
                        }
                        currentRow = rows.getOrNull(currentRowIdx) ?: mutableListOf()
                    }
                    "c" -> {
                        cellType = attrs.attr("t").orEmpty()
                        cellColIdx = excelRefToColIndex(attrs.attr("r").orEmpty())
                        valText.clear()
                        fText.clear()
                        inVal = false
                        inInlineText = false
                        inFormula = false
                    }
                    "v" -> inVal = true
                    "f" -> inFormula = true
                    "t" -> if (cellType == "inlineStr") inInlineText = true
                }
            },
            onText = { txt ->
                if (inFormula) fText.append(txt)
                else if (inVal || inInlineText) valText.append(txt)
            },
            onEnd = { name ->
                when (name) {
                    "f" -> inFormula = false
                    "v" -> inVal = false
                    "t" -> inInlineText = false
                    "c" -> {
                        val rawStr = valText.toString()
                        val resolved = when (cellType) {
                            "s" -> rawStr.toIntOrNull()?.let { shared.getOrNull(it) } ?: rawStr
                            "b" -> if (rawStr == "1") "TRUE" else "FALSE"
                            else -> rawStr
                        }
                        val targetIdx = if (cellColIdx >= 0) cellColIdx else currentRow.size
                        while (currentRow.size <= targetIdx && currentRow.size < MAX_SHEET_COLS) {
                            currentRow += ""
                        }
                        if (targetIdx in currentRow.indices) {
                            currentRow[targetIdx] = resolved
                        }
                        val formulaRaw = fText.toString().trim()
                        if (formulaRaw.isNotEmpty() && currentRowIdx in 0 until MAX_SHEET_ROWS && targetIdx in 0 until MAX_SHEET_COLS) {
                            val norm = if (formulaRaw.startsWith("=")) formulaRaw else "=$formulaRaw"
                            formulas["$currentRowIdx,$targetIdx"] = norm
                        }
                    }
                    "row" -> {
                        while (currentRow.isNotEmpty() && currentRow.last().isEmpty()) {
                            currentRow.removeAt(currentRow.lastIndex)
                        }
                    }
                }
            },
        )
        while (rows.isNotEmpty() && rows.last().isEmpty()) {
            rows.removeAt(rows.lastIndex)
        }
        return rows.map { it.toList() } to formulas
    }

    private fun excelRefToColIndex(ref: String): Int {
        var col = 0
        var seenLetter = false
        for (ch in ref) {
            if (ch in 'A'..'Z' || ch in 'a'..'z') {
                col = col * 26 + (ch.uppercaseChar() - 'A' + 1)
                seenLetter = true
            } else break
        }
        return if (seenLetter) (col - 1).coerceAtLeast(0) else -1
    }

    private fun parseDelimited(
        uri: String,
        fileName: String,
        ext: String,
        title: String,
        size: Long,
        bytes: ByteArray,
    ): ParsedLocalDocument {
        val delim = if (ext == "tsv") '\t' else ','
        val text = decodeUtf8BestEffort(bytes)
        val rows = mutableListOf<List<String>>()
        val currentRow = mutableListOf<String>()
        val field = StringBuilder()
        var inQuotes = false
        var i = 0
        while (i < text.length && rows.size < MAX_SHEET_ROWS) {
            val c = text[i]
            if (inQuotes) {
                if (c == '"') {
                    if (i + 1 < text.length && text[i + 1] == '"') {
                        field.append('"')
                        i += 2
                        continue
                    } else inQuotes = false
                } else field.append(c)
            } else {
                when (c) {
                    '"' -> if (field.isEmpty()) inQuotes = true else field.append(c)
                    delim -> {
                        currentRow += field.toString()
                        field.clear()
                    }
                    '\r', '\n' -> {
                        if (c == '\r' && i + 1 < text.length && text[i + 1] == '\n') i++
                        currentRow += field.toString()
                        field.clear()
                        if (currentRow.any { it.isNotEmpty() } || rows.isNotEmpty()) {
                            rows += currentRow.toList()
                        }
                        currentRow.clear()
                    }
                    else -> field.append(c)
                }
            }
            i++
        }
        if (field.isNotEmpty() || currentRow.isNotEmpty()) {
            currentRow += field.toString()
            rows += currentRow.toList()
        }
        val formulas = LinkedHashMap<String, String>()
        val cleanRows = rows.mapIndexed { rIdx, row ->
            row.mapIndexed { cIdx, cell ->
                val t = cell.trim()
                if (t.startsWith("=") && t.length > 1) {
                    formulas["$rIdx,$cIdx"] = t
                    ""
                } else cell
            }
        }
        val cols = (cleanRows.maxOfOrNull { it.size } ?: 0).coerceAtMost(MAX_SHEET_COLS)
        val populated = ExcelFormulaEngine.populateMissingFormulaValues(
            listOf(DocSheet(fileName, cleanRows, cleanRows.size, cols, false, formulas)),
        )
        return ParsedLocalDocument(
            uri = uri,
            fileName = fileName,
            extension = ext,
            kind = DocumentKind.SPREADSHEET,
            formatLabel = if (ext == "tsv") "TSV Sheet" else "CSV Sheet",
            title = title,
            sizeBytes = size,
            pageCount = 1,
            sheets = populated,
            rawText = text.take(MAX_RAW_CHARS),
        )
    }

    private fun parsePptx(
        uri: String,
        fileName: String,
        ext: String,
        title: String,
        size: Long,
        bytes: ByteArray,
    ): ParsedLocalDocument {
        val entries = readZipEntries(bytes) {
            (it.startsWith("ppt/slides/slide") || it.startsWith("ppt/notesSlides/notesSlide")) && it.endsWith(".xml")
        }
        val slideKeys = entries.keys
            .filter { it.startsWith("ppt/slides/slide") && it.endsWith(".xml") }
            .sortedBy { it.substringAfter("slide").substringBefore('.').toIntOrNull() ?: 9999 }

        val slides = mutableListOf<DocSlide>()
        val raw = StringBuilder()

        slideKeys.forEachIndexed { idx, path ->
            val num = path.substringAfter("slide").substringBefore('.').toIntOrNull() ?: (idx + 1)
            val texts = extractPptXmlParagraphs(entries[path]!!)
            val notesBytes = entries["ppt/notesSlides/notesSlide$num.xml"]
            val notes = notesBytes?.let { extractPptXmlParagraphs(it).joinToString(" ").trim() }?.ifBlank { null }
            val slideTitle = texts.firstOrNull() ?: "Slide $num"
            val body = if (texts.size > 1) texts.drop(1) else emptyList()
            slides += DocSlide(num, slideTitle, body, notes)
            raw.append("Slide ").append(num).append(": ").append(slideTitle).append('\n')
            body.forEach { raw.append("  • ").append(it).append('\n') }
            notes?.let { raw.append("  Notes: ").append(it).append('\n') }
            raw.append('\n')
        }

        return ParsedLocalDocument(
            uri = uri,
            fileName = fileName,
            extension = ext,
            kind = DocumentKind.PRESENTATION,
            formatLabel = "PowerPoint (${ext.uppercase(Locale.ROOT)})",
            title = slides.firstOrNull()?.title?.takeIf { it.length in 2..90 } ?: title,
            sizeBytes = size,
            pageCount = slides.size.coerceAtLeast(1),
            slides = slides,
            rawText = raw.toString().take(MAX_RAW_CHARS),
        )
    }

    private fun extractPptXmlParagraphs(bytes: ByteArray): List<String> {
        val list = mutableListOf<String>()
        var inP = false
        var inT = false
        val sb = StringBuilder()
        parseXmlSax(
            bytes = bytes,
            onStart = { name, _ ->
                when (name) {
                    "p" -> { inP = true; sb.clear() }
                    "t" -> if (inP) inT = true
                }
            },
            onText = { if (inP && inT) sb.append(it) },
            onEnd = { name ->
                when (name) {
                    "t" -> inT = false
                    "p" -> {
                        val t = sb.toString().trim()
                        if (t.isNotEmpty() && !t.all { it.isDigit() }) list += t
                        inP = false
                        inT = false
                    }
                }
            },
        )
        return list
    }

    private fun parseOdt(uri: String, fileName: String, title: String, size: Long, bytes: ByteArray): ParsedLocalDocument {
        val entries = readZipEntries(bytes) { it == "content.xml" }
        val xml = entries["content.xml"] ?: return parsePlainOrScan(uri, fileName, "odt", title, size, bytes)
        val blocks = mutableListOf<DocBlock>()
        val raw = StringBuilder()
        var collectDepth = 0
        var collectTag = "p"
        val sb = StringBuilder()
        parseXmlSax(
            bytes = xml,
            onStart = { name, _ ->
                if (collectDepth > 0) {
                    collectDepth++
                    if (name == "line-break" || name == "br") sb.append('\n')
                    if (name == "tab") sb.append('\t')
                } else if (name == "h" || name == "p") {
                    collectDepth = 1
                    collectTag = name
                    sb.clear()
                }
            },
            onText = { if (collectDepth > 0) sb.append(it) },
            onEnd = { _ ->
                if (collectDepth > 0) {
                    collectDepth--
                    if (collectDepth == 0) {
                        val t = sb.toString().trim()
                        if (t.isNotEmpty()) {
                            blocks += DocBlock(kind = if (collectTag == "h") "h2" else "p", text = t)
                            raw.append(t).append("\n\n")
                        }
                    }
                }
            },
        )
        return ParsedLocalDocument(uri, fileName, "odt", DocumentKind.WORD, "OpenDocument Text", title, size, 1, blocks = blocks, rawText = raw.toString().take(MAX_RAW_CHARS))
    }

    private fun parseOds(uri: String, fileName: String, title: String, size: Long, bytes: ByteArray): ParsedLocalDocument {
        val entries = readZipEntries(bytes) { it == "content.xml" }
        val xml = entries["content.xml"] ?: return parsePlainOrScan(uri, fileName, "ods", title, size, bytes)
        val sheets = mutableListOf<DocSheet>()
        var sheetName = "Sheet 1"
        var rows = mutableListOf<List<String>>()
        var row = mutableListOf<String>()
        var inTable = false
        var inCell = false
        var cellRepeat = 1
        val cellSb = StringBuilder()
        parseXmlSax(
            bytes = xml,
            onStart = { name, attrs ->
                when (name) {
                    "table" -> {
                        inTable = true
                        sheetName = attrs.attr("name") ?: "Sheet ${sheets.size + 1}"
                        rows = mutableListOf()
                    }
                    "table-row" -> if (inTable) row = mutableListOf()
                    "table-cell" -> if (inTable) {
                        inCell = true
                        cellRepeat = attrs.attr("number-columns-repeated")?.toIntOrNull()?.coerceIn(1, MAX_SHEET_COLS) ?: 1
                        cellSb.clear()
                    }
                    "line-break", "br" -> if (inCell) cellSb.append('\n')
                    "p" -> if (inCell && cellSb.isNotEmpty()) cellSb.append(' ')
                }
            },
            onText = { if (inCell) cellSb.append(it) },
            onEnd = { name ->
                when (name) {
                    "table-cell" -> if (inCell) {
                        val text = cellSb.toString().trim()
                        val remainingCols = (MAX_SHEET_COLS - row.size).coerceAtLeast(0)
                        val reps = if (text.isNotEmpty()) {
                            cellRepeat.coerceAtMost(remainingCols)
                        } else {
                            cellRepeat.coerceAtMost(minOf(16, remainingCols))
                        }
                        repeat(reps) { row += text }
                        inCell = false
                    }
                    "table-row" -> if (inTable) {
                        while (row.isNotEmpty() && row.last().isEmpty()) row.removeAt(row.lastIndex)
                        if (row.isNotEmpty() && rows.size < MAX_SHEET_ROWS) rows += row.toList()
                    }
                    "table" -> if (inTable) {
                        val cols = rows.maxOfOrNull { it.size } ?: 0
                        sheets += DocSheet(sheetName, rows, rows.size, cols, false)
                        inTable = false
                    }
                }
            },
        )
        return ParsedLocalDocument(
            uri = uri, fileName = fileName, extension = "ods", kind = DocumentKind.SPREADSHEET,
            formatLabel = "OpenDocument Sheet", title = title, sizeBytes = size,
            pageCount = sheets.size.coerceAtLeast(1), sheets = sheets,
            rawText = sheets.joinToString("\n") { s -> "${s.name}\n" + s.rows.take(80).joinToString("\n") { it.joinToString("\t") } }.take(MAX_RAW_CHARS),
        )
    }

    private fun parseOdp(uri: String, fileName: String, title: String, size: Long, bytes: ByteArray): ParsedLocalDocument {
        val entries = readZipEntries(bytes) { it == "content.xml" }
        val xml = entries["content.xml"] ?: return parsePlainOrScan(uri, fileName, "odp", title, size, bytes)
        val slides = mutableListOf<DocSlide>()
        var inPage = false
        var lines = mutableListOf<String>()
        var collectDepth = 0
        val sb = StringBuilder()
        parseXmlSax(
            bytes = xml,
            onStart = { name, _ ->
                if (name == "page") {
                    inPage = true
                    lines = mutableListOf()
                } else if (inPage) {
                    if (collectDepth > 0) collectDepth++
                    else if (name == "p" || name == "h") { collectDepth = 1; sb.clear() }
                }
            },
            onText = { if (inPage && collectDepth > 0) sb.append(it) },
            onEnd = { name ->
                if (collectDepth > 0) {
                    collectDepth--
                    if (collectDepth == 0) {
                        val t = sb.toString().trim()
                        if (t.isNotEmpty()) lines += t
                    }
                } else if (name == "page" && inPage) {
                    val num = slides.size + 1
                    slides += DocSlide(num, lines.firstOrNull() ?: "Slide $num", lines.drop(1))
                    inPage = false
                }
            },
        )
        return ParsedLocalDocument(
            uri = uri, fileName = fileName, extension = "odp", kind = DocumentKind.PRESENTATION,
            formatLabel = "OpenDocument Slides", title = title, sizeBytes = size,
            pageCount = slides.size.coerceAtLeast(1), slides = slides,
            rawText = slides.joinToString("\n\n") { "Slide ${it.number}: ${it.title}\n" + it.body.joinToString("\n") }.take(MAX_RAW_CHARS),
        )
    }

    private fun resolveEpubSpineOrder(entries: Map<String, ByteArray>): List<String> {
        val opfEntry = entries.entries.firstOrNull { it.key.endsWith(".opf", ignoreCase = true) }
        val allHtml = entries.keys.filter { !it.endsWith(".opf", ignoreCase = true) }
        if (opfEntry == null) return allHtml.sorted()

        val opfDir = opfEntry.key.substringBeforeLast('/', "")
        val manifest = mutableMapOf<String, String>()
        val spineIds = mutableListOf<String>()
        parseXmlSax(
            bytes = opfEntry.value,
            onStart = { name, attrs ->
                when (name) {
                    "item" -> {
                        val id = attrs.attr("id")
                        val href = attrs.attr("href")
                        if (!id.isNullOrBlank() && !href.isNullOrBlank()) {
                            manifest[id] = normalizeZipRelativePath(opfDir, href.substringBefore('#'))
                        }
                    }
                    "itemref" -> {
                        val idref = attrs.attr("idref")
                        if (!idref.isNullOrBlank()) spineIds += idref
                    }
                }
            },
        )
        val ordered = LinkedHashSet<String>()
        spineIds.forEach { id ->
            val target = manifest[id]
            if (target != null && entries.containsKey(target)) ordered += target
        }
        allHtml.sorted().forEach { ordered += it }
        return ordered.toList()
    }

    private fun parseEpub(uri: String, fileName: String, title: String, size: Long, bytes: ByteArray): ParsedLocalDocument {
        val entries = readZipEntries(bytes) { name ->
            val low = name.lowercase(Locale.ROOT)
            low.endsWith(".html") || low.endsWith(".xhtml") || low.endsWith(".htm") || low.endsWith(".opf")
        }
        val htmlKeys = resolveEpubSpineOrder(entries)
        val blocks = mutableListOf<DocBlock>()
        val raw = StringBuilder()
        for (k in htmlKeys) {
            val cleaned = String(entries[k]!!, StandardCharsets.UTF_8)
                .replace("(?is)<(script|style)[^>]*>.*?</\\1>".toRegex(), "")
                .replace("(?i)</?(p|div|h1|h2|h3|li|br|tr)[^>]*>".toRegex(), "\n")
                .replace("<[^>]+>".toRegex(), " ")
                .replace("&nbsp;", " ")
                .replace("&amp;", "&")
                .replace("&lt;", "<")
                .replace("&gt;", ">")
            cleaned.lines().map { it.trim().replace("\\s+".toRegex(), " ") }.filter { it.isNotEmpty() }.forEach { line ->
                blocks += DocBlock("p", text = line)
                raw.append(line).append('\n')
            }
        }
        return ParsedLocalDocument(uri, fileName, "epub", DocumentKind.EBOOK, "EPUB eBook", title, size, htmlKeys.size.coerceAtLeast(1), blocks = blocks, rawText = raw.toString().take(MAX_RAW_CHARS))
    }

    private fun parseRtf(uri: String, fileName: String, title: String, size: Long, bytes: ByteArray): ParsedLocalDocument {
        val s = String(bytes, StandardCharsets.ISO_8859_1)
        val out = StringBuilder()
        var depth = 0
        var skipDepth = -1
        var i = 0
        val skipGroups = setOf("fonttbl", "colortbl", "stylesheet", "info", "pict", "object", "header", "footer")
        while (i < s.length) {
            val ch = s[i]
            when (ch) {
                '{' -> depth++
                '}' -> {
                    if (skipDepth == depth) skipDepth = -1
                    depth = (depth - 1).coerceAtLeast(0)
                }
                '\\' -> {
                    i++
                    if (i >= s.length) break
                    val next = s[i]
                    if (next == '\'' && i + 2 < s.length) {
                        val code = s.substring(i + 1, i + 3).toIntOrNull(16)
                        if (code != null && skipDepth < 0) out.append(code.toChar())
                        i += 2
                    } else if (next == '\\' || next == '{' || next == '}') {
                        if (skipDepth < 0) out.append(next)
                    } else if (next.isLetter()) {
                        val start = i
                        while (i < s.length && s[i].isLetter()) i++
                        val word = s.substring(start, i)
                        val numStart = i
                        if (i < s.length && (s[i] == '-' || s[i].isDigit())) {
                            i++
                            while (i < s.length && s[i].isDigit()) i++
                        }
                        val numVal = s.substring(numStart, i).toIntOrNull()
                        if (i < s.length && s[i] == ' ') i++
                        i--
                        if (word in skipGroups && skipDepth < 0) {
                            skipDepth = depth
                        } else if (skipDepth < 0) {
                            when (word) {
                                "par", "line" -> out.append('\n')
                                "tab" -> out.append('\t')
                                "emdash" -> out.append('—')
                                "endash" -> out.append('–')
                                "u" -> if (numVal != null) {
                                    val uCode = if (numVal < 0) numVal + 65536 else numVal
                                    out.append(uCode.toChar())
                                }
                            }
                        }
                    }
                }
                '\r', '\n' -> Unit
                else -> if (skipDepth < 0) out.append(ch)
            }
            i++
        }
        val text = out.toString().trim()
        return ParsedLocalDocument(uri, fileName, "rtf", DocumentKind.WORD, "Rich Text (RTF)", title, size, 1, blocks = textToParagraphBlocks(text), rawText = text.take(MAX_RAW_CHARS))
    }

    private fun parseLegacyBinaryOffice(uri: String, fileName: String, ext: String, title: String, size: Long, bytes: ByteArray): ParsedLocalDocument {
        // Check if misnamed OOXML or RTF
        if (bytes.size >= 4 && bytes[0] == 'P'.code.toByte() && bytes[1] == 'K'.code.toByte()) {
            return when (ext) {
                "doc" -> parseDocx(uri, fileName, "docx", title, size, bytes)
                "xls" -> parseXlsx(uri, fileName, "xlsx", title, size, bytes)
                else -> parsePptx(uri, fileName, "pptx", title, size, bytes)
            }
        }
        if (bytes.size >= 5 && String(bytes, 0, 5, StandardCharsets.US_ASCII) == "{\\rtf") {
            return parseRtf(uri, fileName, title, size, bytes)
        }
        val text = extractBestPrintableStrings(bytes)
        val label = when (ext) {
            "doc" -> "Word 97-2003 (.doc)"
            "xls" -> "Excel 97-2003 (.xls)"
            else -> "PowerPoint 97-2003 (.ppt)"
        }
        return ParsedLocalDocument(
            uri = uri, fileName = fileName, extension = ext,
            kind = when (ext) {
                "xls" -> DocumentKind.TEXT
                else -> DocumentKind.WORD
            },
            formatLabel = label, title = title, sizeBytes = size, pageCount = 1,
            blocks = textToParagraphBlocks(text),
            rawText = text.take(MAX_RAW_CHARS),
            warning = "Legacy binary $label opened via offline text extraction.",
        )
    }

    private fun parseMarkdown(uri: String, fileName: String, ext: String, title: String, size: Long, bytes: ByteArray): ParsedLocalDocument {
        val text = decodeUtf8BestEffort(bytes)
        val blocks = mutableListOf<DocBlock>()
        val listAcc = mutableListOf<String>()
        fun flush() {
            if (listAcc.isNotEmpty()) {
                blocks += DocBlock("list", items = listAcc.toList())
                listAcc.clear()
            }
        }
        for (line in text.lines()) {
            val tr = line.trim()
            when {
                tr.isEmpty() -> flush()
                tr.startsWith("# ") -> { flush(); blocks += DocBlock("h1", text = tr.removePrefix("# ").trim()) }
                tr.startsWith("## ") -> { flush(); blocks += DocBlock("h2", text = tr.removePrefix("## ").trim()) }
                tr.startsWith("### ") -> { flush(); blocks += DocBlock("h3", text = tr.removePrefix("### ").trim()) }
                tr.startsWith("- ") || tr.startsWith("* ") -> listAcc += tr.drop(2).trim()
                else -> { flush(); blocks += DocBlock("p", text = tr) }
            }
        }
        flush()
        return ParsedLocalDocument(uri, fileName, ext, DocumentKind.MARKDOWN, "Markdown", title, size, 1, blocks = blocks, rawText = text.take(MAX_RAW_CHARS))
    }

    private fun parseCodeOrData(uri: String, fileName: String, ext: String, title: String, size: Long, bytes: ByteArray): ParsedLocalDocument {
        val text = decodeUtf8BestEffort(bytes)
        return ParsedLocalDocument(
            uri = uri, fileName = fileName, extension = ext, kind = DocumentKind.CODE,
            formatLabel = ext.uppercase(Locale.ROOT), title = title, sizeBytes = size, pageCount = 1,
            rawText = text.take(MAX_RAW_CHARS),
        )
    }

    private fun parsePlainOrScan(uri: String, fileName: String, ext: String, title: String, size: Long, bytes: ByteArray): ParsedLocalDocument {
        val isText = bytes.take(4096).count { b -> b == 0.toByte() } == 0
        val text = if (isText) decodeUtf8BestEffort(bytes) else extractBestPrintableStrings(bytes)
        return ParsedLocalDocument(
            uri = uri, fileName = fileName, extension = ext, kind = DocumentKind.TEXT,
            formatLabel = if (ext.isBlank()) "Document" else ext.uppercase(Locale.ROOT),
            title = title, sizeBytes = size, pageCount = 1,
            blocks = textToParagraphBlocks(text),
            rawText = text.take(MAX_RAW_CHARS),
            warning = if (!isText) "Binary file opened with offline readable-text extraction." else null,
        )
    }

    /** Extracts uncompressed + FlateDecode PDF content stream text cleanly on-device for AI and search. */
    fun extractPdfText(bytes: ByteArray): String {
        val latin = String(bytes, StandardCharsets.ISO_8859_1)
        val out = StringBuilder()
        fun extractOperators(chunk: String) {
            var i = 0
            while (i < chunk.length) {
                if (chunk[i] == '(') {
                    val sb = StringBuilder()
                    i++
                    var depth = 1
                    while (i < chunk.length && depth > 0) {
                        val c = chunk[i]
                        if (c == '\\' && i + 1 < chunk.length) {
                            i++
                            when (chunk[i]) {
                                'n' -> sb.append('\n')
                                'r', 't' -> sb.append(' ')
                                '\\', '(', ')' -> sb.append(chunk[i])
                                else -> sb.append(chunk[i])
                            }
                        } else if (c == '(') {
                            depth++; sb.append(c)
                        } else if (c == ')') {
                            depth--; if (depth > 0) sb.append(c)
                        } else if (c.code in 32..126) {
                            sb.append(c)
                        }
                        i++
                    }
                    val clean = sb.toString().trim()
                    if (clean.isNotEmpty()) out.append(clean).append(' ')
                } else {
                    if (i + 2 < chunk.length && chunk[i] == 'E' && chunk[i + 1] == 'T' && chunk[i + 2].isWhitespace()) {
                        out.append('\n')
                    }
                    i++
                }
            }
        }

        // Extract literal operators outside binary `stream...endstream` blocks first, then inflate FlateDecode streams.
        var scanPos = 0
        while (scanPos < latin.length) {
            val sIdx = latin.indexOf("stream", scanPos)
            if (sIdx < 0) {
                extractOperators(latin.substring(scanPos))
                break
            }
            if (sIdx > scanPos) {
                extractOperators(latin.substring(scanPos, sIdx))
            }
            val eIdx = latin.indexOf("endstream", sIdx + 6)
            if (eIdx < 0) break
            scanPos = eIdx + 9
        }
        var pos = 0
        while (pos < bytes.size) {
            val sIdx = latin.indexOf("stream", pos)
            if (sIdx < 0) break
            var dataStart = sIdx + 6
            if (dataStart < bytes.size && bytes[dataStart] == '\r'.code.toByte()) dataStart++
            if (dataStart < bytes.size && bytes[dataStart] == '\n'.code.toByte()) dataStart++
            val eIdx = latin.indexOf("endstream", dataStart)
            if (eIdx < 0) break
            val sliceLen = (eIdx - dataStart).coerceIn(0, MAX_ENTRY_BYTES)
            if (sliceLen in 8..MAX_ENTRY_BYTES) {
                runCatching {
                    val inf = Inflater()
                    inf.setInput(bytes, dataStart, sliceLen)
                    val buf = ByteArray(4096)
                    val baos = ByteArrayOutputStream()
                    var total = 0
                    while (!inf.finished() && total < 2_000_000) {
                        val n = inf.inflate(buf)
                        if (n == 0) break
                        baos.write(buf, 0, n)
                        total += n
                    }
                    inf.end()
                    val decoded = String(baos.toByteArray(), StandardCharsets.ISO_8859_1)
                    if (decoded.contains("BT") || decoded.contains("Tj") || decoded.contains("TJ")) {
                        extractOperators(decoded)
                    }
                }
            }
            pos = eIdx + 9
        }
        return out.toString().replace("[ \t]{2,}".toRegex(), " ").lines().map { it.trim() }.filter { it.isNotEmpty() }.joinToString("\n")
    }

    private fun inferExtension(fileName: String, mime: String, bytes: ByteArray): String {
        val ext = fileName.substringAfterLast('.', "").lowercase(Locale.ROOT)
        if (ext.isNotBlank()) return ext
        if (bytes.size >= 4 && bytes[0] == '%'.code.toByte() && bytes[1] == 'P'.code.toByte() && bytes[2] == 'D'.code.toByte() && bytes[3] == 'F'.code.toByte()) {
            return "pdf"
        }
        val m = mime.lowercase(Locale.ROOT)
        return when {
            m == "application/pdf" -> "pdf"
            m.contains("wordprocessingml") -> "docx"
            m.contains("spreadsheetml") -> "xlsx"
            m.contains("presentationml") -> "pptx"
            m == "application/msword" -> "doc"
            m == "application/vnd.ms-excel" -> "xls"
            m == "application/vnd.ms-powerpoint" -> "ppt"
            m == "application/epub+zip" -> "epub"
            m == "text/csv" -> "csv"
            m == "text/markdown" -> "md"
            m == "application/json" -> "json"
            else -> "txt"
        }
    }

    private fun readZipEntries(bytes: ByteArray, wanted: (String) -> Boolean): Map<String, ByteArray> {
        val out = mutableMapOf<String, ByteArray>()
        var grandTotal = 0L
        ZipInputStream(ByteArrayInputStream(bytes)).use { zis ->
            var entry = zis.nextEntry
            val buf = ByteArray(8192)
            while (entry != null && grandTotal < MAX_TOTAL_ZIP_BYTES) {
                val name = entry.name
                if (!entry.isDirectory && wanted(name)) {
                    val baos = ByteArrayOutputStream()
                    var total = 0
                    while (total < MAX_ENTRY_BYTES && grandTotal < MAX_TOTAL_ZIP_BYTES) {
                        val n = zis.read(buf)
                        if (n <= 0) break
                        baos.write(buf, 0, n)
                        total += n
                        grandTotal += n
                    }
                    out[name] = baos.toByteArray()
                }
                zis.closeEntry()
                entry = zis.nextEntry
            }
        }
        return out
    }

    private fun Attributes.attr(name: String): String? {
        getValue(name)?.let { return it }
        for (i in 0 until length) {
            if (getLocalName(i) == name || getQName(i).substringAfter(':') == name) {
                return getValue(i)
            }
        }
        return null
    }

    private inline fun parseXmlSax(
        bytes: ByteArray,
        crossinline onStart: (tag: String, attrs: Attributes) -> Unit = { _, _ -> },
        crossinline onText: (text: String) -> Unit = {},
        crossinline onEnd: (tag: String) -> Unit = {},
    ) {
        val spf = SAXParserFactory.newInstance().apply {
            isNamespaceAware = false
            runCatching { setFeature("http://xml.org/sax/features/external-general-entities", false) }
            runCatching { setFeature("http://xml.org/sax/features/external-parameter-entities", false) }
            runCatching { setFeature("http://apache.org/xml/features/disallow-doctype-decl", true) }
        }
        val handler = object : DefaultHandler() {
            override fun startElement(uri: String?, localName: String?, qName: String?, attributes: Attributes?) {
                val tag = (localName?.takeIf { it.isNotEmpty() } ?: qName.orEmpty()).substringAfter(':')
                if (attributes != null) onStart(tag, attributes)
            }

            override fun characters(ch: CharArray, start: Int, length: Int) {
                onText(String(ch, start, length))
            }

            override fun endElement(uri: String?, localName: String?, qName: String?) {
                val tag = (localName?.takeIf { it.isNotEmpty() } ?: qName.orEmpty()).substringAfter(':')
                onEnd(tag)
            }
        }
        spf.newSAXParser().parse(ByteArrayInputStream(bytes), handler)
    }

    private fun textToParagraphBlocks(text: String): List<DocBlock> =
        text.split("\\n{2,}".toRegex())
            .map { it.trim() }
            .filter { it.isNotEmpty() }
            .take(1500)
            .map { DocBlock("p", text = it) }

    private fun decodeUtf8BestEffort(bytes: ByteArray): String =
        if (bytes.size >= 2 && bytes[0] == 0xFF.toByte() && bytes[1] == 0xFE.toByte()) {
            String(bytes, 2, bytes.size - 2, StandardCharsets.UTF_16LE)
        } else if (bytes.size >= 2 && bytes[0] == 0xFE.toByte() && bytes[1] == 0xFF.toByte()) {
            String(bytes, 2, bytes.size - 2, StandardCharsets.UTF_16BE)
        } else {
            String(bytes, StandardCharsets.UTF_8).removePrefix("\uFEFF")
        }

    private fun extractBestPrintableStrings(bytes: ByteArray): String {
        val ascii = StringBuilder()
        val run = StringBuilder()
        for (b in bytes.take(6 * 1024 * 1024)) {
            val c = b.toInt() and 0xFF
            if (c in 32..126 || c == 9) {
                run.append(c.toChar())
            } else {
                if (run.length >= 6 && run.any { it.isLetterOrDigit() }) {
                    ascii.append(run).append('\n')
                }
                run.clear()
            }
        }
        return ascii.toString().trim()
    }

    private fun resolveDisplayName(context: Context, uri: Uri): String {
        if (uri.scheme == "file") {
            return uri.lastPathSegment?.takeIf { it.isNotBlank() } ?: "Document"
        }
        runCatching {
            context.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { c ->
                if (c.moveToFirst()) {
                    val idx = c.getColumnIndex(OpenableColumns.DISPLAY_NAME)
                    if (idx >= 0) {
                        val name = c.getString(idx)
                        if (!name.isNullOrBlank()) return name
                    }
                }
            }
        }
        return uri.lastPathSegment?.substringAfterLast('/')?.ifBlank { "Document" } ?: "Document"
    }

    private fun readUriBytesCapped(context: Context, uri: Uri): ByteArray {
        val stream = context.contentResolver.openInputStream(uri)
            ?: error("Unable to open document stream")
        return stream.use { input ->
            val baos = ByteArrayOutputStream()
            val buf = ByteArray(16_384)
            var total = 0
            while (true) {
                val n = input.read(buf)
                if (n <= 0) break
                total += n
                if (total > MAX_FILE_BYTES) error("Document exceeds 40 MB limit")
                baos.write(buf, 0, n)
            }
            baos.toByteArray()
        }
    }

    private fun stagePdfCacheFile(context: Context, uri: Uri, bytes: ByteArray): File {
        val cacheDir = File(context.cacheDir, "doc_pdf").apply { mkdirs() }
        // Keep cache bounded to last 6 PDFs
        cacheDir.listFiles()?.sortedBy { it.lastModified() }?.dropLast(5)?.forEach { it.delete() }
        val hash = MessageDigest.getInstance("SHA-256")
            .digest(uri.toString().toByteArray(StandardCharsets.UTF_8))
            .joinToString("") { "%02x".format(it) }
            .take(16)
        val file = File(cacheDir, "doc_$hash.pdf")
        FileOutputStream(file).use { it.write(bytes) }
        return file
    }

    private fun inspectPdfPageCountFileOrNull(file: File): Int? = runCatching {
        ParcelFileDescriptor.open(file, ParcelFileDescriptor.MODE_READ_ONLY).use { pfd ->
            PdfRenderer(pfd).use { it.pageCount }
        }
    }.getOrNull()

    private fun uriToLocalFile(context: Context, uriString: String): File? {
        val u = Uri.parse(uriString)
        if (u.scheme == "file" && u.path != null) {
            return File(u.path!!)
        }
        val dir = File(context.cacheDir, "doc_pdf")
        return dir.listFiles()?.firstOrNull { it.toURI().toString() == uriString }
    }
}

package com.brexther.brexsearch.ui.screens

import android.graphics.Bitmap
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTransformGestures
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.AutoAwesome
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.Contrast
import androidx.compose.material.icons.rounded.Description
import androidx.compose.material.icons.rounded.FolderOpen
import androidx.compose.material.icons.rounded.PictureAsPdf
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material.icons.rounded.Slideshow
import androidx.compose.material.icons.rounded.TableChart
import androidx.compose.material.icons.rounded.Warning
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.FilterChip
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ColorFilter
import androidx.compose.ui.graphics.ColorMatrix
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import com.brexther.brexsearch.core.DocBlock
import com.brexther.brexsearch.core.DocSheet
import com.brexther.brexsearch.core.DocumentEngine
import com.brexther.brexsearch.core.DocumentKind
import com.brexther.brexsearch.core.ExcelFormulaEngine
import com.brexther.brexsearch.core.ParsedLocalDocument
import com.brexther.brexsearch.ui.components.BrexBadge
import com.brexther.brexsearch.ui.components.BrexStatTile
import com.brexther.brexsearch.ui.components.BrexSurfaceCard
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.util.Locale

private enum class DocReadTheme(val label: String, val bg: Color, val ink: Color, val card: Color) {
    PAPER("Paper", Color(0xFFF8F9FB), Color(0xFF151922), Color(0xFFFFFFFF)),
    SEPIA("Sepia", Color(0xFFF6EFE2), Color(0xFF282015), Color(0xFFFBF5EA)),
    DARK("Dark", Color(0xFF0E1219), Color(0xFFECEFF4), Color(0xFF161C27)),
}

@Composable
fun DocumentReaderOverlay(
    document: ParsedLocalDocument?,
    loading: Boolean,
    isDarkUi: Boolean,
    onDismiss: () -> Unit,
    onOpenAnother: () -> Unit,
    onAskAi: () -> Unit,
) {
    var searchOpen by remember { mutableStateOf(false) }
    var searchQuery by remember { mutableStateOf("") }
    var readTheme by remember(document?.uri, isDarkUi) {
        mutableStateOf(if (isDarkUi) DocReadTheme.DARK else DocReadTheme.PAPER)
    }
    var fontSizeSp by remember { mutableIntStateOf(15) }
    var pdfNightMode by remember { mutableStateOf(false) }
    var pdfTextFallback by remember { mutableStateOf(false) }

    Dialog(
        onDismissRequest = onDismiss,
        properties = DialogProperties(usePlatformDefaultWidth = false, decorFitsSystemWindows = false),
    ) {
        Surface(
            color = readTheme.bg,
            contentColor = readTheme.ink,
            modifier = Modifier.fillMaxSize(),
        ) {
            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .statusBarsPadding()
                    .navigationBarsPadding(),
            ) {
                // Top Bar
                Surface(color = readTheme.card, contentColor = readTheme.ink) {
                    Column {
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(horizontal = 8.dp, vertical = 6.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            IconButton(onClick = onDismiss) {
                                Icon(Icons.Rounded.Close, contentDescription = "Close Document")
                            }
                            Icon(
                                imageVector = when (document?.kind) {
                                    DocumentKind.PDF -> Icons.Rounded.PictureAsPdf
                                    DocumentKind.SPREADSHEET -> Icons.Rounded.TableChart
                                    DocumentKind.PRESENTATION -> Icons.Rounded.Slideshow
                                    else -> Icons.Rounded.Description
                                },
                                contentDescription = null,
                                tint = MaterialTheme.colorScheme.primary,
                                modifier = Modifier.size(20.dp),
                            )
                            Spacer(Modifier.width(8.dp))
                            Column(modifier = Modifier.weight(1f)) {
                                Text(
                                    text = document?.title ?: "Opening Document…",
                                    fontWeight = FontWeight.Bold,
                                    fontSize = 14.5.sp,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                                if (document != null) {
                                    Text(
                                        text = "${document.formatLabel} · ${formatSizeKb(document.sizeBytes)}",
                                        fontSize = 11.sp,
                                        color = readTheme.ink.copy(alpha = 0.65f),
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                }
                            }
                            if (document != null) {
                                IconButton(onClick = { searchOpen = !searchOpen; if (!searchOpen) searchQuery = "" }) {
                                    Icon(Icons.Rounded.Search, contentDescription = "Search Document")
                                }
                                IconButton(onClick = onAskAi) {
                                    Icon(Icons.Rounded.AutoAwesome, contentDescription = "Ask AI", tint = MaterialTheme.colorScheme.primary)
                                }
                            }
                            IconButton(onClick = onOpenAnother) {
                                Icon(Icons.Rounded.FolderOpen, contentDescription = "Open File")
                            }
                        }

                        if (searchOpen && document != null) {
                            OutlinedTextField(
                                value = searchQuery,
                                onValueChange = { searchQuery = it },
                                placeholder = { Text("Search inside document or sheet…") },
                                singleLine = true,
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(horizontal = 12.dp, vertical = 6.dp),
                            )
                        }

                        if (document != null) {
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .horizontalScroll(rememberScrollState())
                                    .padding(horizontal = 12.dp, vertical = 4.dp),
                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                if (document.isPdfVisual) {
                                    FilterChip(
                                        selected = !pdfTextFallback,
                                        onClick = { pdfTextFallback = false },
                                        label = { Text("PDF Pages (${document.pageCount})") },
                                    )
                                    FilterChip(
                                        selected = pdfTextFallback,
                                        onClick = { pdfTextFallback = true },
                                        label = { Text("Reader Text") },
                                    )
                                    if (!pdfTextFallback) {
                                        FilterChip(
                                            selected = pdfNightMode,
                                            onClick = { pdfNightMode = !pdfNightMode },
                                            leadingIcon = { Icon(Icons.Rounded.Contrast, null, Modifier.size(15.dp)) },
                                            label = { Text("Night Ink") },
                                        )
                                    }
                                }
                                if (!document.isPdfVisual || pdfTextFallback) {
                                    DocReadTheme.entries.forEach { t ->
                                        FilterChip(
                                            selected = readTheme == t,
                                            onClick = { readTheme = t },
                                            label = { Text(t.label) },
                                        )
                                    }
                                    if (document.kind != DocumentKind.SPREADSHEET) {
                                        TextButton(onClick = { fontSizeSp = (fontSizeSp - 1).coerceAtLeast(12) }) {
                                            Text("A-", fontWeight = FontWeight.Bold)
                                        }
                                        TextButton(onClick = { fontSizeSp = (fontSizeSp + 1).coerceAtMost(24) }) {
                                            Text("A+", fontWeight = FontWeight.Bold)
                                        }
                                    }
                                }
                            }
                        }
                        HorizontalDivider(color = readTheme.ink.copy(alpha = 0.1f))
                    }
                }

                if (loading) {
                    Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                        Column(horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(12.dp)) {
                            CircularProgressIndicator()
                            Text("Loading document…", fontSize = 13.5.sp)
                        }
                    }
                } else if (document != null) {
                    if (document.warning != null) {
                        Surface(
                            color = Color(0x28F59E0B),
                            contentColor = Color(0xFFD97706),
                            modifier = Modifier.fillMaxWidth(),
                        ) {
                            Row(
                                modifier = Modifier.padding(horizontal = 14.dp, vertical = 8.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                            ) {
                                Icon(Icons.Rounded.Warning, null, modifier = Modifier.size(16.dp))
                                Text(document.warning, fontSize = 12.sp)
                            }
                        }
                    }

                    when {
                        document.isPdfVisual && !pdfTextFallback -> {
                            PdfVisualPagesView(
                                doc = document,
                                nightMode = pdfNightMode,
                            )
                        }
                        document.kind == DocumentKind.SPREADSHEET && document.sheets.isNotEmpty() -> {
                            SpreadsheetReaderView(
                                sheets = document.sheets,
                                query = searchQuery,
                                theme = readTheme,
                            )
                        }
                        document.kind == DocumentKind.PRESENTATION && document.slides.isNotEmpty() -> {
                            PresentationReaderView(
                                doc = document,
                                query = searchQuery,
                                theme = readTheme,
                                fontSizeSp = fontSizeSp,
                            )
                        }
                        document.kind == DocumentKind.CODE -> {
                            CodeReaderView(
                                rawText = document.rawText,
                                query = searchQuery,
                                theme = readTheme,
                                fontSizeSp = fontSizeSp,
                            )
                        }
                        else -> {
                            ProseBlocksReaderView(
                                doc = document,
                                query = searchQuery,
                                theme = readTheme,
                                fontSizeSp = fontSizeSp,
                            )
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun PdfVisualPagesView(doc: ParsedLocalDocument, nightMode: Boolean) {
    val context = LocalContext.current
    val density = LocalDensity.current
    val listState = rememberLazyListState()
    var zoom by remember { mutableFloatStateOf(1f) }

    val nightFilter = remember(nightMode) {
        if (!nightMode) null
        else ColorFilter.colorMatrix(
            ColorMatrix(
                floatArrayOf(
                    -1f, 0f, 0f, 0f, 255f,
                    0f, -1f, 0f, 0f, 255f,
                    0f, 0f, -1f, 0f, 255f,
                    0f, 0f, 0f, 1f, 0f,
                ),
            ),
        )
    }

    BoxWithConstraints(
        modifier = Modifier
            .fillMaxSize()
            .pointerInput(doc.uri) {
                detectTransformGestures { _, _, scaleChange, _ ->
                    if (scaleChange != 1f) {
                        zoom = (zoom * scaleChange).coerceIn(1f, 2.8f)
                    }
                }
            },
    ) {
        val pageRenderWidth = with(density) { (maxWidth - 24.dp).toPx().toInt().coerceIn(720, 1440) }
        LazyColumn(
            state = listState,
            contentPadding = PaddingValues(12.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
            modifier = Modifier
                .fillMaxSize()
                .graphicsLayer {
                    scaleX = zoom
                    scaleY = zoom
                },
        ) {
            items(doc.pageCount, key = { it }) { pageIdx ->
                var bmp by remember(doc.uri, pageIdx) { mutableStateOf<Bitmap?>(null) }
                LaunchedEffect(doc.uri, pageIdx, pageRenderWidth) {
                    bmp = DocumentEngine.renderPdfPage(context, doc.uri, pageIdx, pageRenderWidth)
                }
                Surface(
                    shape = RoundedCornerShape(10.dp),
                    color = Color.White,
                    tonalElevation = 2.dp,
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    val ready = bmp
                    if (ready == null) {
                        Box(
                            modifier = Modifier
                                .fillMaxWidth()
                                .aspectRatio(0.75f),
                            contentAlignment = Alignment.Center,
                        ) {
                            Text("Rendering page ${pageIdx + 1}…", color = Color(0xFF64748B), fontSize = 12.sp)
                        }
                    } else {
                        Image(
                            bitmap = ready.asImageBitmap(),
                            contentDescription = "PDF page ${pageIdx + 1}",
                            contentScale = ContentScale.FillWidth,
                            colorFilter = nightFilter,
                            modifier = Modifier.fillMaxWidth(),
                        )
                    }
                }
            }
        }

        Surface(
            color = Color(0xD80F172A),
            contentColor = Color.White,
            shape = RoundedCornerShape(999.dp),
            modifier = Modifier
                .align(Alignment.BottomCenter)
                .padding(bottom = 14.dp),
        ) {
            Text(
                text = "Page ${(listState.firstVisibleItemIndex + 1).coerceAtMost(doc.pageCount)} / ${doc.pageCount}" +
                    if (zoom > 1.05f) " · ${"%.1f".format(zoom)}x" else "",
                fontSize = 11.5.sp,
                fontWeight = FontWeight.SemiBold,
                modifier = Modifier.padding(horizontal = 14.dp, vertical = 6.dp),
            )
        }
    }
}

@Composable
private fun SpreadsheetReaderView(sheets: List<DocSheet>, query: String, theme: DocReadTheme) {
    var activeIdx by remember(sheets) { mutableIntStateOf(0) }
    var headerRowOn by remember { mutableStateOf(true) }
    var showFormulas by remember { mutableStateOf(false) }
    var showFxCatalog by remember { mutableStateOf(false) }
    var fxSearch by remember { mutableStateOf("") }
    var selectedRef by remember(sheets, activeIdx) { mutableStateOf("A1") }
    var selectedRowCol by remember(sheets, activeIdx) { mutableStateOf(0 to 0) }
    var formulaDraft by remember(sheets, activeIdx) { mutableStateOf("") }
    var liveEvalOutput by remember(sheets, activeIdx) { mutableStateOf<String?>(null) }

    val sheet = sheets.getOrElse(activeIdx) { sheets.first() }
    val q = query.trim().lowercase(Locale.ROOT)
    val headerRow = if (headerRowOn && sheet.rows.isNotEmpty()) sheet.rows.first() else null
    val dataRows = if (headerRowOn && sheet.rows.isNotEmpty()) sheet.rows.drop(1) else sheet.rows
    val filteredRows = remember(sheet, q, headerRowOn) {
        dataRows.mapIndexed { idx, row ->
            val rawRowIdx = (if (headerRowOn && sheet.rows.isNotEmpty()) 1 else 0) + idx
            rawRowIdx to row
        }.let { list ->
            if (q.isEmpty()) list
            else list.filter { (rawR, r) ->
                r.any { it.lowercase(Locale.ROOT).contains(q) } ||
                    r.indices.any { cIdx ->
                        sheet.formulas["$rawR,$cIdx"]?.lowercase(Locale.ROOT)?.contains(q) == true
                    }
            }
        }
    }
    val cols = maxOf(sheet.totalCols, headerRow?.size ?: 0, 1).coerceAtMost(80)

    val stats = remember(sheet, headerRowOn, selectedRowCol) {
        var col = selectedRowCol.second
        fun numsInCol(c: Int): List<Double> = dataRows.mapNotNull { r ->
            r.getOrNull(c)?.trim()?.replace(",", "")?.removePrefix("$")?.toDoubleOrNull()
        }
        var nums = numsInCol(col)
        if (nums.isEmpty()) {
            for (c in 0 until cols) {
                val probe = numsInCol(c)
                if (probe.isNotEmpty()) { col = c; nums = probe; break }
            }
        }
        val nonEmpty = dataRows.count { !it.getOrNull(col).isNullOrBlank() }
        val sum = nums.sum()
        val avg = if (nums.isNotEmpty()) sum / nums.size else 0.0
        val min = nums.minOrNull() ?: 0.0
        val max = nums.maxOrNull() ?: 0.0
        fun fmt(d: Double): String = if (kotlin.math.abs(d % 1.0) < 1e-6) String.format(Locale.US, "%.0f", d)
        else String.format(Locale.US, "%.2f", d)
        Triple(excelCol(col), nonEmpty, listOf(fmt(sum), fmt(avg), fmt(min), fmt(max)) to nums.isNotEmpty())
    }

    val evalScope = rememberCoroutineScope()
    val runEval: (String) -> Unit = { expr ->
        val trimmed = expr.trim()
        if (trimmed.isNotEmpty()) {
            val capturedActive = activeIdx
            val capturedOrigin = selectedRowCol
            evalScope.launch {
                val res = withContext(Dispatchers.IO) {
                    ExcelFormulaEngine.evaluate(
                        rawFormula = trimmed,
                        sheets = sheets,
                        activeSheet = capturedActive,
                        originRow = capturedOrigin.first,
                        originCol = capturedOrigin.second,
                    )
                }
                liveEvalOutput = res.fold(
                    onSuccess = { "= $it" },
                    onFailure = { it.message ?: "#ERROR!" },
                )
            }
        }
    }

    Column(modifier = Modifier.fillMaxSize()) {
        LazyRow(
            contentPadding = PaddingValues(horizontal = 12.dp, vertical = 6.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            itemsIndexed(sheets) { idx, s ->
                FilterChip(
                    selected = idx == activeIdx,
                    onClick = { activeIdx = idx },
                    label = { Text("${s.name} (${s.totalRows})") },
                )
            }
            item {
                FilterChip(
                    selected = headerRowOn,
                    onClick = { headerRowOn = !headerRowOn },
                    label = { Text("Headers") },
                )
            }
            item {
                FilterChip(
                    selected = showFormulas,
                    onClick = { showFormulas = !showFormulas },
                    label = { Text("Show fx") },
                )
            }
            item {
                FilterChip(
                    selected = showFxCatalog,
                    onClick = { showFxCatalog = !showFxCatalog },
                    label = { Text("fx Functions (${ExcelFormulaEngine.functionCatalog.size})") },
                )
            }
        }

        // Interactive Name Box + Live fx Formula Evaluator Bar
        Surface(color = theme.card, modifier = Modifier.fillMaxWidth()) {
            Row(
                modifier = Modifier.fillMaxWidth().padding(horizontal = 10.dp, vertical = 6.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                BrexBadge(selectedRef)
                Text("fx", fontWeight = FontWeight.SemiBold, fontSize = 13.sp, color = MaterialTheme.colorScheme.primary)
                OutlinedTextField(
                    value = formulaDraft,
                    onValueChange = { formulaDraft = it },
                    placeholder = { Text("=SUM(B2:B4)", fontSize = 12.sp) },
                    singleLine = true,
                    modifier = Modifier.weight(1f),
                )
                TextButton(
                    enabled = formulaDraft.isNotBlank(),
                    onClick = { runEval(formulaDraft) },
                ) {
                    Text("Eval", fontWeight = FontWeight.SemiBold)
                }
            }
        }
        if (liveEvalOutput != null) {
            Surface(color = MaterialTheme.colorScheme.primary.copy(alpha = 0.12f), modifier = Modifier.fillMaxWidth()) {
                Text(
                    text = liveEvalOutput!!,
                    fontSize = 12.5.sp,
                    fontWeight = FontWeight.SemiBold,
                    color = if (liveEvalOutput!!.startsWith("#")) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.primary,
                    modifier = Modifier.padding(horizontal = 12.dp, vertical = 4.dp),
                )
            }
        }
        HorizontalDivider(color = theme.ink.copy(alpha = 0.1f))

        if (showFxCatalog) {
            Column(
                modifier = Modifier.fillMaxWidth().padding(10.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                OutlinedTextField(
                    value = fxSearch,
                    onValueChange = { fxSearch = it },
                    placeholder = { Text("Search Excel functions (SUM, VLOOKUP, PMT...)") },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth(),
                )
                val fxMatches = remember(fxSearch) {
                    val fq = fxSearch.trim().lowercase(Locale.ROOT)
                    ExcelFormulaEngine.functionCatalog.filter {
                        fq.isEmpty() || it.name.lowercase(Locale.ROOT).contains(fq) || it.summary.lowercase(Locale.ROOT).contains(fq)
                    }
                }
                LazyColumn(
                    modifier = Modifier.fillMaxWidth().weight(1f, fill = false),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    if (sheet.formulas.isNotEmpty() && fxSearch.isBlank()) {
                        item {
                            BrexSurfaceCard(contentPadding = 10) {
                                Text("Workbook Formulas (${sheet.formulas.size})", fontWeight = FontWeight.SemiBold, fontSize = 13.sp)
                                sheet.formulas.entries.take(8).forEach { (k, f) ->
                                    val rc = k.split(',')
                                    val r = rc.getOrNull(0)?.toIntOrNull() ?: 0
                                    val c = rc.getOrNull(1)?.toIntOrNull() ?: 0
                                    Row(
                                        modifier = Modifier.fillMaxWidth().clickable {
                                            selectedRef = "${excelCol(c)}${r + 1}"
                                            selectedRowCol = r to c
                                            formulaDraft = f
                                            runEval(f)
                                            showFxCatalog = false
                                        }.padding(vertical = 4.dp),
                                        horizontalArrangement = Arrangement.SpaceBetween,
                                    ) {
                                        Text("${excelCol(c)}${r + 1}", fontWeight = FontWeight.Medium, fontSize = 12.sp)
                                        Text(f, fontSize = 12.sp, color = MaterialTheme.colorScheme.primary)
                                    }
                                }
                            }
                        }
                    }
                    items(fxMatches, key = { it.name }) { fn ->
                        BrexSurfaceCard(contentPadding = 10) {
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.SpaceBetween,
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Column(modifier = Modifier.weight(1f)) {
                                    Text(fn.name, fontWeight = FontWeight.SemiBold, fontSize = 13.sp)
                                    Text(fn.syntax, fontSize = 11.5.sp, color = MaterialTheme.colorScheme.primary)
                                    Text(fn.summary, fontSize = 11.5.sp, color = theme.ink.copy(alpha = 0.72f))
                                }
                                TextButton(onClick = {
                                    formulaDraft = fn.example
                                    runEval(fn.example)
                                    showFxCatalog = false
                                }) {
                                    Text("Try", fontWeight = FontWeight.SemiBold)
                                }
                            }
                        }
                    }
                }
            }
        } else {
            val hScroll = rememberScrollState()
            Column(modifier = Modifier.weight(1f).horizontalScroll(hScroll)) {
                Row(modifier = Modifier.background(theme.ink.copy(alpha = 0.08f))) {
                    Box(
                        modifier = Modifier.width(46.dp).padding(6.dp),
                        contentAlignment = Alignment.Center,
                    ) { Text("#", fontWeight = FontWeight.SemiBold, fontSize = 11.sp) }
                    for (c in 0 until cols) {
                        val colName = excelCol(c)
                        val hdr = headerRow?.getOrNull(c).orEmpty()
                        Column(
                            modifier = Modifier
                                .width(128.dp)
                                .border(0.5.dp, theme.ink.copy(alpha = 0.12f))
                                .padding(horizontal = 8.dp, vertical = 6.dp),
                        ) {
                            Text(colName, fontSize = 10.sp, color = theme.ink.copy(alpha = 0.55f), fontWeight = FontWeight.Medium)
                            if (hdr.isNotEmpty()) {
                                Text(hdr, fontSize = 12.sp, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis)
                            }
                        }
                    }
                }

                LazyColumn(modifier = Modifier.fillMaxSize()) {
                    itemsIndexed(filteredRows) { _, (rawRowIdx, row) ->
                        val rowNumber = rawRowIdx + 1
                        Row {
                            Box(
                                modifier = Modifier
                                    .width(46.dp)
                                    .border(0.5.dp, theme.ink.copy(alpha = 0.1f))
                                    .padding(vertical = 8.dp),
                                contentAlignment = Alignment.Center,
                            ) {
                                Text("$rowNumber", fontSize = 11.sp, color = theme.ink.copy(alpha = 0.6f))
                            }
                            for (c in 0 until cols) {
                                val cellVal = row.getOrNull(c).orEmpty()
                                val cellFormula = sheet.formulas["$rawRowIdx,$c"]
                                val displayed = if (showFormulas && cellFormula != null) cellFormula else cellVal
                                Box(
                                    modifier = Modifier
                                        .width(128.dp)
                                        .border(
                                            if (cellFormula != null) 1.dp else 0.5.dp,
                                            if (cellFormula != null) MaterialTheme.colorScheme.primary.copy(alpha = 0.45f) else theme.ink.copy(alpha = 0.1f),
                                        )
                                        .clickable {
                                            selectedRef = "${excelCol(c)}$rowNumber"
                                            selectedRowCol = rawRowIdx to c
                                            formulaDraft = cellFormula ?: cellVal
                                            liveEvalOutput = if (cellFormula != null) "= ${cellVal.ifBlank { "(empty)" }}" else null
                                        }
                                        .padding(horizontal = 8.dp, vertical = 8.dp),
                                ) {
                                    Text(
                                        text = displayed,
                                        fontSize = 12.5.sp,
                                        maxLines = 2,
                                        overflow = TextOverflow.Ellipsis,
                                        color = if (q.isNotEmpty() && displayed.lowercase(Locale.ROOT).contains(q)) {
                                            MaterialTheme.colorScheme.primary
                                        } else theme.ink,
                                    )
                                }
                            }
                        }
                    }
                }
            }

            // Bottom Numeric Column & Formula Quick-Stats Bar
            Surface(color = theme.card, modifier = Modifier.fillMaxWidth()) {
                LazyRow(
                    contentPadding = PaddingValues(horizontal = 10.dp, vertical = 6.dp),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    item { BrexStatTile("Col ${stats.first}", "${stats.second}") }
                    if (stats.third.second) {
                        item { BrexStatTile("Sum", stats.third.first[0]) }
                        item { BrexStatTile("Average", stats.third.first[1]) }
                        item { BrexStatTile("Min", stats.third.first[2]) }
                        item { BrexStatTile("Max", stats.third.first[3]) }
                    }
                    item { BrexStatTile("Formulas", "${sheet.formulas.size}") }
                }
            }
        }
    }
}

@Composable
private fun PresentationReaderView(doc: ParsedLocalDocument, query: String, theme: DocReadTheme, fontSizeSp: Int) {
    val q = query.trim().lowercase(Locale.ROOT)
    val slides = doc.slides.filter { s ->
        q.isEmpty() || s.title.lowercase(Locale.ROOT).contains(q) || s.body.any { it.lowercase(Locale.ROOT).contains(q) }
    }
    LazyColumn(
        contentPadding = PaddingValues(14.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
        modifier = Modifier.fillMaxSize(),
    ) {
        items(slides, key = { it.number }) { sl ->
            Surface(
                color = theme.card,
                contentColor = theme.ink,
                shape = RoundedCornerShape(16.dp),
                border = BorderStroke(1.dp, theme.ink.copy(alpha = 0.12f)),
                modifier = Modifier.fillMaxWidth(),
            ) {
                Column(modifier = Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text("SLIDE ${sl.number}", fontSize = 10.5.sp, fontWeight = FontWeight.Bold, color = MaterialTheme.colorScheme.primary)
                    Text(sl.title, fontSize = (fontSizeSp + 3).sp, fontWeight = FontWeight.Bold)
                    sl.body.forEach { bullet ->
                        Text("• $bullet", fontSize = fontSizeSp.sp, lineHeight = (fontSizeSp * 1.45f).sp)
                    }
                    if (!sl.notes.isNullOrBlank()) {
                        Surface(
                            color = theme.ink.copy(alpha = 0.06f),
                            shape = RoundedCornerShape(10.dp),
                            modifier = Modifier.fillMaxWidth(),
                        ) {
                            Text(
                                text = "Notes: ${sl.notes}",
                                fontSize = (fontSizeSp - 2).sp,
                                color = theme.ink.copy(alpha = 0.78f),
                                modifier = Modifier.padding(10.dp),
                            )
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun CodeReaderView(rawText: String, query: String, theme: DocReadTheme, fontSizeSp: Int) {
    val q = query.trim().lowercase(Locale.ROOT)
    val lines = remember(rawText, q) {
        val all = rawText.lines().mapIndexed { idx, s -> (idx + 1) to s }
        if (q.isEmpty()) all else all.filter { it.second.lowercase(Locale.ROOT).contains(q) }
    }
    LazyColumn(
        contentPadding = PaddingValues(12.dp),
        modifier = Modifier.fillMaxSize(),
    ) {
        items(lines, key = { it.first }) { (num, text) ->
            Row(modifier = Modifier.fillMaxWidth().padding(vertical = 2.dp)) {
                Text(
                    text = num.toString().padStart(4),
                    fontFamily = FontFamily.Monospace,
                    fontSize = (fontSizeSp - 3).sp,
                    color = theme.ink.copy(alpha = 0.5f),
                    modifier = Modifier.width(42.dp),
                )
                Text(
                    text = text,
                    fontFamily = FontFamily.Monospace,
                    fontSize = (fontSizeSp - 2).sp,
                    color = theme.ink,
                )
            }
        }
    }
}

@Composable
private fun ProseBlocksReaderView(doc: ParsedLocalDocument, query: String, theme: DocReadTheme, fontSizeSp: Int) {
    val q = query.trim().lowercase(Locale.ROOT)
    val blocks = doc.blocks.ifEmpty {
        listOf(DocBlock("p", text = doc.rawText.ifBlank { "No readable text found in this document." }))
    }.filter { b ->
        q.isEmpty() ||
            b.text.lowercase(Locale.ROOT).contains(q) ||
            b.items.any { it.lowercase(Locale.ROOT).contains(q) } ||
            b.rows.any { row -> row.any { it.lowercase(Locale.ROOT).contains(q) } }
    }

    LazyColumn(
        contentPadding = PaddingValues(16.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
        modifier = Modifier.fillMaxSize(),
    ) {
        itemsIndexed(blocks) { _, block ->
            when (block.kind) {
                "h1" -> Text(block.text, fontSize = (fontSizeSp + 7).sp, fontWeight = FontWeight.SemiBold, lineHeight = ((fontSizeSp + 7) * 1.28f).sp)
                "h2" -> Text(block.text, fontSize = (fontSizeSp + 4).sp, fontWeight = FontWeight.Bold, modifier = Modifier.padding(top = 6.dp))
                "h3" -> Text(block.text, fontSize = (fontSizeSp + 2).sp, fontWeight = FontWeight.SemiBold, modifier = Modifier.padding(top = 4.dp))
                "list" -> Column(verticalArrangement = Arrangement.spacedBy(5.dp)) {
                    block.items.forEach { item ->
                        Text("• $item", fontSize = fontSizeSp.sp, lineHeight = (fontSizeSp * 1.55f).sp)
                    }
                }
                "table" -> {
                    Surface(
                        color = theme.card,
                        shape = RoundedCornerShape(10.dp),
                        border = BorderStroke(1.dp, theme.ink.copy(alpha = 0.14f)),
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Column(modifier = Modifier.horizontalScroll(rememberScrollState()).padding(8.dp)) {
                            block.rows.forEachIndexed { rIdx, row ->
                                Row {
                                    row.forEach { cell ->
                                        Text(
                                            text = cell,
                                            fontWeight = if (rIdx == 0) FontWeight.Bold else FontWeight.Normal,
                                            fontSize = (fontSizeSp - 1).sp,
                                            modifier = Modifier
                                                .width(120.dp)
                                                .border(0.5.dp, theme.ink.copy(alpha = 0.12f))
                                                .padding(6.dp),
                                        )
                                    }
                                }
                            }
                        }
                    }
                }
                else -> Text(block.text, fontSize = fontSizeSp.sp, lineHeight = (fontSizeSp * 1.62f).sp)
            }
        }
    }
}

private fun excelCol(idx: Int): String {
    var n = idx
    var s = ""
    do {
        s = ('A' + (n % 26)) + s
        n = n / 26 - 1
    } while (n >= 0)
    return s
}

private fun formatSizeKb(bytes: Long): String {
    if (bytes < 1024) return "$bytes B"
    if (bytes < 1024 * 1024) return "${bytes / 1024} KB"
    return "${"%.1f".format(bytes / (1024.0 * 1024.0))} MB"
}

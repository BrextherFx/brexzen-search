package com.brexther.brexsearch

import com.brexther.brexsearch.core.AiAssistantEngine
import com.brexther.brexsearch.core.ApkAssetChoice
import com.brexther.brexsearch.core.AppUpdateManager
import com.brexther.brexsearch.core.AutotypeEngine
import com.brexther.brexsearch.core.ClickTrackerStripper
import com.brexther.brexsearch.core.OkLabColor
import com.brexther.brexsearch.core.ShieldEngine
import com.brexther.brexsearch.core.SuggestionKind
import com.brexther.brexsearch.core.UrlClassifier
import com.brexther.brexsearch.model.BookmarkItem
import com.brexther.brexsearch.model.HistoryEntry
import com.brexther.brexsearch.model.SearchEngine
import com.brexther.brexsearch.model.ShieldLevel
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class BrexCoreTests {

    @Test
    fun shieldBlocksThirdPartyAdsTrackersAndYoutubeAdBreak() {
        assertNotNull(
            ShieldEngine.evaluateRequest(
                requestUrl = "https://pagead2.googlesyndication.com/pagead/js/adsbygoogle.js",
                documentHost = "news.example.com",
                level = ShieldLevel.STANDARD,
                whitelistedHosts = emptyList(),
                customBlockedDomains = emptyList(),
            )
        )
        assertNotNull(
            ShieldEngine.evaluateRequest(
                requestUrl = "https://www.youtube.com/youtubei/v1/player/ad_break?key=123",
                documentHost = "www.youtube.com",
                level = ShieldLevel.STANDARD,
                whitelistedHosts = emptyList(),
                customBlockedDomains = emptyList(),
            )
        )
        assertNull(
            ShieldEngine.evaluateRequest(
                requestUrl = "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
                documentHost = "www.youtube.com",
                level = ShieldLevel.STRICT,
                whitelistedHosts = emptyList(),
                customBlockedDomains = emptyList(),
            )
        )
    }

    @Test
    fun shieldRespectsWhitelistCustomRulesAndStrictSocialBlocking() {
        assertNull(
            ShieldEngine.evaluateRequest(
                requestUrl = "https://doubleclick.net/pixel.gif",
                documentHost = "trusted.org",
                level = ShieldLevel.STRICT,
                whitelistedHosts = listOf("trusted.org"),
                customBlockedDomains = emptyList(),
            )
        )
        assertNotNull(
            ShieldEngine.evaluateRequest(
                requestUrl = "https://connect.facebook.net/en_US/fbevents.js",
                documentHost = "shop.com",
                level = ShieldLevel.STRICT,
                whitelistedHosts = emptyList(),
                customBlockedDomains = emptyList(),
            )
        )
        val customVerdict = ShieldEngine.evaluateRequest(
            requestUrl = "https://telemetry.mycustomhost.io/collect",
            documentHost = "app.com",
            level = ShieldLevel.STANDARD,
            whitelistedHosts = emptyList(),
            customBlockedDomains = listOf("mycustomhost.io"),
        )
        assertEquals("Custom Rule", customVerdict?.category)
    }

    @Test
    fun clickTrackerStripperRemovesAdParamsPreservingUtm() {
        val cleaned = ClickTrackerStripper.strip(
            "https://example.com/post?fbclid=IwAR123&gclid=abc&utm_source=newsletter&id=42"
        )
        assertEquals("https://example.com/post?utm_source=newsletter&id=42", cleaned)
    }

    @Test
    fun urlClassifierUpgradesHttpsAndRoutesCodeNamesToSearch() {
        assertEquals("https://example.com/path", UrlClassifier.tryNormalizeNavigableUrl("http://example.com/path", true))
        assertEquals("http://localhost:3000/api", UrlClassifier.tryNormalizeNavigableUrl("localhost:3000/api", true))
        assertNull(UrlClassifier.tryNormalizeNavigableUrl("next.js", true))
        assertNull(UrlClassifier.tryNormalizeNavigableUrl("main.rs", true))
        val target = UrlClassifier.resolveNavigationTarget(
            rawInput = "next.js",
            engine = SearchEngine.GOOGLE,
            customTemplate = null,
            httpsFirst = true,
            stripTrackers = true,
        )
        assertTrue(target.startsWith("https://www.google.com/search?q=next.js"))
    }

    @Test
    fun okLabColorRoundtripAndAdaptiveWash() {
        val lab = OkLabColor.fromSrgb(58, 136, 196)
        val rgb = OkLabColor.toSrgb(lab)
        assertTrue(kotlin.math.abs(rgb.first - 58) <= 2)
        assertTrue(kotlin.math.abs(rgb.second - 136) <= 2)
        assertTrue(kotlin.math.abs(rgb.third - 196) <= 2)
        val subtle = OkLabColor.resolveAdaptiveWash("#3A88C4", 1, darkTheme = true)
        val vivid = OkLabColor.resolveAdaptiveWash("#3A88C4", 11, darkTheme = true)
        assertFalse(subtle.topArgb == vivid.topArgb)
    }

    @Test
    fun autotypeEngineSlashCommandsAndInlineCompletion() {
        val cmds = AutotypeEngine.buildLocalSuggestions("/sh", emptyList(), emptyList(), SearchEngine.GOOGLE)
        assertTrue(cmds.any { it.kind == SuggestionKind.COMMAND && it.actionTarget == "/shield" })

        val hint = AutotypeEngine.computeInlineHint(
            "git",
            listOf(BookmarkItem("1", "GitHub", "https://github.com")),
            listOf(HistoryEntry("h1", "Kotlin", "https://kotlinlang.org", "kotlinlang.org")),
        )
        assertEquals("hub.com", hint?.first)
    }

    @Test
    fun localAiAnalyzerExtractsReadableTakeaways() {
        val result = AiAssistantEngine.analyzeLocally(
            prompt = "Summarize",
            pageTitle = "Android Architecture",
            pageUrl = "https://developer.android.com/guide",
            extractedBody = "Modern Android apps separate UI state cleanly with ViewModels and Compose. Hardware backed Android Keystore encrypts user secrets with AES-256-GCM.",
        )
        assertFalse(result.isError)
        assertTrue(result.content.contains("words extracted"))
    }

    @Test
    fun appUpdateManagerVersionComparisonAssetAndChecksumSelection() {
        assertEquals(listOf(1, 0, 41), AppUpdateManager.parseVersionParts("v1.0.41-debug"))
        assertTrue(AppUpdateManager.isNewerVersion("v1.0.41", "1.0.40"))
        assertTrue(AppUpdateManager.isNewerVersion("1.0.10", "1.0.9"))
        assertFalse(AppUpdateManager.isNewerVersion("v1.0.41", "1.0.41-debug"))
        assertFalse(AppUpdateManager.isNewerVersion("1.0.40", "1.0.41"))

        val candidates = listOf(
            ApkAssetChoice("BrexSearchSetup-1.0.41-win-x64.exe", "https://example.com/win.exe", 1000L),
            ApkAssetChoice("BrexSearch-Android-1.0.41-debug.apk", "https://example.com/debug.apk", 2000L),
            ApkAssetChoice("BrexSearch-Android-1.0.41.apk", "https://example.com/release.apk", 3000L),
        )
        val releaseChoice = AppUpdateManager.selectAndroidApkAsset(candidates, preferDebug = false)
        assertEquals("BrexSearch-Android-1.0.41.apk", releaseChoice?.name)
        val debugChoice = AppUpdateManager.selectAndroidApkAsset(candidates, preferDebug = true)
        assertEquals("BrexSearch-Android-1.0.41-debug.apk", debugChoice?.name)

        val sha = "a".repeat(64)
        val parsedSha = AppUpdateManager.parseChecksumForFile(
            "deadbeef  other.zip\n$sha  BrexSearch-Android-1.0.41.apk\n",
            "BrexSearch-Android-1.0.41.apk",
        )
        assertEquals(sha, parsedSha)

        assertTrue(AppUpdateManager.isTrustedDownloadUrl("https://github.com/BrextherFx/brexzen-search/releases/download/v1.0.43/BrexzenSearch-Android-1.0.43.apk"))
        assertTrue(AppUpdateManager.isTrustedDownloadUrl("https://release-assets.githubusercontent.com/app.apk"))
        assertFalse(AppUpdateManager.isTrustedDownloadUrl("http://github.com/BrextherFx/brexzen-search/app.apk"))
        assertFalse(AppUpdateManager.isTrustedDownloadUrl("https://evil.example/fake.apk"))
    }

    @Test
    fun documentEngineParsesWordExcelPowerPointCsvRtfAndPdfText() {
        fun zipBytes(vararg entries: Pair<String, String>): ByteArray {
            val baos = java.io.ByteArrayOutputStream()
            java.util.zip.ZipOutputStream(baos).use { zos ->
                entries.forEach { (name, xml) ->
                    zos.putNextEntry(java.util.zip.ZipEntry(name))
                    zos.write(xml.toByteArray(Charsets.UTF_8))
                    zos.closeEntry()
                }
            }
            return baos.toByteArray()
        }

        // DOCX
        val docxBytes = zipBytes(
            "word/document.xml" to """<?xml version="1.0" encoding="UTF-8"?>
                <w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
                  <w:body>
                    <w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:t>Project Brief</w:t></w:r></w:p>
                    <w:p><w:r><w:t>Offline Word support on Android.</w:t></w:r></w:p>
                  </w:body>
                </w:document>""",
        )
        val docx = com.brexther.brexsearch.core.DocumentEngine.parseBytes("brief.docx", docxBytes)
        assertEquals(com.brexther.brexsearch.core.DocumentKind.WORD, docx.kind)
        assertEquals("Project Brief", docx.title)
        assertTrue(docx.rawText.contains("Offline Word support on Android."))

        // XLSX
        val xlsxBytes = zipBytes(
            "xl/workbook.xml" to """<?xml version="1.0"?><workbook><sheets><sheet name="Sales" r:id="rId1"/></sheets></workbook>""",
            "xl/_rels/workbook.xml.rels" to """<?xml version="1.0"?><Relationships><Relationship Id="rId1" Target="worksheets/sheet1.xml"/></Relationships>""",
            "xl/sharedStrings.xml" to """<?xml version="1.0"?><sst><si><t>Region</t></si><si><t>North</t></si></sst>""",
            "xl/worksheets/sheet1.xml" to """<?xml version="1.0"?><worksheet><sheetData><row><c r="A1" t="s"><v>0</v></c><c r="B1"><v>420</v></c></row><row><c r="A2" t="s"><v>1</v></c><c r="B2"><v>990</v></c></row></sheetData></worksheet>""",
        )
        val xlsx = com.brexther.brexsearch.core.DocumentEngine.parseBytes("sales.xlsx", xlsxBytes)
        assertEquals(com.brexther.brexsearch.core.DocumentKind.SPREADSHEET, xlsx.kind)
        assertEquals("Sales", xlsx.sheets.first().name)
        assertEquals(listOf("Region", "420"), xlsx.sheets.first().rows[0])

        // PPTX
        val pptxBytes = zipBytes(
            "ppt/slides/slide1.xml" to """<?xml version="1.0"?><p:sld><p:cSld><p:spTree><p:sp><p:txBody><a:p><a:r><a:t>Pitch Deck</a:t></a:r></a:p><a:p><a:r><a:t>Key Growth Metric</a:t></a:r></a:p></p:txBody></p:sp></p:spTree></p:cSld></p:sld>""",
        )
        val pptx = com.brexther.brexsearch.core.DocumentEngine.parseBytes("deck.pptx", pptxBytes)
        assertEquals(com.brexther.brexsearch.core.DocumentKind.PRESENTATION, pptx.kind)
        assertEquals("Pitch Deck", pptx.slides.first().title)

        // CSV & RTF & PDF
        val csv = com.brexther.brexsearch.core.DocumentEngine.parseBytes("data.csv", "ColA,ColB\n\"one,two\",42".toByteArray())
        assertEquals("one,two", csv.sheets.first().rows[1][0])

        val rtf = com.brexther.brexsearch.core.DocumentEngine.parseBytes("memo.rtf", "{\\rtf1 Hello \\par World}".toByteArray())
        assertTrue(rtf.rawText.contains("Hello") && rtf.rawText.contains("World"))

        val pdf = com.brexther.brexsearch.core.DocumentEngine.parseBytes("contract.pdf", "BT /F1 12 Tf (Android PDF Text) Tj ET".toByteArray())
        assertTrue(pdf.rawText.contains("Android PDF Text"))
    }

    @Test
    fun excelFormulaEngineEvaluatesUncachedCellsAndAllFunctionFamilies() {
        fun zipBytes(vararg entries: Pair<String, String>): ByteArray {
            val baos = java.io.ByteArrayOutputStream()
            java.util.zip.ZipOutputStream(baos).use { zos ->
                entries.forEach { (name, xml) ->
                    zos.putNextEntry(java.util.zip.ZipEntry(name))
                    zos.write(xml.toByteArray(Charsets.UTF_8))
                    zos.closeEntry()
                }
            }
            return baos.toByteArray()
        }

        val xlsxBytes = zipBytes(
            "xl/workbook.xml" to """<?xml version="1.0"?><workbook><sheets><sheet name="Revenue" r:id="rId1"/><sheet name="Summary" r:id="rId2"/></sheets></workbook>""",
            "xl/_rels/workbook.xml.rels" to """<?xml version="1.0"?><Relationships><Relationship Id="rId1" Target="worksheets/sheet1.xml"/><Relationship Id="rId2" Target="worksheets/sheet2.xml"/></Relationships>""",
            "xl/worksheets/sheet1.xml" to """<?xml version="1.0"?><worksheet><sheetData><row r="1"><c r="A1" t="inlineStr"><is><t>Month</t></is></c><c r="B1" t="inlineStr"><is><t>Amount</t></is></c></row><row r="2"><c r="A2" t="inlineStr"><is><t>Jan</t></is></c><c r="B2"><v>100</v></c></row><row r="3"><c r="A3" t="inlineStr"><is><t>Feb</t></is></c><c r="B3"><v>150</v></c></row><row r="4"><c r="A4" t="inlineStr"><is><t>Mar</t></is></c><c r="B4"><v>200</v></c></row><row r="5"><c r="A5" t="inlineStr"><is><t>Total</t></is></c><c r="B5"><f>SUM(B2:B4)</f></c><c r="C5"><f>AVERAGE(B2:B4)</f></c><c r="D5"><f>IF(B5>300,"Target Met","Below")</f></c></row></sheetData></worksheet>""",
            "xl/worksheets/sheet2.xml" to """<?xml version="1.0"?><worksheet><sheetData><row r="1"><c r="A1" t="inlineStr"><is><t>Label</t></is></c><c r="B1" t="inlineStr"><is><t>Projected</t></is></c></row><row r="2"><c r="A2" t="inlineStr"><is><t>Next</t></is></c><c r="B2"><f>Revenue!B5*1.1</f></c></row></sheetData></worksheet>""",
        )

        val doc = com.brexther.brexsearch.core.DocumentEngine.parseBytes("model.xlsx", xlsxBytes)
        val rev = doc.sheets[0]
        assertEquals("=SUM(B2:B4)", rev.formulas["4,1"])
        assertEquals("450", rev.rows[4][1])
        assertEquals("150", rev.rows[4][2])
        assertEquals("Target Met", rev.rows[4][3])
        assertEquals("495", doc.sheets[1].rows[1][1])

        assertEquals("350", com.brexther.brexsearch.core.ExcelFormulaEngine.evaluate("=SUMIF(B2:B4,\">120\")", doc.sheets, 0).getOrThrow())
        assertEquals("2", com.brexther.brexsearch.core.ExcelFormulaEngine.evaluate("=COUNTIF(B2:B4,\">=150\")", doc.sheets, 0).getOrThrow())
        assertEquals("150", com.brexther.brexsearch.core.ExcelFormulaEngine.evaluate("=VLOOKUP(\"Feb\",A2:B4,2,FALSE)", doc.sheets, 0).getOrThrow())
        assertEquals("200", com.brexther.brexsearch.core.ExcelFormulaEngine.evaluate("=INDEX(B2:B4,MATCH(\"Mar\",A2:A4,0))", doc.sheets, 0).getOrThrow())
        assertEquals("Safe", com.brexther.brexsearch.core.ExcelFormulaEngine.evaluate("=IFERROR(1/0,\"Safe\")", doc.sheets, 0).getOrThrow())
        assertEquals("Safe", com.brexther.brexsearch.core.ExcelFormulaEngine.evaluate("=IFERROR(1/0+1,\"Safe\")", doc.sheets, 0).getOrThrow())
        assertEquals("Safe", com.brexther.brexsearch.core.ExcelFormulaEngine.evaluate("=IFERROR(MissingSheet!A1+1,\"Safe\")", doc.sheets, 0).getOrThrow())
        assertEquals("1", com.brexther.brexsearch.core.ExcelFormulaEngine.evaluate("=COUNTIF(A2:A4,\"J*\")", doc.sheets, 0).getOrThrow())
        assertEquals("TRUE", com.brexther.brexsearch.core.ExcelFormulaEngine.evaluate("=AND(1<2,5>3)", doc.sheets, 0).getOrThrow())
        assertEquals("900", com.brexther.brexsearch.core.ExcelFormulaEngine.evaluate("=SUM(B2:B1048576)", doc.sheets, 0).getOrThrow())
        assertEquals("103.28", com.brexther.brexsearch.core.ExcelFormulaEngine.evaluate("=ROUND(PMT(0.06/12,12,-1200),2)", doc.sheets, 0).getOrThrow())
        assertEquals("Jan-Feb-Mar", com.brexther.brexsearch.core.ExcelFormulaEngine.evaluate("=TEXTJOIN(\"-\",TRUE,A2:A4)", doc.sheets, 0).getOrThrow())
        assertTrue(com.brexther.brexsearch.core.ExcelFormulaEngine.functionCatalog.size >= 75)

        // DOCX multi-paragraph table cell spacing & XLSX phonetic <rPh> / relative path checks
        val docxBytes = zipBytes(
            "word/document.xml" to """<?xml version="1.0"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:tbl><w:tr><w:tc><w:p><w:r><w:t>Hello</w:t></w:r></w:p><w:p><w:r><w:t>World</w:t></w:r></w:p></w:tc></w:tr></w:tbl></w:body></w:document>""",
        )
        val docx = com.brexther.brexsearch.core.DocumentEngine.parseBytes("tbl.docx", docxBytes)
        assertTrue(docx.rawText.contains("Hello World"))

        val relXlsx = zipBytes(
            "xl/workbook.xml" to """<?xml version="1.0"?><workbook><sheets><sheet name="Main" r:id="rId1"/></sheets></workbook>""",
            "xl/_rels/workbook.xml.rels" to """<?xml version="1.0"?><Relationships><Relationship Id="rId1" Target="./worksheets/sheet1.xml"/></Relationships>""",
            "xl/sharedStrings.xml" to """<?xml version="1.0"?><sst><si><t>Tokyo</t><rPh><t>トウキョウ</t></rPh></si></sst>""",
            "xl/worksheets/sheet1.xml" to """<?xml version="1.0"?><worksheet><sheetData><row r="1"><c r="A1" t="s"><v>0</v></c></row></sheetData></worksheet>""",
        )
        val relDoc = com.brexther.brexsearch.core.DocumentEngine.parseBytes("rel.xlsx", relXlsx)
        assertEquals("Tokyo", relDoc.sheets[0].rows[0][0])
    }

    @Test
    fun securityQuestionsZeroKnowledgeRoundtripAndEndpointFallback() {
        val kdf = com.brexther.brexsearch.core.KdfParams(memoryKib = 4096, iterations = 1, parallelism = 1)
        val (env, dek, _) = com.brexther.brexsearch.core.CloudSyncEngine.initializeEnvelope("MasterPass!1234", kdf)
        val questions = listOf("What city did you grow up in?", "What was your first pet's name?")
        val answers = listOf("Chicago", "Fluffy")
        val bundle = com.brexther.brexsearch.core.CloudSyncEngine.buildSecurityQuestionsBundle(
            dek = dek,
            keyId = env.keyId,
            questions = questions,
            answers = answers,
            kdf = kdf,
        )
        assertTrue(bundle.qaVerifyHashB64.isNotBlank())
        assertFalse(bundle.qaWrappedDekB64.contains("Fluffy"))

        val mixedCase = listOf("  chicago ", "  fluffy  ")
        val salt = java.util.Base64.getDecoder().decode(bundle.qaSaltB64)
        val (_, verifyCheck) = com.brexther.brexsearch.core.CloudSyncEngine.deriveQaKeys(mixedCase, salt, bundle.kdf)
        assertEquals(bundle.qaVerifyHashB64, verifyCheck)

        val recoveredDek = com.brexther.brexsearch.core.CloudSyncEngine.unwrapDekWithSecQa(bundle.qaWrappedDekB64, bundle.qaSaltB64, bundle.kdf, mixedCase)
        assertTrue(dek.contentEquals(recoveredDek))

        val ep = com.brexther.brexsearch.core.CloudSyncEngine.resolveEndpoint("")
        assertTrue(ep.startsWith("https://"))
    }
}

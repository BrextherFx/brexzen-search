package com.brexther.brexsearch.core

import java.util.Calendar
import java.util.Locale
import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.cos
import kotlin.math.exp
import kotlin.math.floor
import kotlin.math.ln
import kotlin.math.log10
import kotlin.math.pow
import kotlin.math.round
import kotlin.math.sin
import kotlin.math.sqrt
import kotlin.math.tan

data class ExcelFunctionDoc(
    val name: String,
    val category: String,
    val syntax: String,
    val summary: String,
    val example: String,
)

object ExcelFormulaEngine {

    val functionCatalog: List<ExcelFunctionDoc> = listOf(
        ExcelFunctionDoc("SUM", "Math & Trig", "SUM(n1, [n2], ...)", "Adds numbers or cell ranges.", "=SUM(B2:B4)"),
        ExcelFunctionDoc("SUMIF", "Math & Trig", "SUMIF(range, criteria, [sum_range])", "Sums cells meeting a criterion.", "=SUMIF(B2:B4,\">120\")"),
        ExcelFunctionDoc("SUMIFS", "Math & Trig", "SUMIFS(sum_range, range1, crit1, ...)", "Sums cells matching multiple conditions.", "=SUMIFS(B2:B4,A2:A4,\"Jan\")"),
        ExcelFunctionDoc("SUMPRODUCT", "Math & Trig", "SUMPRODUCT(range1, range2)", "Sums element-wise products.", "=SUMPRODUCT(B2:B4,C2:C4)"),
        ExcelFunctionDoc("ROUND", "Math & Trig", "ROUND(number, digits)", "Rounds a number to fixed decimal places.", "=ROUND(3.14159,2)"),
        ExcelFunctionDoc("ROUNDUP", "Math & Trig", "ROUNDUP(number, digits)", "Rounds away from zero.", "=ROUNDUP(3.12,1)"),
        ExcelFunctionDoc("ROUNDDOWN", "Math & Trig", "ROUNDDOWN(number, digits)", "Rounds toward zero.", "=ROUNDDOWN(3.98,1)"),
        ExcelFunctionDoc("ABS", "Math & Trig", "ABS(number)", "Returns absolute value.", "=ABS(-42)"),
        ExcelFunctionDoc("INT", "Math & Trig", "INT(number)", "Rounds down to nearest integer.", "=INT(7.9)"),
        ExcelFunctionDoc("MOD", "Math & Trig", "MOD(number, divisor)", "Returns division remainder.", "=MOD(17,5)"),
        ExcelFunctionDoc("POWER", "Math & Trig", "POWER(base, exponent)", "Raises base to power.", "=POWER(2,10)"),
        ExcelFunctionDoc("SQRT", "Math & Trig", "SQRT(number)", "Returns positive square root.", "=SQRT(144)"),
        ExcelFunctionDoc("PRODUCT", "Math & Trig", "PRODUCT(n1, [n2], ...)", "Multiplies all arguments.", "=PRODUCT(2,3,4)"),
        ExcelFunctionDoc("QUOTIENT", "Math & Trig", "QUOTIENT(numerator, denominator)", "Integer portion of division.", "=QUOTIENT(19,4)"),
        ExcelFunctionDoc("PI", "Math & Trig", "PI()", "Returns pi constant.", "=ROUND(PI(),4)"),
        ExcelFunctionDoc("EXP", "Math & Trig", "EXP(number)", "Returns e raised to power.", "=ROUND(EXP(1),4)"),
        ExcelFunctionDoc("LN", "Math & Trig", "LN(number)", "Returns natural logarithm.", "=ROUND(LN(10),4)"),
        ExcelFunctionDoc("LOG", "Math & Trig", "LOG(number, [base])", "Logarithm to optional base.", "=LOG(64,2)"),
        ExcelFunctionDoc("LOG10", "Math & Trig", "LOG10(number)", "Base-10 logarithm.", "=LOG10(1000)"),
        ExcelFunctionDoc("SIGN", "Math & Trig", "SIGN(number)", "Returns -1, 0, or 1.", "=SIGN(-8)"),
        ExcelFunctionDoc("TRUNC", "Math & Trig", "TRUNC(number, [digits])", "Truncates fractional digits.", "=TRUNC(9.876,2)"),
        ExcelFunctionDoc("CEILING", "Math & Trig", "CEILING(number, sig)", "Rounds up to multiple of sig.", "=CEILING(23,5)"),
        ExcelFunctionDoc("FLOOR", "Math & Trig", "FLOOR(number, sig)", "Rounds down to multiple of sig.", "=FLOOR(23,5)"),
        ExcelFunctionDoc("FACT", "Math & Trig", "FACT(n)", "Returns factorial n!.", "=FACT(5)"),
        ExcelFunctionDoc("SIN", "Math & Trig", "SIN(radians)", "Sine of an angle in radians.", "=ROUND(SIN(PI()/2),4)"),
        ExcelFunctionDoc("COS", "Math & Trig", "COS(radians)", "Cosine of an angle in radians.", "=ROUND(COS(0),4)"),
        ExcelFunctionDoc("TAN", "Math & Trig", "TAN(radians)", "Tangent of an angle in radians.", "=ROUND(TAN(0),4)"),

        ExcelFunctionDoc("AVERAGE", "Statistical", "AVERAGE(n1, [n2], ...)", "Arithmetic mean of numeric values.", "=AVERAGE(B2:B4)"),
        ExcelFunctionDoc("AVERAGEIF", "Statistical", "AVERAGEIF(range, criteria, [avg_range])", "Average of matching cells.", "=AVERAGEIF(B2:B4,\">100\")"),
        ExcelFunctionDoc("AVERAGEIFS", "Statistical", "AVERAGEIFS(avg_range, r1, c1, ...)", "Average matching multiple criteria.", "=AVERAGEIFS(B2:B4,B2:B4,\">100\")"),
        ExcelFunctionDoc("COUNT", "Statistical", "COUNT(v1, [v2], ...)", "Counts numeric cells.", "=COUNT(B2:B4)"),
        ExcelFunctionDoc("COUNTA", "Statistical", "COUNTA(v1, [v2], ...)", "Counts non-empty cells.", "=COUNTA(A2:A4)"),
        ExcelFunctionDoc("COUNTBLANK", "Statistical", "COUNTBLANK(range)", "Counts blank cells.", "=COUNTBLANK(A2:B4)"),
        ExcelFunctionDoc("COUNTIF", "Statistical", "COUNTIF(range, criteria)", "Counts cells matching criteria.", "=COUNTIF(B2:B4,\">=150\")"),
        ExcelFunctionDoc("MIN", "Statistical", "MIN(n1, [n2], ...)", "Minimum numeric value.", "=MIN(B2:B4)"),
        ExcelFunctionDoc("MAX", "Statistical", "MAX(n1, [n2], ...)", "Maximum numeric value.", "=MAX(B2:B4)"),
        ExcelFunctionDoc("MEDIAN", "Statistical", "MEDIAN(n1, [n2], ...)", "Median of values.", "=MEDIAN(B2:B4)"),
        ExcelFunctionDoc("STDEV", "Statistical", "STDEV(n1, [n2], ...)", "Sample standard deviation.", "=ROUND(STDEV(B2:B4),2)"),
        ExcelFunctionDoc("STDEV.S", "Statistical", "STDEV.S(n1, [n2], ...)", "Sample standard deviation.", "=ROUND(STDEV.S(B2:B4),2)"),
        ExcelFunctionDoc("VAR", "Statistical", "VAR(n1, [n2], ...)", "Sample variance.", "=VAR(B2:B4)"),
        ExcelFunctionDoc("VAR.S", "Statistical", "VAR.S(n1, [n2], ...)", "Sample variance.", "=VAR.S(B2:B4)"),
        ExcelFunctionDoc("LARGE", "Statistical", "LARGE(range, k)", "k-th largest number.", "=LARGE(B2:B4,2)"),
        ExcelFunctionDoc("SMALL", "Statistical", "SMALL(range, k)", "k-th smallest number.", "=SMALL(B2:B4,1)"),
        ExcelFunctionDoc("PERCENTILE", "Statistical", "PERCENTILE(range, k)", "k-th percentile (0..1).", "=PERCENTILE(B2:B4,0.5)"),

        ExcelFunctionDoc("IF", "Logical", "IF(cond, true_val, [false_val])", "Conditional branch.", "=IF(B2>=100,\"OK\",\"Low\")"),
        ExcelFunctionDoc("IFS", "Logical", "IFS(c1, v1, c2, v2, ...)", "First matching condition branch.", "=IFS(B2>200,\"High\",TRUE,\"Normal\")"),
        ExcelFunctionDoc("AND", "Logical", "AND(l1, [l2], ...)", "TRUE when every condition holds.", "=AND(1<2,5>3)"),
        ExcelFunctionDoc("OR", "Logical", "OR(l1, [l2], ...)", "TRUE when any condition holds.", "=OR(1>2,5>3)"),
        ExcelFunctionDoc("NOT", "Logical", "NOT(logical)", "Inverts boolean result.", "=NOT(FALSE)"),
        ExcelFunctionDoc("XOR", "Logical", "XOR(l1, l2, ...)", "TRUE when odd number of TRUE args.", "=XOR(TRUE,FALSE)"),
        ExcelFunctionDoc("IFERROR", "Logical", "IFERROR(value, fallback)", "Fallback when expression errors.", "=IFERROR(1/0,\"Safe\")"),
        ExcelFunctionDoc("IFNA", "Logical", "IFNA(value, fallback)", "Fallback only on #N/A.", "=IFNA(1/0,\"Fallback\")"),
        ExcelFunctionDoc("TRUE", "Logical", "TRUE()", "Returns logical TRUE.", "=TRUE()"),
        ExcelFunctionDoc("FALSE", "Logical", "FALSE()", "Returns logical FALSE.", "=FALSE()"),

        ExcelFunctionDoc("VLOOKUP", "Lookup & Ref", "VLOOKUP(key, table, col_idx, [approx])", "Vertical table lookup.", "=VLOOKUP(\"Feb\",A2:B4,2,FALSE)"),
        ExcelFunctionDoc("HLOOKUP", "Lookup & Ref", "HLOOKUP(key, table, row_idx, [approx])", "Horizontal top-row lookup.", "=HLOOKUP(\"Amount\",A1:B4,2,FALSE)"),
        ExcelFunctionDoc("XLOOKUP", "Lookup & Ref", "XLOOKUP(key, lookup_arr, return_arr, [not_found])", "Modern flexible lookup.", "=XLOOKUP(\"Mar\",A2:A4,B2:B4,\"Missing\")"),
        ExcelFunctionDoc("INDEX", "Lookup & Ref", "INDEX(range, row_num, [col_num])", "Cell at 1-based offset.", "=INDEX(B2:B4,2)"),
        ExcelFunctionDoc("MATCH", "Lookup & Ref", "MATCH(key, range, [match_type])", "1-based position in range.", "=MATCH(\"Feb\",A2:A4,0)"),
        ExcelFunctionDoc("CHOOSE", "Lookup & Ref", "CHOOSE(idx, v1, v2, ...)", "Picks value by 1-based index.", "=CHOOSE(2,\"Q1\",\"Q2\",\"Q3\")"),
        ExcelFunctionDoc("ROW", "Lookup & Ref", "ROW([ref])", "1-based row number.", "=ROW(B5)"),
        ExcelFunctionDoc("COLUMN", "Lookup & Ref", "COLUMN([ref])", "1-based column number.", "=COLUMN(B5)"),
        ExcelFunctionDoc("ROWS", "Lookup & Ref", "ROWS(range)", "Number of rows in range.", "=ROWS(A2:B4)"),
        ExcelFunctionDoc("COLUMNS", "Lookup & Ref", "COLUMNS(range)", "Number of columns in range.", "=COLUMNS(A1:D4)"),

        ExcelFunctionDoc("CONCAT", "Text", "CONCAT(t1, [t2], ...)", "Joins strings or ranges.", "=CONCAT(A2,\"-\",B2)"),
        ExcelFunctionDoc("CONCATENATE", "Text", "CONCATENATE(t1, [t2], ...)", "Joins string arguments.", "=CONCATENATE(\"Brex\",\"zen\")"),
        ExcelFunctionDoc("TEXTJOIN", "Text", "TEXTJOIN(delim, ignore_empty, range)", "Joins items with delimiter.", "=TEXTJOIN(\"-\",TRUE,A2:A4)"),
        ExcelFunctionDoc("LEFT", "Text", "LEFT(text, [num_chars])", "Leading characters of text.", "=LEFT(\"Brexzen\",4)"),
        ExcelFunctionDoc("RIGHT", "Text", "RIGHT(text, [num_chars])", "Trailing characters of text.", "=RIGHT(\"Brexzen\",3)"),
        ExcelFunctionDoc("MID", "Text", "MID(text, start, count)", "Substring from 1-based start.", "=MID(\"Brexzen\",5,3)"),
        ExcelFunctionDoc("LEN", "Text", "LEN(text)", "Character length of string.", "=LEN(\"Brexzen\")"),
        ExcelFunctionDoc("LOWER", "Text", "LOWER(text)", "Converts text to lowercase.", "=LOWER(\"BREXZEN\")"),
        ExcelFunctionDoc("UPPER", "Text", "UPPER(text)", "Converts text to uppercase.", "=UPPER(\"brexzen\")"),
        ExcelFunctionDoc("PROPER", "Text", "PROPER(text)", "Title-cases each word.", "=PROPER(\"q4 revenue summary\")"),
        ExcelFunctionDoc("TRIM", "Text", "TRIM(text)", "Collapses extra spaces.", "=TRIM(\"  hello   world  \")"),
        ExcelFunctionDoc("FIND", "Text", "FIND(needle, haystack, [start])", "Case-sensitive substring index.", "=FIND(\"zen\",\"Brexzen\")"),
        ExcelFunctionDoc("SEARCH", "Text", "SEARCH(needle, haystack, [start])", "Case-insensitive index.", "=SEARCH(\"ZEN\",\"Brexzen\")"),
        ExcelFunctionDoc("SUBSTITUTE", "Text", "SUBSTITUTE(text, old, new)", "Replaces occurrences in text.", "=SUBSTITUTE(\"Q1-2026\",\"Q1\",\"Q4\")"),
        ExcelFunctionDoc("REPLACE", "Text", "REPLACE(text, start, count, new)", "Replaces substring span.", "=REPLACE(\"2025-Q4\",1,4,\"2026\")"),
        ExcelFunctionDoc("REPT", "Text", "REPT(text, count)", "Repeats text N times.", "=REPT(\"*\",4)"),
        ExcelFunctionDoc("VALUE", "Text", "VALUE(text)", "Parses formatted number.", "=VALUE(\"$1,250.50\")"),
        ExcelFunctionDoc("EXACT", "Text", "EXACT(t1, t2)", "Case-sensitive equality check.", "=EXACT(\"Jan\",\"Jan\")"),

        ExcelFunctionDoc("TODAY", "Date & Time", "TODAY()", "Current local calendar date.", "=TODAY()"),
        ExcelFunctionDoc("NOW", "Date & Time", "NOW()", "Current local date and time.", "=NOW()"),
        ExcelFunctionDoc("DATE", "Date & Time", "DATE(year, month, day)", "Formats ISO date.", "=DATE(2026,12,15)"),
        ExcelFunctionDoc("YEAR", "Date & Time", "YEAR(date)", "Extracts year number.", "=YEAR(\"2026-12-15\")"),
        ExcelFunctionDoc("MONTH", "Date & Time", "MONTH(date)", "Extracts month (1-12).", "=MONTH(\"2026-12-15\")"),
        ExcelFunctionDoc("DAY", "Date & Time", "DAY(date)", "Extracts day (1-31).", "=DAY(\"2026-12-15\")"),
        ExcelFunctionDoc("WEEKDAY", "Date & Time", "WEEKDAY(date)", "Day of week (1=Sun..7=Sat).", "=WEEKDAY(\"2026-12-15\")"),
        ExcelFunctionDoc("DAYS", "Date & Time", "DAYS(end_date, start_date)", "Days between two dates.", "=DAYS(\"2026-12-31\",\"2026-12-01\")"),

        ExcelFunctionDoc("PMT", "Financial", "PMT(rate, nper, pv)", "Periodic loan payment.", "=ROUND(PMT(0.06/12,12,-1200),2)"),
        ExcelFunctionDoc("FV", "Financial", "FV(rate, nper, pmt, [pv])", "Future value of annuity.", "=ROUND(FV(0.05,3,0,-1000),2)"),
        ExcelFunctionDoc("PV", "Financial", "PV(rate, nper, pmt)", "Present value of annuity.", "=ROUND(PV(0.06/12,12,-103.28),2)"),
        ExcelFunctionDoc("NPV", "Financial", "NPV(rate, c1, c2, ...)", "Net present value of cash flows.", "=ROUND(NPV(0.1,500,600,700),2)"),

        ExcelFunctionDoc("ISBLANK", "Information", "ISBLANK(val)", "TRUE when cell is empty.", "=ISBLANK(\"\")"),
        ExcelFunctionDoc("ISNUMBER", "Information", "ISNUMBER(val)", "TRUE for numeric values.", "=ISNUMBER(42)"),
        ExcelFunctionDoc("ISTEXT", "Information", "ISTEXT(val)", "TRUE for text strings.", "=ISTEXT(\"Ok\")"),
        ExcelFunctionDoc("ISERROR", "Information", "ISERROR(expr)", "TRUE when expression errors.", "=ISERROR(1/0)"),
        ExcelFunctionDoc("ISEVEN", "Information", "ISEVEN(n)", "TRUE for even numbers.", "=ISEVEN(4)"),
        ExcelFunctionDoc("ISODD", "Information", "ISODD(n)", "TRUE for odd numbers.", "=ISODD(7)"),
    )

    private sealed interface CellVal {
        data object Empty : CellVal
        data class Num(val v: Double) : CellVal
        data class Str(val v: String) : CellVal
        data class Bool(val v: Boolean) : CellVal
        data class Err(val code: String) : CellVal

        fun display(): String = when (this) {
            Empty -> ""
            is Num -> if (abs(v - round(v)) < 1e-9 && abs(v) < 1e14) String.format(Locale.US, "%.0f", v)
            else String.format(Locale.US, "%.8f", v).trimEnd('0').trimEnd('.')
            is Str -> v
            is Bool -> if (v) "TRUE" else "FALSE"
            is Err -> code
        }

        fun asNum(): Double? = when (this) {
            Empty -> 0.0
            is Num -> v
            is Bool -> if (v) 1.0 else 0.0
            is Str -> parseNum(v)
            is Err -> null
        }

        fun asBool(): Boolean? = when (this) {
            Empty -> false
            is Bool -> v
            is Num -> v != 0.0
            is Str -> when (v.trim().uppercase(Locale.US)) {
                "TRUE" -> true
                "FALSE" -> false
                else -> parseNum(v)?.let { it != 0.0 }
            }
            is Err -> null
        }
    }

    private sealed interface Arg {
        data class Scalar(val value: CellVal) : Arg
        data class Range(val sheet: Int, val r1: Int, val c1: Int, val r2: Int, val c2: Int) : Arg
    }

    private sealed interface Tok {
        data class Num(val v: Double) : Tok
        data class Str(val v: String) : Tok
        data class Ident(val s: String) : Tok
        data class SheetPrefix(val name: String) : Tok
        data class Op(val op: String) : Tok
        data object LParen : Tok
        data object RParen : Tok
        data object Comma : Tok
        data object Colon : Tok
    }

    fun populateMissingFormulaValues(sheets: List<DocSheet>): List<DocSheet> {
        if (sheets.all { it.formulas.isEmpty() }) return sheets
        val mutableGrids: List<MutableList<MutableList<String>>> = sheets.map { sh ->
            sh.rows.map { it.toMutableList() }.toMutableList()
        }
        val cache = HashMap<Triple<Int, Int, Int>, CellVal>()
        val workingSheets: List<DocSheet> = mutableGrids.mapIndexed { idx, grid ->
            sheets[idx].copy(rows = grid)
        }
        for ((sIdx, sh) in sheets.withIndex()) {
            val mRows = mutableGrids[sIdx]
            sh.formulas.forEach { (key, formula) ->
                val parts = key.split(',')
                if (parts.size != 2) return@forEach
                val r = parts[0].toIntOrNull() ?: return@forEach
                val c = parts[1].toIntOrNull() ?: return@forEach
                val existing = mRows.getOrNull(r)?.getOrNull(c).orEmpty()
                if (existing.isNotBlank()) return@forEach
                val evaluated = evaluateInternal(formula, workingSheets, sIdx, r, c, cache)
                while (mRows.size <= r) mRows.add(mutableListOf())
                while (mRows[r].size <= c) mRows[r].add("")
                mRows[r][c] = evaluated.display()
            }
        }
        return workingSheets.mapIndexed { idx, sh ->
            val frozenRows = mutableGrids[idx].map { it.toList() }
            val maxC = maxOf(sheets[idx].totalCols, frozenRows.maxOfOrNull { it.size } ?: 0)
            sh.copy(
                rows = frozenRows,
                totalRows = maxOf(sheets[idx].totalRows, frozenRows.size),
                totalCols = maxC,
            )
        }
    }

    fun evaluate(
        rawFormula: String,
        sheets: List<DocSheet>,
        activeSheet: Int = 0,
        originRow: Int = 0,
        originCol: Int = 0,
    ): Result<String> {
        return try {
            val valRes = evaluateInternal(
                rawFormula = rawFormula,
                sheets = sheets,
                activeSheet = activeSheet,
                originRow = originRow,
                originCol = originCol,
                cache = HashMap(),
            )
            if (valRes is CellVal.Err) Result.failure(IllegalArgumentException(valRes.code))
            else Result.success(valRes.display())
        } catch (ex: Exception) {
            Result.failure(ex)
        }
    }

    private fun evaluateInternal(
        rawFormula: String,
        sheets: List<DocSheet>,
        activeSheet: Int,
        originRow: Int,
        originCol: Int,
        cache: MutableMap<Triple<Int, Int, Int>, CellVal>,
        visiting: MutableSet<Triple<Int, Int, Int>> = HashSet(),
        depth: Int = 0,
    ): CellVal {
        if (depth > 30) return CellVal.Err("#REF!")
        val trimmed = rawFormula.trim().removePrefix("=").trim()
        if (trimmed.isEmpty()) return CellVal.Empty
        val key = Triple(activeSheet, originRow, originCol)
        visiting.add(key)
        return try {
            val toks = tokenize(trimmed)
            val parser = Parser(
                tokens = toks,
                sheets = sheets,
                activeSheet = activeSheet,
                cache = cache,
                visiting = visiting,
                depth = depth,
            )
            parser.parseExpr()
        } catch (err: EvalError) {
            CellVal.Err(err.code)
        } finally {
            visiting.remove(key)
        }
    }

    private class EvalError(val code: String) : RuntimeException(code)

    private fun tokenize(src: String): List<Tok> {
        val out = ArrayList<Tok>()
        var i = 0
        while (i < src.length) {
            val ch = src[i]
            when {
                ch.isWhitespace() -> i++
                ch == '(' -> { out += Tok.LParen; i++ }
                ch == ')' -> { out += Tok.RParen; i++ }
                ch == ',' || ch == ';' -> { out += Tok.Comma; i++ }
                ch == ':' -> { out += Tok.Colon; i++ }
                ch == '"' -> {
                    i++
                    val sb = StringBuilder()
                    while (i < src.length) {
                        if (src[i] == '"') {
                            if (i + 1 < src.length && src[i + 1] == '"') { sb.append('"'); i += 2; continue }
                            i++; break
                        }
                        sb.append(src[i]); i++
                    }
                    out += Tok.Str(sb.toString())
                }
                ch == '\'' -> {
                    i++
                    val sb = StringBuilder()
                    while (i < src.length) {
                        if (src[i] == '\'') {
                            if (i + 1 < src.length && src[i + 1] == '\'') { sb.append('\''); i += 2; continue }
                            i++; break
                        }
                        sb.append(src[i]); i++
                    }
                    if (i < src.length && src[i] == '!') { i++; out += Tok.SheetPrefix(sb.toString()) }
                    else out += Tok.Ident(sb.toString())
                }
                src.startsWith("<=", i) -> { out += Tok.Op("<="); i += 2 }
                src.startsWith(">=", i) -> { out += Tok.Op(">="); i += 2 }
                src.startsWith("<>", i) -> { out += Tok.Op("<>"); i += 2 }
                ch in charArrayOf('+', '-', '*', '/', '^', '&', '=', '<', '>', '%') -> {
                    out += Tok.Op(ch.toString()); i++
                }
                ch.isDigit() || (ch == '.' && i + 1 < src.length && src[i + 1].isDigit()) -> {
                    val start = i
                    while (i < src.length && (src[i].isDigit() || src[i] == '.')) i++
                    if (i < src.length && (src[i] == 'e' || src[i] == 'E')) {
                        i++
                        if (i < src.length && (src[i] == '+' || src[i] == '-')) i++
                        while (i < src.length && src[i].isDigit()) i++
                    }
                    val num = src.substring(start, i).toDoubleOrNull() ?: throw EvalError("#VALUE!")
                    out += Tok.Num(num)
                }
                ch.isLetter() || ch == '_' || ch == '$' -> {
                    val start = i
                    while (i < src.length && (src[i].isLetterOrDigit() || src[i] == '_' || src[i] == '.' || src[i] == '$')) i++
                    val word = src.substring(start, i)
                    if (i < src.length && src[i] == '!') {
                        i++
                        out += Tok.SheetPrefix(word)
                    } else {
                        out += Tok.Ident(word)
                    }
                }
                else -> throw EvalError("#VALUE!")
            }
        }
        return out
    }

    private class Parser(
        private val tokens: List<Tok>,
        private val sheets: List<DocSheet>,
        private val activeSheet: Int,
        private val cache: MutableMap<Triple<Int, Int, Int>, CellVal>,
        private val visiting: MutableSet<Triple<Int, Int, Int>>,
        private val depth: Int,
    ) {
        private var pos = 0

        private fun peek(): Tok? = tokens.getOrNull(pos)

        fun parseExpr(): CellVal {
            val res = parseComparison()
            if (pos < tokens.size) throw EvalError("#VALUE!")
            return res
        }

        private fun parseComparison(): CellVal {
            var left = parseConcat()
            while (true) {
                val op = (peek() as? Tok.Op)?.op ?: break
                if (op !in listOf("=", "<>", "<", "<=", ">", ">=")) break
                pos++
                val right = parseConcat()
                if (left is CellVal.Err) return left
                if (right is CellVal.Err) return right
                val cmp = compareCellVals(left, right)
                left = CellVal.Bool(
                    when (op) {
                        "=" -> cmp == 0
                        "<>" -> cmp != 0
                        "<" -> cmp < 0
                        "<=" -> cmp <= 0
                        ">" -> cmp > 0
                        else -> cmp >= 0
                    },
                )
            }
            return left
        }

        private fun parseConcat(): CellVal {
            var left = parseAddSub()
            while ((peek() as? Tok.Op)?.op == "&") {
                pos++
                val right = parseAddSub()
                if (left is CellVal.Err) return left
                if (right is CellVal.Err) return right
                left = CellVal.Str(left.display() + right.display())
            }
            return left
        }

        private fun parseAddSub(): CellVal {
            var left = parseMulDiv()
            while (true) {
                val op = (peek() as? Tok.Op)?.op ?: break
                if (op != "+" && op != "-") break
                pos++
                val right = parseMulDiv()
                if (left is CellVal.Err) return left
                if (right is CellVal.Err) return right
                val a = left.asNum() ?: return CellVal.Err("#VALUE!")
                val b = right.asNum() ?: return CellVal.Err("#VALUE!")
                left = CellVal.Num(if (op == "+") a + b else a - b)
            }
            return left
        }

        private fun parseMulDiv(): CellVal {
            var left = parsePow()
            while (true) {
                val op = (peek() as? Tok.Op)?.op ?: break
                if (op != "*" && op != "/") break
                pos++
                val right = parsePow()
                if (left is CellVal.Err) return left
                if (right is CellVal.Err) return right
                val a = left.asNum() ?: return CellVal.Err("#VALUE!")
                val b = right.asNum() ?: return CellVal.Err("#VALUE!")
                if (op == "/") {
                    if (b == 0.0) return CellVal.Err("#DIV/0!")
                    left = CellVal.Num(a / b)
                } else {
                    left = CellVal.Num(a * b)
                }
            }
            return left
        }

        private fun parsePow(): CellVal {
            var base = parseUnary()
            while ((peek() as? Tok.Op)?.op == "^") {
                pos++
                val expV = parseUnary()
                if (base is CellVal.Err) return base
                if (expV is CellVal.Err) return expV
                val a = base.asNum() ?: return CellVal.Err("#VALUE!")
                val b = expV.asNum() ?: return CellVal.Err("#VALUE!")
                base = CellVal.Num(a.pow(b))
            }
            return base
        }

        private fun parseUnary(): CellVal {
            val op = (peek() as? Tok.Op)?.op
            if (op == "-" || op == "+") {
                pos++
                val v = parseUnary()
                if (v is CellVal.Err) return v
                val n = v.asNum() ?: return CellVal.Err("#VALUE!")
                return CellVal.Num(if (op == "-") -n else n)
            }
            var v = toScalar(parsePrimary())
            while ((peek() as? Tok.Op)?.op == "%") {
                pos++
                if (v is CellVal.Err) return v
                val n = v.asNum() ?: return CellVal.Err("#VALUE!")
                v = CellVal.Num(n / 100.0)
            }
            return v
        }

        private fun parsePrimary(): Arg {
            return when (val t = peek()) {
                is Tok.Num -> { pos++; Arg.Scalar(CellVal.Num(t.v)) }
                is Tok.Str -> { pos++; Arg.Scalar(CellVal.Str(t.v)) }
                Tok.LParen -> {
                    pos++
                    val v = parseComparison()
                    if (peek() == Tok.RParen) pos++
                    Arg.Scalar(v)
                }
                is Tok.SheetPrefix -> {
                    pos++
                    val sIdx = sheets.indexOfFirst { it.name.equals(t.name, ignoreCase = true) }
                    if (sIdx < 0) {
                        if (peek() is Tok.Ident) pos++
                        if (peek() == Tok.Colon) {
                            pos++
                            if (peek() is Tok.Ident) pos++
                        }
                        return Arg.Scalar(CellVal.Err("#REF!"))
                    }
                    parseRefOnSheet(sIdx)
                }
                is Tok.Ident -> {
                    if (tokens.getOrNull(pos + 1) == Tok.LParen) {
                        val fnName = t.s.uppercase(Locale.US)
                        pos += 2
                        val args = ArrayList<Arg>()
                        if (peek() != Tok.RParen) {
                            while (true) {
                                args += parseFnArg()
                                if (peek() == Tok.Comma) pos++ else break
                            }
                        }
                        if (peek() == Tok.RParen) pos++
                        Arg.Scalar(callFunction(fnName, args))
                    } else if (t.s.equals("TRUE", ignoreCase = true)) {
                        pos++; Arg.Scalar(CellVal.Bool(true))
                    } else if (t.s.equals("FALSE", ignoreCase = true)) {
                        pos++; Arg.Scalar(CellVal.Bool(false))
                    } else {
                        parseRefOnSheet(activeSheet)
                    }
                }
                else -> throw EvalError("#VALUE!")
            }
        }

        private fun parseFnArg(): Arg {
            val save = pos
            if (peek() is Tok.SheetPrefix || peek() is Tok.Ident) {
                val isRange = tokens.getOrNull(pos + 1) == Tok.Colon ||
                    (peek() is Tok.SheetPrefix && tokens.getOrNull(pos + 2) == Tok.Colon)
                if (isRange) return parsePrimary()
                val after = if (peek() is Tok.SheetPrefix) tokens.getOrNull(pos + 2) else tokens.getOrNull(pos + 1)
                if (after == Tok.Comma || after == Tok.RParen) {
                    try {
                        val p = parsePrimary()
                        if (p is Arg.Range) return p
                    } catch (_: EvalError) {
                    }
                    pos = save
                }
            }
            return Arg.Scalar(parseComparison())
        }

        private fun parseRefOnSheet(sheetIdx: Int): Arg {
            val sh = sheets.getOrNull(sheetIdx)
            val maxR = ((sh?.rows?.size ?: 1) - 1).coerceAtLeast(0).coerceAtMost(2499)
            val maxC = ((sh?.totalCols ?: sh?.rows?.maxOfOrNull { it.size } ?: 1) - 1).coerceAtLeast(0).coerceAtMost(79)
            val c1Tok = peek() as? Tok.Ident ?: return Arg.Scalar(CellVal.Err("#NAME?"))
            val coord1 = parseCellCoord(c1Tok.s)
            if (coord1 == null) {
                pos++
                return Arg.Scalar(CellVal.Err("#NAME?"))
            }
            val (r1, col1) = coord1
            pos++
            if (peek() == Tok.Colon) {
                pos++
                val c2Tok = peek() as? Tok.Ident ?: return Arg.Scalar(CellVal.Err("#REF!"))
                val coord2 = parseCellCoord(c2Tok.s)
                if (coord2 == null) {
                    pos++
                    return Arg.Scalar(CellVal.Err("#REF!"))
                }
                val (r2, col2) = coord2
                pos++
                return Arg.Range(
                    sheetIdx,
                    minOf(r1, r2).coerceAtMost(2499),
                    minOf(col1, col2).coerceAtMost(79),
                    maxOf(r1, r2).coerceAtMost(maxOf(maxR, minOf(r1, r2))),
                    maxOf(col1, col2).coerceAtMost(maxOf(maxC, minOf(col1, col2))),
                )
            }
            return Arg.Range(sheetIdx, r1, col1, r1, col1)
        }

        private fun toScalar(arg: Arg): CellVal = when (arg) {
            is Arg.Scalar -> arg.value
            is Arg.Range -> evalCell(arg.sheet, arg.r1, arg.c1)
        }

        private fun evalCell(sheetIdx: Int, r: Int, c: Int): CellVal {
            val k = Triple(sheetIdx, r, c)
            cache[k]?.let { return it }
            if (!visiting.add(k)) return CellVal.Err("#REF!")
            return try {
                val sh = sheets.getOrNull(sheetIdx) ?: return CellVal.Err("#REF!")
                val formula = sh.formulas["$r,$c"]
                val v = if (!formula.isNullOrBlank()) {
                    evaluateInternal(formula, sheets, sheetIdx, r, c, cache, visiting, depth + 1)
                } else {
                    val raw = sh.rows.getOrNull(r)?.getOrNull(c).orEmpty().trim()
                    when {
                        raw.isEmpty() -> CellVal.Empty
                        raw.equals("TRUE", ignoreCase = true) -> CellVal.Bool(true)
                        raw.equals("FALSE", ignoreCase = true) -> CellVal.Bool(false)
                        raw.startsWith("#") -> CellVal.Err(raw)
                        else -> parseNum(raw)?.let { CellVal.Num(it) } ?: CellVal.Str(raw)
                    }
                }
                cache[k] = v
                v
            } finally {
                visiting.remove(k)
            }
        }

        private fun collectNums(args: List<Arg>): List<Double> {
            val nums = ArrayList<Double>()
            for (arg in args) {
                when (arg) {
                    is Arg.Scalar -> {
                        if (arg.value is CellVal.Err) throw EvalError(arg.value.code)
                        if (arg.value is CellVal.Num) nums += arg.value.v
                        else if (arg.value is CellVal.Str) parseNum(arg.value.v)?.let { nums += it }
                    }
                    is Arg.Range -> {
                        val sh = sheets.getOrNull(arg.sheet)
                        val boundR = minOf(arg.r2, ((sh?.rows?.size ?: 0) - 1).coerceAtLeast(arg.r1))
                        val boundC = minOf(arg.c2, ((sh?.totalCols ?: 0) - 1).coerceAtLeast(arg.c1))
                        for (r in arg.r1..boundR) {
                            for (c in arg.c1..boundC) {
                                val v = evalCell(arg.sheet, r, c)
                                if (v is CellVal.Err) throw EvalError(v.code)
                                if (v is CellVal.Num) nums += v.v
                            }
                        }
                    }
                }
            }
            return nums
        }

        private fun collectCells(arg: Arg): List<CellVal> = when (arg) {
            is Arg.Scalar -> listOf(arg.value)
            is Arg.Range -> buildList {
                val sh = sheets.getOrNull(arg.sheet)
                val boundR = minOf(arg.r2, ((sh?.rows?.size ?: 0) - 1).coerceAtLeast(arg.r1))
                val boundC = minOf(arg.c2, ((sh?.totalCols ?: 0) - 1).coerceAtLeast(arg.c1))
                for (r in arg.r1..boundR) {
                    for (c in arg.c1..boundC) add(evalCell(arg.sheet, r, c))
                }
            }
        }

        private fun callFunction(name: String, args: List<Arg>): CellVal {
            return when (name) {
                "SUM" -> CellVal.Num(collectNums(args).sum())
                "PRODUCT" -> {
                    val nums = collectNums(args)
                    CellVal.Num(if (nums.isEmpty()) 0.0 else nums.reduce { a, b -> a * b })
                }
                "AVERAGE" -> {
                    val nums = collectNums(args)
                    if (nums.isEmpty()) CellVal.Err("#DIV/0!") else CellVal.Num(nums.average())
                }
                "MIN" -> {
                    val nums = collectNums(args)
                    CellVal.Num(nums.minOrNull() ?: 0.0)
                }
                "MAX" -> {
                    val nums = collectNums(args)
                    CellVal.Num(nums.maxOrNull() ?: 0.0)
                }
                "MEDIAN" -> {
                    val sorted = collectNums(args).sorted()
                    if (sorted.isEmpty()) CellVal.Err("#NUM!")
                    else {
                        val m = sorted.size / 2
                        CellVal.Num(if (sorted.size % 2 == 1) sorted[m] else (sorted[m - 1] + sorted[m]) / 2.0)
                    }
                }
                "STDEV", "STDEV.S", "VAR", "VAR.S" -> {
                    val nums = collectNums(args)
                    if (nums.size < 2) return CellVal.Err("#DIV/0!")
                    val mean = nums.average()
                    val v = nums.sumOf { (it - mean).pow(2) } / (nums.size - 1)
                    CellVal.Num(if (name.startsWith("STDEV")) sqrt(v) else v)
                }
                "LARGE" -> {
                    val list = args.getOrNull(0)?.let(::collectCells)
                        ?.mapNotNull { (it as? CellVal.Num)?.v }?.sortedDescending().orEmpty()
                    val k = args.getOrNull(1)?.let(::toScalar)?.asNum()?.toInt() ?: 1
                    list.getOrNull(k - 1)?.let { CellVal.Num(it) } ?: CellVal.Err("#NUM!")
                }
                "SMALL" -> {
                    val list = args.getOrNull(0)?.let(::collectCells)
                        ?.mapNotNull { (it as? CellVal.Num)?.v }?.sorted().orEmpty()
                    val k = args.getOrNull(1)?.let(::toScalar)?.asNum()?.toInt() ?: 1
                    list.getOrNull(k - 1)?.let { CellVal.Num(it) } ?: CellVal.Err("#NUM!")
                }
                "PERCENTILE" -> {
                    val list = args.getOrNull(0)?.let(::collectCells)
                        ?.mapNotNull { (it as? CellVal.Num)?.v }?.sorted().orEmpty()
                    val p = args.getOrNull(1)?.let(::toScalar)?.asNum() ?: 0.5
                    if (list.isEmpty() || p < 0.0 || p > 1.0) CellVal.Err("#NUM!")
                    else {
                        val idx = p * (list.size - 1)
                        val lo = floor(idx).toInt()
                        val hi = ceil(idx).toInt()
                        CellVal.Num(list[lo] + (idx - lo) * (list[hi] - list[lo]))
                    }
                }
                "COUNT" -> CellVal.Num(args.sumOf { a -> collectCells(a).count { it is CellVal.Num } }.toDouble())
                "COUNTA" -> CellVal.Num(args.sumOf { a -> collectCells(a).count { it != CellVal.Empty } }.toDouble())
                "COUNTBLANK" -> CellVal.Num(args.sumOf { a -> collectCells(a).count { it == CellVal.Empty } }.toDouble())
                "COUNTIF" -> {
                    val cells = args.getOrNull(0)?.let(::collectCells) ?: return CellVal.Err("#VALUE!")
                    val crit = args.getOrNull(1)?.let(::toScalar)?.display().orEmpty()
                    CellVal.Num(cells.count { matchesCriteria(it, crit) }.toDouble())
                }
                "SUMIF" -> {
                    val condR = args.getOrNull(0)?.let(::collectCells) ?: return CellVal.Err("#VALUE!")
                    val crit = args.getOrNull(1)?.let(::toScalar)?.display().orEmpty()
                    val sumR = args.getOrNull(2)?.let(::collectCells) ?: condR
                    var acc = 0.0
                    condR.forEachIndexed { i, cv ->
                        if (matchesCriteria(cv, crit)) {
                            acc += (sumR.getOrNull(i) as? CellVal.Num)?.v ?: 0.0
                        }
                    }
                    CellVal.Num(acc)
                }
                "SUMIFS" -> {
                    val sumR = args.getOrNull(0)?.let(::collectCells) ?: return CellVal.Err("#VALUE!")
                    var acc = 0.0
                    for (i in sumR.indices) {
                        var ok = true
                        var pIdx = 1
                        while (pIdx + 1 < args.size) {
                            val rCells = collectCells(args[pIdx])
                            val crit = toScalar(args[pIdx + 1]).display()
                            if (!matchesCriteria(rCells.getOrNull(i) ?: CellVal.Empty, crit)) { ok = false; break }
                            pIdx += 2
                        }
                        if (ok) acc += (sumR[i] as? CellVal.Num)?.v ?: 0.0
                    }
                    CellVal.Num(acc)
                }
                "AVERAGEIF" -> {
                    val condR = args.getOrNull(0)?.let(::collectCells) ?: return CellVal.Err("#VALUE!")
                    val crit = args.getOrNull(1)?.let(::toScalar)?.display().orEmpty()
                    val avgR = args.getOrNull(2)?.let(::collectCells) ?: condR
                    var acc = 0.0; var cnt = 0
                    condR.forEachIndexed { i, cv ->
                        if (matchesCriteria(cv, crit)) {
                            (avgR.getOrNull(i) as? CellVal.Num)?.v?.let { acc += it; cnt++ }
                        }
                    }
                    if (cnt == 0) CellVal.Err("#DIV/0!") else CellVal.Num(acc / cnt)
                }
                "AVERAGEIFS" -> {
                    val avgR = args.getOrNull(0)?.let(::collectCells) ?: return CellVal.Err("#VALUE!")
                    var acc = 0.0; var cnt = 0
                    for (i in avgR.indices) {
                        var ok = true; var pIdx = 1
                        while (pIdx + 1 < args.size) {
                            val rCells = collectCells(args[pIdx])
                            val crit = toScalar(args[pIdx + 1]).display()
                            if (!matchesCriteria(rCells.getOrNull(i) ?: CellVal.Empty, crit)) { ok = false; break }
                            pIdx += 2
                        }
                        if (ok) (avgR[i] as? CellVal.Num)?.v?.let { acc += it; cnt++ }
                    }
                    if (cnt == 0) CellVal.Err("#DIV/0!") else CellVal.Num(acc / cnt)
                }
                "SUMPRODUCT" -> {
                    if (args.isEmpty()) return CellVal.Num(0.0)
                    val cols = args.map { collectCells(it) }
                    val n = cols.minOf { it.size }
                    var total = 0.0
                    for (i in 0 until n) {
                        var prod = 1.0
                        for (col in cols) prod *= col[i].asNum() ?: 0.0
                        total += prod
                    }
                    CellVal.Num(total)
                }
                "ABS" -> CellVal.Num(abs(numAt(args, 0)))
                "INT" -> CellVal.Num(floor(numAt(args, 0)))
                "SIGN" -> {
                    val v = numAt(args, 0)
                    CellVal.Num(if (v > 0) 1.0 else if (v < 0) -1.0 else 0.0)
                }
                "ROUND" -> {
                    val v = numAt(args, 0)
                    val d = numAt(args, 1, 0.0).toInt()
                    val m = 10.0.pow(d)
                    CellVal.Num(round(v * m) / m)
                }
                "ROUNDUP" -> {
                    val v = numAt(args, 0); val d = numAt(args, 1, 0.0).toInt(); val m = 10.0.pow(d)
                    CellVal.Num(if (v >= 0) ceil(v * m) / m else floor(v * m) / m)
                }
                "ROUNDDOWN", "TRUNC" -> {
                    val v = numAt(args, 0); val d = numAt(args, 1, 0.0).toInt(); val m = 10.0.pow(d)
                    CellVal.Num(if (v >= 0) floor(v * m) / m else ceil(v * m) / m)
                }
                "CEILING" -> {
                    val v = numAt(args, 0); val s = numAt(args, 1, 1.0)
                    if (s == 0.0) CellVal.Num(0.0) else CellVal.Num(ceil(v / s) * s)
                }
                "FLOOR" -> {
                    val v = numAt(args, 0); val s = numAt(args, 1, 1.0)
                    if (s == 0.0) CellVal.Num(0.0) else CellVal.Num(floor(v / s) * s)
                }
                "MOD" -> {
                    val a = numAt(args, 0); val b = numAt(args, 1)
                    if (b == 0.0) CellVal.Err("#DIV/0!") else CellVal.Num(a - b * floor(a / b))
                }
                "QUOTIENT" -> {
                    val a = numAt(args, 0); val b = numAt(args, 1)
                    if (b == 0.0) CellVal.Err("#DIV/0!") else CellVal.Num((a / b).toInt().toDouble())
                }
                "POWER" -> CellVal.Num(numAt(args, 0).pow(numAt(args, 1)))
                "SQRT" -> {
                    val v = numAt(args, 0)
                    if (v < 0) CellVal.Err("#NUM!") else CellVal.Num(sqrt(v))
                }
                "PI" -> CellVal.Num(Math.PI)
                "EXP" -> CellVal.Num(exp(numAt(args, 0)))
                "LN" -> numAt(args, 0).let { if (it <= 0) CellVal.Err("#NUM!") else CellVal.Num(ln(it)) }
                "LOG10" -> numAt(args, 0).let { if (it <= 0) CellVal.Err("#NUM!") else CellVal.Num(log10(it)) }
                "LOG" -> {
                    val n = numAt(args, 0); val base = numAt(args, 1, 10.0)
                    if (n <= 0 || base <= 0 || base == 1.0) CellVal.Err("#NUM!") else CellVal.Num(ln(n) / ln(base))
                }
                "FACT" -> {
                    val n = numAt(args, 0).toInt()
                    if (n < 0 || n > 20) CellVal.Err("#NUM!")
                    else CellVal.Num((1..n).fold(1L) { a, b -> a * b }.toDouble())
                }
                "SIN" -> CellVal.Num(sin(numAt(args, 0)))
                "COS" -> CellVal.Num(cos(numAt(args, 0)))
                "TAN" -> CellVal.Num(tan(numAt(args, 0)))

                "IF" -> {
                    val cond = scalar(args, 0)
                    if (cond is CellVal.Err) return cond
                    val b = cond.asBool() ?: return CellVal.Err("#VALUE!")
                    if (b) args.getOrNull(1)?.let(::toScalar) ?: CellVal.Bool(true)
                    else args.getOrNull(2)?.let(::toScalar) ?: CellVal.Bool(false)
                }
                "IFS" -> {
                    var idx = 0
                    while (idx + 1 < args.size) {
                        val c = toScalar(args[idx])
                        if (c is CellVal.Err) return c
                        if (c.asBool() == true) return toScalar(args[idx + 1])
                        idx += 2
                    }
                    CellVal.Err("#N/A")
                }
                "AND" -> {
                    var anyBool = false
                    for (a in args) {
                        for (c in collectCells(a)) {
                            if (c is CellVal.Err) return c
                            val b = c.asBool()
                            if (b == false) return CellVal.Bool(false)
                            if (b == true) anyBool = true
                        }
                    }
                    CellVal.Bool(anyBool)
                }
                "OR" -> {
                    var hasTrue = false
                    for (a in args) {
                        for (c in collectCells(a)) {
                            if (c is CellVal.Err) return c
                            if (c.asBool() == true) hasTrue = true
                        }
                    }
                    CellVal.Bool(hasTrue)
                }
                "NOT" -> {
                    val b = scalar(args, 0).asBool() ?: return CellVal.Err("#VALUE!")
                    CellVal.Bool(!b)
                }
                "XOR" -> CellVal.Bool(args.flatMap(::collectCells).count { it.asBool() == true } % 2 == 1)
                "IFERROR" -> {
                    val v = scalar(args, 0)
                    if (v is CellVal.Err) args.getOrNull(1)?.let(::toScalar) ?: CellVal.Empty else v
                }
                "IFNA" -> {
                    val v = scalar(args, 0)
                    if (v is CellVal.Err && v.code == "#N/A") args.getOrNull(1)?.let(::toScalar) ?: CellVal.Empty else v
                }
                "TRUE" -> CellVal.Bool(true)
                "FALSE" -> CellVal.Bool(false)

                "VLOOKUP" -> {
                    val key = scalar(args, 0)
                    val tbl = args.getOrNull(1) as? Arg.Range ?: return CellVal.Err("#VALUE!")
                    val colIdx = numAt(args, 2).toInt()
                    val approx = args.getOrNull(3)?.let(::toScalar)?.asBool() ?: true
                    if (colIdx < 1 || tbl.c1 + colIdx - 1 > tbl.c2) return CellVal.Err("#REF!")
                    for (r in tbl.r1..tbl.r2) {
                        val k = evalCell(tbl.sheet, r, tbl.c1)
                        if (compareCellVals(k, key) == 0) return evalCell(tbl.sheet, r, tbl.c1 + colIdx - 1)
                    }
                    if (approx) {
                        var bestRow: Int? = null
                        for (r in tbl.r1..tbl.r2) {
                            val k = evalCell(tbl.sheet, r, tbl.c1)
                            if (compareCellVals(k, key) <= 0) bestRow = r
                        }
                        if (bestRow != null) return evalCell(tbl.sheet, bestRow, tbl.c1 + colIdx - 1)
                    }
                    CellVal.Err("#N/A")
                }
                "HLOOKUP" -> {
                    val key = scalar(args, 0)
                    val tbl = args.getOrNull(1) as? Arg.Range ?: return CellVal.Err("#VALUE!")
                    val rowIdx = numAt(args, 2).toInt()
                    if (rowIdx < 1 || tbl.r1 + rowIdx - 1 > tbl.r2) return CellVal.Err("#REF!")
                    for (c in tbl.c1..tbl.c2) {
                        val k = evalCell(tbl.sheet, tbl.r1, c)
                        if (compareCellVals(k, key) == 0) return evalCell(tbl.sheet, tbl.r1 + rowIdx - 1, c)
                    }
                    CellVal.Err("#N/A")
                }
                "XLOOKUP" -> {
                    val key = scalar(args, 0)
                    val look = args.getOrNull(1)?.let(::collectCells) ?: return CellVal.Err("#VALUE!")
                    val ret = args.getOrNull(2)?.let(::collectCells) ?: return CellVal.Err("#VALUE!")
                    val idx = look.indexOfFirst { compareCellVals(it, key) == 0 }
                    if (idx >= 0 && idx < ret.size) ret[idx]
                    else args.getOrNull(3)?.let(::toScalar) ?: CellVal.Err("#N/A")
                }
                "INDEX" -> {
                    val rng = args.getOrNull(0) as? Arg.Range ?: return CellVal.Err("#VALUE!")
                    val rOff = numAt(args, 1, 1.0).toInt()
                    val cOff = numAt(args, 2, 1.0).toInt()
                    val rr = rng.r1 + rOff - 1
                    val cc = rng.c1 + cOff - 1
                    if (rr !in rng.r1..rng.r2 || cc !in rng.c1..rng.c2) CellVal.Err("#REF!")
                    else evalCell(rng.sheet, rr, cc)
                }
                "MATCH" -> {
                    val key = scalar(args, 0)
                    val cells = args.getOrNull(1)?.let(::collectCells) ?: return CellVal.Err("#VALUE!")
                    val idx = cells.indexOfFirst { compareCellVals(it, key) == 0 }
                    if (idx >= 0) CellVal.Num((idx + 1).toDouble()) else CellVal.Err("#N/A")
                }
                "CHOOSE" -> {
                    val idx = numAt(args, 0).toInt()
                    args.getOrNull(idx)?.let(::toScalar) ?: CellVal.Err("#VALUE!")
                }
                "ROW" -> (args.getOrNull(0) as? Arg.Range)?.let { CellVal.Num((it.r1 + 1).toDouble()) } ?: CellVal.Num(1.0)
                "COLUMN" -> (args.getOrNull(0) as? Arg.Range)?.let { CellVal.Num((it.c1 + 1).toDouble()) } ?: CellVal.Num(1.0)
                "ROWS" -> (args.getOrNull(0) as? Arg.Range)?.let { CellVal.Num((it.r2 - it.r1 + 1).toDouble()) } ?: CellVal.Num(1.0)
                "COLUMNS" -> (args.getOrNull(0) as? Arg.Range)?.let { CellVal.Num((it.c2 - it.c1 + 1).toDouble()) } ?: CellVal.Num(1.0)

                "CONCAT", "CONCATENATE" -> CellVal.Str(args.flatMap(::collectCells).joinToString("") { it.display() })
                "TEXTJOIN" -> {
                    val delim = scalar(args, 0).display()
                    val ignoreEmpty = scalar(args, 1).asBool() != false
                    val items = args.drop(2).flatMap(::collectCells).map { it.display() }
                        .filter { !ignoreEmpty || it.isNotEmpty() }
                    CellVal.Str(items.joinToString(delim))
                }
                "LEFT" -> {
                    val s = scalar(args, 0).display()
                    val n = numAt(args, 1, 1.0).toInt().coerceAtLeast(0)
                    CellVal.Str(s.take(n))
                }
                "RIGHT" -> {
                    val s = scalar(args, 0).display()
                    val n = numAt(args, 1, 1.0).toInt().coerceAtLeast(0)
                    CellVal.Str(s.takeLast(n))
                }
                "MID" -> {
                    val s = scalar(args, 0).display()
                    val start = (numAt(args, 1).toInt() - 1).coerceAtLeast(0)
                    val len = numAt(args, 2).toInt().coerceAtLeast(0)
                    if (start >= s.length) CellVal.Str("") else CellVal.Str(s.substring(start, (start + len).coerceAtMost(s.length)))
                }
                "LEN" -> CellVal.Num(scalar(args, 0).display().length.toDouble())
                "LOWER" -> CellVal.Str(scalar(args, 0).display().lowercase(Locale.US))
                "UPPER" -> CellVal.Str(scalar(args, 0).display().uppercase(Locale.US))
                "PROPER" -> CellVal.Str(
                    scalar(args, 0).display().lowercase(Locale.US).split(Regex("\\s+"))
                        .joinToString(" ") { w -> w.replaceFirstChar { it.uppercaseChar() } },
                )
                "TRIM" -> CellVal.Str(scalar(args, 0).display().trim().replace(Regex("\\s+"), " "))
                "FIND", "SEARCH" -> {
                    val needle = scalar(args, 0).display()
                    val hay = scalar(args, 1).display()
                    val start = (numAt(args, 2, 1.0).toInt() - 1).coerceAtLeast(0)
                    val idx = hay.indexOf(needle, startIndex = start, ignoreCase = name == "SEARCH")
                    if (idx >= 0) CellVal.Num((idx + 1).toDouble()) else CellVal.Err("#VALUE!")
                }
                "SUBSTITUTE" -> CellVal.Str(scalar(args, 0).display().replace(scalar(args, 1).display(), scalar(args, 2).display()))
                "REPLACE" -> {
                    val s = scalar(args, 0).display()
                    val start = (numAt(args, 1).toInt() - 1).coerceIn(0, s.length)
                    val count = numAt(args, 2).toInt().coerceAtLeast(0)
                    val rep = scalar(args, 3).display()
                    CellVal.Str(s.substring(0, start) + rep + s.substring((start + count).coerceAtMost(s.length)))
                }
                "REPT" -> CellVal.Str(scalar(args, 0).display().repeat(numAt(args, 1).toInt().coerceIn(0, 1000)))
                "VALUE" -> parseNum(scalar(args, 0).display())?.let { CellVal.Num(it) } ?: CellVal.Err("#VALUE!")
                "EXACT" -> CellVal.Bool(scalar(args, 0).display() == scalar(args, 1).display())

                "TODAY" -> {
                    val cal = Calendar.getInstance()
                    CellVal.Str(String.format(Locale.US, "%04d-%02d-%02d", cal.get(Calendar.YEAR), cal.get(Calendar.MONTH) + 1, cal.get(Calendar.DAY_OF_MONTH)))
                }
                "NOW" -> {
                    val cal = Calendar.getInstance()
                    CellVal.Str(String.format(Locale.US, "%04d-%02d-%02d %02d:%02d", cal.get(Calendar.YEAR), cal.get(Calendar.MONTH) + 1, cal.get(Calendar.DAY_OF_MONTH), cal.get(Calendar.HOUR_OF_DAY), cal.get(Calendar.MINUTE)))
                }
                "DATE" -> CellVal.Str(String.format(Locale.US, "%04d-%02d-%02d", numAt(args, 0).toInt(), numAt(args, 1).toInt(), numAt(args, 2).toInt()))
                "YEAR" -> parseDateParts(scalar(args, 0).display())?.first?.let { CellVal.Num(it.toDouble()) } ?: CellVal.Err("#VALUE!")
                "MONTH" -> parseDateParts(scalar(args, 0).display())?.second?.let { CellVal.Num(it.toDouble()) } ?: CellVal.Err("#VALUE!")
                "DAY" -> parseDateParts(scalar(args, 0).display())?.third?.let { CellVal.Num(it.toDouble()) } ?: CellVal.Err("#VALUE!")
                "WEEKDAY" -> {
                    val p = parseDateParts(scalar(args, 0).display()) ?: return CellVal.Err("#VALUE!")
                    val cal = Calendar.getInstance().apply { set(p.first, p.second - 1, p.third) }
                    CellVal.Num(cal.get(Calendar.DAY_OF_WEEK).toDouble())
                }
                "DAYS" -> {
                    val d1 = parseDateEpochDays(scalar(args, 0).display()) ?: return CellVal.Err("#VALUE!")
                    val d2 = parseDateEpochDays(scalar(args, 1).display()) ?: return CellVal.Err("#VALUE!")
                    CellVal.Num((d1 - d2).toDouble())
                }

                "PMT" -> {
                    val rate = numAt(args, 0); val nper = numAt(args, 1); val pv = numAt(args, 2); val fv = numAt(args, 3, 0.0)
                    if (nper == 0.0) return CellVal.Err("#NUM!")
                    val pmt = if (abs(rate) < 1e-12) -(pv + fv) / nper
                    else { val pow = (1.0 + rate).pow(nper); -(pv * pow + fv) * rate / (pow - 1.0) }
                    CellVal.Num(pmt)
                }
                "FV" -> {
                    val rate = numAt(args, 0); val nper = numAt(args, 1); val pmt = numAt(args, 2); val pv = numAt(args, 3, 0.0)
                    val fv = if (abs(rate) < 1e-12) -(pv + pmt * nper)
                    else { val pow = (1.0 + rate).pow(nper); -pv * pow - pmt * ((pow - 1.0) / rate) }
                    CellVal.Num(fv)
                }
                "PV" -> {
                    val rate = numAt(args, 0); val nper = numAt(args, 1); val pmt = numAt(args, 2); val fv = numAt(args, 3, 0.0)
                    val pv = if (abs(rate) < 1e-12) -(fv + pmt * nper)
                    else { val pow = (1.0 + rate).pow(-nper); -(pmt * ((1.0 - pow) / rate) + fv * pow) }
                    CellVal.Num(pv)
                }
                "NPV" -> {
                    val rate = numAt(args, 0)
                    val flows = args.drop(1).let(::collectNums)
                    var npv = 0.0
                    flows.forEachIndexed { idx, cf -> npv += cf / (1.0 + rate).pow(idx + 1) }
                    CellVal.Num(npv)
                }

                "ISBLANK" -> CellVal.Bool(scalar(args, 0) == CellVal.Empty || scalar(args, 0).display().isEmpty())
                "ISNUMBER" -> CellVal.Bool(scalar(args, 0) is CellVal.Num)
                "ISTEXT" -> CellVal.Bool(scalar(args, 0) is CellVal.Str)
                "ISERROR" -> CellVal.Bool(scalar(args, 0) is CellVal.Err)
                "ISEVEN" -> CellVal.Bool(numAt(args, 0).toInt() % 2 == 0)
                "ISODD" -> CellVal.Bool(abs(numAt(args, 0).toInt()) % 2 == 1)

                else -> CellVal.Err("#NAME?")
            }
        }

        private fun scalar(args: List<Arg>, idx: Int): CellVal =
            args.getOrNull(idx)?.let(::toScalar) ?: CellVal.Empty

        private fun numAt(args: List<Arg>, idx: Int, default: Double? = null): Double {
            val a = args.getOrNull(idx) ?: return default ?: throw EvalError("#VALUE!")
            val s = toScalar(a)
            if (s is CellVal.Err) throw EvalError(s.code)
            return s.asNum() ?: throw EvalError("#VALUE!")
        }
    }

    private fun parseCellCoord(token: String): Pair<Int, Int>? {
        val clean = token.replace("$", "")
        var i = 0
        while (i < clean.length && clean[i].isLetter()) i++
        if (i == 0 || i >= clean.length) return null
        val colPart = clean.substring(0, i).uppercase(Locale.US)
        val rowPart = clean.substring(i)
        val row1 = rowPart.toIntOrNull() ?: return null
        if (row1 <= 0) return null
        var col = 0
        for (ch in colPart) {
            if (ch !in 'A'..'Z') return null
            col = col * 26 + (ch - 'A' + 1)
        }
        return (row1 - 1) to (col - 1)
    }

    private fun parseNum(raw: String): Double? {
        val s = raw.trim().replace(",", "").removePrefix("$").removePrefix("€").removePrefix("£")
        if (s.isEmpty()) return null
        return if (s.endsWith("%")) s.dropLast(1).toDoubleOrNull()?.div(100.0) else s.toDoubleOrNull()
    }

    private fun compareCellVals(a: CellVal, b: CellVal): Int {
        val an = if (a is CellVal.Num) a.v else (a as? CellVal.Str)?.v?.let(::parseNum)
        val bn = if (b is CellVal.Num) b.v else (b as? CellVal.Str)?.v?.let(::parseNum)
        if (an != null && bn != null) return an.compareTo(bn)
        return a.display().lowercase(Locale.US).compareTo(b.display().lowercase(Locale.US))
    }

    private fun wildcardMatch(pat: String, text: String): Boolean {
        var pi = 0
        var ti = 0
        var starP = -1
        var starT = 0
        while (ti < text.length) {
            if (pi < pat.length && (pat[pi] == '?' || pat[pi] == text[ti])) {
                pi++; ti++
            } else if (pi < pat.length && pat[pi] == '*') {
                starP = pi; starT = ti; pi++
            } else if (starP != -1) {
                pi = starP + 1; starT++; ti = starT
            } else {
                return false
            }
        }
        while (pi < pat.length && pat[pi] == '*') pi++
        return pi == pat.length
    }

    private fun matchesCriteria(v: CellVal, crit: String): Boolean {
        val trimmed = crit.trim()
        val ops = listOf("<=", ">=", "<>", "<", ">", "=")
        for (op in ops) {
            if (trimmed.startsWith(op)) {
                val rhsRaw = trimmed.substring(op.length).trim()
                val rhs: CellVal = parseNum(rhsRaw)?.let { CellVal.Num(it) } ?: CellVal.Str(rhsRaw)
                val cmp = compareCellVals(v, rhs)
                return when (op) {
                    "<=" -> cmp <= 0
                    ">=" -> cmp >= 0
                    "<>" -> cmp != 0
                    "<" -> cmp < 0
                    ">" -> cmp > 0
                    else -> cmp == 0
                }
            }
        }
        if (trimmed.contains('*') || trimmed.contains('?')) {
            return wildcardMatch(trimmed.lowercase(Locale.US), v.display().lowercase(Locale.US))
        }
        val rhs: CellVal = parseNum(trimmed)?.let { CellVal.Num(it) } ?: CellVal.Str(trimmed)
        return compareCellVals(v, rhs) == 0
    }

    private fun parseDateParts(s: String): Triple<Int, Int, Int>? {
        val m = Regex("""(\d{4})[-/](\d{1,2})[-/](\d{1,2})""").find(s.trim()) ?: return null
        return Triple(m.groupValues[1].toInt(), m.groupValues[2].toInt(), m.groupValues[3].toInt())
    }

    private fun parseDateEpochDays(s: String): Long? {
        val (y, m, d) = parseDateParts(s) ?: return null
        val cal = Calendar.getInstance().apply {
            clear()
            set(y, m - 1, d)
        }
        return cal.timeInMillis / 86_400_000L
    }
}

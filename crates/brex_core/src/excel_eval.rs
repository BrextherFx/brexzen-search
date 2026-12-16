//! Pure-Rust Excel formula tokenizer, recursive-descent evaluator, and function catalog.
//! Evaluates missing cached formula results inside workbooks and powers the live `fx` evaluator.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::documents::DocumentSheet;

const MAX_EVAL_DEPTH: usize = 32;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExcelFunctionDef {
    pub name: &'static str,
    pub category: &'static str,
    pub syntax: &'static str,
    pub summary: &'static str,
    pub example: &'static str,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub enum CellVal {
    Empty,
    Number(f64),
    Text(String),
    Bool(bool),
    Error(String),
}

impl CellVal {
    fn from_raw(raw: &str) -> Self {
        let tr = raw.trim();
        if tr.is_empty() {
            return Self::Empty;
        }
        if tr.starts_with('#') && (tr == "#N/A" || tr.ends_with('!') || tr.ends_with('?')) {
            return Self::Error(tr.to_string());
        }
        if tr.eq_ignore_ascii_case("TRUE") {
            return Self::Bool(true);
        }
        if tr.eq_ignore_ascii_case("FALSE") {
            return Self::Bool(false);
        }
        let num_clean = tr.replace(',', "");
        if let Ok(n) = num_clean.parse::<f64>() {
            if n.is_finite() {
                return Self::Number(n);
            }
        }
        if let Some(stripped) = tr.strip_suffix('%') {
            if let Ok(n) = stripped.replace(',', "").parse::<f64>() {
                if n.is_finite() {
                    return Self::Number(n / 100.0);
                }
            }
        }
        Self::Text(raw.to_string())
    }

    pub fn as_number(&self) -> Option<f64> {
        match self {
            Self::Number(n) => Some(*n),
            Self::Bool(b) => Some(if *b { 1.0 } else { 0.0 }),
            Self::Empty => Some(0.0),
            Self::Text(s) => s.trim().replace(',', "").parse::<f64>().ok(),
            Self::Error(_) => None,
        }
    }

    pub fn as_strict_number(&self) -> Option<f64> {
        match self {
            Self::Number(n) => Some(*n),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Result<bool, String> {
        match self {
            Self::Bool(b) => Ok(*b),
            Self::Number(n) => Ok(*n != 0.0),
            Self::Empty => Ok(false),
            Self::Text(s) => {
                if s.eq_ignore_ascii_case("TRUE") {
                    Ok(true)
                } else if s.eq_ignore_ascii_case("FALSE") {
                    Ok(false)
                } else {
                    Err("#VALUE!".into())
                }
            }
            Self::Error(e) => Err(e.clone()),
        }
    }

    pub fn display(&self) -> String {
        match self {
            Self::Empty => String::new(),
            Self::Number(n) => {
                if n.fract().abs() < 1e-9 && n.abs() < 1e14 {
                    format!("{:.0}", n)
                } else {
                    let s = format!("{:.8}", n);
                    s.trim_end_matches('0').trim_end_matches('.').to_string()
                }
            }
            Self::Text(s) => s.clone(),
            Self::Bool(b) => if *b { "TRUE" } else { "FALSE" }.to_string(),
            Self::Error(e) => e.clone(),
        }
    }
}

pub fn function_catalog() -> &'static [ExcelFunctionDef] {
    &CATALOG
}

/// Evaluates missing or uncached formula cells across all sheets in place.
pub fn populate_missing_formula_values(sheets: &mut [DocumentSheet]) {
    let sheet_count = sheets.len();
    for s_idx in 0..sheet_count {
        let formula_keys: Vec<(usize, usize, String)> = sheets[s_idx]
            .formulas
            .iter()
            .filter_map(|(k, formula)| {
                let (r_str, c_str) = k.split_once(',')?;
                let r = r_str.parse::<usize>().ok()?;
                let c = c_str.parse::<usize>().ok()?;
                Some((r, c, formula.clone()))
            })
            .collect();

        for (r, c, formula) in formula_keys {
            let needs_eval = sheets[s_idx]
                .rows
                .get(r)
                .and_then(|row| row.get(c))
                .map(|v| v.trim().is_empty())
                .unwrap_or(true);
            if !needs_eval {
                continue;
            }
            if let Ok(result) = evaluate_formula(&formula, sheets, s_idx, r, c) {
                if r < sheets[s_idx].rows.len() && c < sheets[s_idx].rows[r].len() {
                    sheets[s_idx].rows[r][c] = result;
                }
            }
        }
    }
}

/// Evaluates any Excel formula expression (with or without leading `=`) against loaded sheets.
pub fn evaluate_formula(
    raw_formula: &str,
    sheets: &[DocumentSheet],
    active_sheet: usize,
    origin_row: usize,
    origin_col: usize,
) -> Result<String, String> {
    let trimmed = raw_formula.trim();
    let expr = trimmed.strip_prefix('=').unwrap_or(trimmed).trim();
    if expr.is_empty() {
        return Ok(String::new());
    }
    let tokens = tokenize(expr)?;
    let mut ctx = EvalCtx {
        sheets,
        cache: HashMap::new(),
        visiting: HashSet::from([(active_sheet, origin_row, origin_col)]),
    };
    let mut p = Parser {
        tokens: &tokens,
        pos: 0,
        active_sheet,
    };
    let val = p.parse_comparison(&mut ctx, 0)?;
    if p.pos < p.tokens.len() {
        return Err("#ERROR!".into());
    }
    Ok(val.display())
}

#[derive(Debug, Clone)]
enum Tok {
    Num(f64),
    Str(String),
    Bool(bool),
    Ident(String),
    SheetPrefix(String),
    Op(String),
    LParen,
    RParen,
    Comma,
    Colon,
    Percent,
}

fn tokenize(src: &str) -> Result<Vec<Tok>, String> {
    let bytes: Vec<char> = src.chars().collect();
    let mut i = 0usize;
    let mut out = Vec::new();
    while i < bytes.len() {
        let ch = bytes[i];
        if ch.is_whitespace() {
            i += 1;
            continue;
        }
        match ch {
            '(' => {
                out.push(Tok::LParen);
                i += 1;
            }
            ')' => {
                out.push(Tok::RParen);
                i += 1;
            }
            ',' | ';' => {
                out.push(Tok::Comma);
                i += 1;
            }
            ':' => {
                out.push(Tok::Colon);
                i += 1;
            }
            '%' => {
                out.push(Tok::Percent);
                i += 1;
            }
            '+' | '-' | '*' | '/' | '^' | '&' | '=' => {
                out.push(Tok::Op(ch.to_string()));
                i += 1;
            }
            '<' | '>' => {
                let mut op = ch.to_string();
                if i + 1 < bytes.len() && (bytes[i + 1] == '=' || (ch == '<' && bytes[i + 1] == '>')) {
                    op.push(bytes[i + 1]);
                    i += 2;
                } else {
                    i += 1;
                }
                out.push(Tok::Op(op));
            }
            '"' => {
                i += 1;
                let mut s = String::new();
                while i < bytes.len() {
                    if bytes[i] == '"' {
                        if i + 1 < bytes.len() && bytes[i + 1] == '"' {
                            s.push('"');
                            i += 2;
                            continue;
                        }
                        i += 1;
                        break;
                    }
                    s.push(bytes[i]);
                    i += 1;
                }
                out.push(Tok::Str(s));
            }
            '\'' => {
                i += 1;
                let mut name = String::new();
                while i < bytes.len() {
                    if bytes[i] == '\'' {
                        if i + 1 < bytes.len() && bytes[i + 1] == '\'' {
                            name.push('\'');
                            i += 2;
                            continue;
                        }
                        i += 1;
                        break;
                    }
                    name.push(bytes[i]);
                    i += 1;
                }
                if i < bytes.len() && bytes[i] == '!' {
                    i += 1;
                    out.push(Tok::SheetPrefix(name));
                } else {
                    out.push(Tok::Ident(name));
                }
            }
            c if c.is_ascii_digit() || c == '.' => {
                let start = i;
                while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == '.') {
                    i += 1;
                }
                if i < bytes.len() && (bytes[i] == 'e' || bytes[i] == 'E') {
                    let save = i;
                    i += 1;
                    if i < bytes.len() && (bytes[i] == '+' || bytes[i] == '-') {
                        i += 1;
                    }
                    if i < bytes.len() && bytes[i].is_ascii_digit() {
                        while i < bytes.len() && bytes[i].is_ascii_digit() {
                            i += 1;
                        }
                    } else {
                        i = save;
                    }
                }
                let s: String = bytes[start..i].iter().collect();
                let n = s.parse::<f64>().map_err(|_| "#VALUE!".to_string())?;
                out.push(Tok::Num(n));
            }
            c if c.is_ascii_alphabetic() || c == '$' || c == '_' => {
                let start = i;
                while i < bytes.len()
                    && (bytes[i].is_ascii_alphanumeric() || bytes[i] == '_' || bytes[i] == '$' || bytes[i] == '.')
                {
                    i += 1;
                }
                let word: String = bytes[start..i].iter().collect();
                if i < bytes.len() && bytes[i] == '!' {
                    i += 1;
                    out.push(Tok::SheetPrefix(word));
                } else if word.eq_ignore_ascii_case("TRUE") {
                    out.push(Tok::Bool(true));
                } else if word.eq_ignore_ascii_case("FALSE") {
                    out.push(Tok::Bool(false));
                } else {
                    out.push(Tok::Ident(word));
                }
            }
            _ => return Err("#NAME?".into()),
        }
    }
    Ok(out)
}

#[derive(Debug, Clone)]
enum ArgVal {
    Scalar(CellVal),
    Range { sheet: usize, r1: usize, c1: usize, r2: usize, c2: usize },
}

impl ArgVal {
    fn into_scalar(self, ctx: &mut EvalCtx<'_>, depth: usize) -> Result<CellVal, String> {
        match self {
            Self::Scalar(v) => Ok(v),
            Self::Range { sheet, r1, c1, .. } => Ok(ctx.eval_cell(sheet, r1, c1, depth)),
        }
    }

    fn flatten_values(&self, ctx: &mut EvalCtx<'_>, depth: usize) -> Vec<CellVal> {
        match self {
            Self::Scalar(v) => vec![v.clone()],
            Self::Range { sheet, r1, c1, r2, c2 } => {
                let mut out = Vec::with_capacity((r2 - r1 + 1).min(500) * (c2 - c1 + 1).min(50));
                for r in *r1..=(*r2).min(r1 + 4000) {
                    for c in *c1..=(*c2).min(c1 + 100) {
                        out.push(ctx.eval_cell(*sheet, r, c, depth));
                    }
                }
                out
            }
        }
    }
}

struct EvalCtx<'a> {
    sheets: &'a [DocumentSheet],
    cache: HashMap<(usize, usize, usize), CellVal>,
    visiting: HashSet<(usize, usize, usize)>,
}

impl<'a> EvalCtx<'a> {
    fn resolve_sheet(&self, name: &str, _fallback: usize) -> Option<usize> {
        if let Some(idx) = self.sheets.iter().position(|s| s.name.eq_ignore_ascii_case(name)) {
            return Some(idx);
        }
        None
    }

    fn eval_cell(&mut self, sheet: usize, r: usize, c: usize, depth: usize) -> CellVal {
        if depth > MAX_EVAL_DEPTH {
            return CellVal::Error("#REF!".into());
        }
        let key = (sheet, r, c);
        if let Some(cached) = self.cache.get(&key) {
            return cached.clone();
        }
        let Some(sh) = self.sheets.get(sheet) else {
            return CellVal::Error("#REF!".into());
        };
        let raw = sh
            .rows
            .get(r)
            .and_then(|row| row.get(c))
            .map(|s| s.as_str())
            .unwrap_or("");
        if !raw.trim().is_empty() {
            let v = CellVal::from_raw(raw);
            self.cache.insert(key, v.clone());
            return v;
        }
        let formula_key = format!("{r},{c}");
        let Some(formula) = sh.formulas.get(&formula_key) else {
            self.cache.insert(key, CellVal::Empty);
            return CellVal::Empty;
        };
        if !self.visiting.insert(key) {
            return CellVal::Error("#REF!".into());
        }
        let stripped = formula.trim().strip_prefix('=').unwrap_or(formula).trim();
        let res = match tokenize(stripped) {
            Ok(tokens) => {
                let mut p = Parser {
                    tokens: &tokens,
                    pos: 0,
                    active_sheet: sheet,
                };
                p.parse_comparison(self, depth + 1)
                    .unwrap_or_else(CellVal::Error)
            }
            Err(e) => CellVal::Error(e),
        };
        self.visiting.remove(&key);
        self.cache.insert(key, res.clone());
        res
    }
}

fn parse_cell_coord(ident: &str) -> Option<(usize, usize)> {
    let clean = ident.replace('$', "");
    let split = clean.find(|c: char| c.is_ascii_digit())?;
    if split == 0 {
        return None;
    }
    let col_str = &clean[..split];
    let row_str = &clean[split..];
    if !col_str.chars().all(|c| c.is_ascii_alphabetic())
        || !row_str.chars().all(|c| c.is_ascii_digit())
    {
        return None;
    }
    let mut col: usize = 0;
    for ch in col_str.bytes() {
        col = col * 26 + ((ch.to_ascii_uppercase() - b'A') as usize + 1);
    }
    let row = row_str.parse::<usize>().ok()?;
    if col == 0 || row == 0 {
        return None;
    }
    Some((row - 1, col - 1))
}

struct Parser<'a> {
    tokens: &'a [Tok],
    pos: usize,
    active_sheet: usize,
}

impl<'a> Parser<'a> {
    fn peek(&self) -> Option<&Tok> {
        self.tokens.get(self.pos)
    }

    fn parse_comparison(&mut self, ctx: &mut EvalCtx<'_>, depth: usize) -> Result<CellVal, String> {
        let mut left = self.parse_concat(ctx, depth)?;
        while let Some(Tok::Op(op)) = self.peek() {
            if !matches!(op.as_str(), "=" | "<>" | "<" | "<=" | ">" | ">=") {
                break;
            }
            let op = op.clone();
            self.pos += 1;
            let right = self.parse_concat(ctx, depth)?;
            if let CellVal::Error(e) = left {
                left = CellVal::Error(e);
                continue;
            }
            if let CellVal::Error(e) = right {
                left = CellVal::Error(e);
                continue;
            }
            match compare_vals(&left, &right) {
                Ok(cmp) => {
                    let res = match op.as_str() {
                        "=" => cmp == 0,
                        "<>" => cmp != 0,
                        "<" => cmp < 0,
                        "<=" => cmp <= 0,
                        ">" => cmp > 0,
                        ">=" => cmp >= 0,
                        _ => false,
                    };
                    left = CellVal::Bool(res);
                }
                Err(e) => left = CellVal::Error(e),
            }
        }
        Ok(left)
    }

    fn parse_concat(&mut self, ctx: &mut EvalCtx<'_>, depth: usize) -> Result<CellVal, String> {
        let mut left = self.parse_add(ctx, depth)?;
        while matches!(self.peek(), Some(Tok::Op(s)) if s == "&") {
            self.pos += 1;
            let right = self.parse_add(ctx, depth)?;
            if let CellVal::Error(e) = left {
                left = CellVal::Error(e);
                continue;
            }
            if let CellVal::Error(e) = right {
                left = CellVal::Error(e);
                continue;
            }
            left = CellVal::Text(format!("{}{}", left.display(), right.display()));
        }
        Ok(left)
    }

    fn parse_add(&mut self, ctx: &mut EvalCtx<'_>, depth: usize) -> Result<CellVal, String> {
        let mut left = self.parse_mul(ctx, depth)?;
        while let Some(Tok::Op(op)) = self.peek() {
            if op != "+" && op != "-" {
                break;
            }
            let op = op.clone();
            self.pos += 1;
            let right = self.parse_mul(ctx, depth)?;
            left = match num_pair_or_err(&left, &right) {
                Ok((a, b)) => CellVal::Number(if op == "+" { a + b } else { a - b }),
                Err(err) => err,
            };
        }
        Ok(left)
    }

    fn parse_mul(&mut self, ctx: &mut EvalCtx<'_>, depth: usize) -> Result<CellVal, String> {
        let mut left = self.parse_power(ctx, depth)?;
        while let Some(Tok::Op(op)) = self.peek() {
            if op != "*" && op != "/" {
                break;
            }
            let op = op.clone();
            self.pos += 1;
            let right = self.parse_power(ctx, depth)?;
            left = match num_pair_or_err(&left, &right) {
                Ok((_, b)) if op == "/" && b == 0.0 => CellVal::Error("#DIV/0!".into()),
                Ok((a, b)) => CellVal::Number(if op == "*" { a * b } else { a / b }),
                Err(err) => err,
            };
        }
        Ok(left)
    }

    fn parse_power(&mut self, ctx: &mut EvalCtx<'_>, depth: usize) -> Result<CellVal, String> {
        let left = self.parse_unary(ctx, depth)?;
        if matches!(self.peek(), Some(Tok::Op(s)) if s == "^") {
            self.pos += 1;
            let right = self.parse_power(ctx, depth)?;
            return Ok(match num_pair_or_err(&left, &right) {
                Ok((a, b)) => CellVal::Number(a.powf(b)),
                Err(err) => err,
            });
        }
        Ok(left)
    }

    fn parse_unary(&mut self, ctx: &mut EvalCtx<'_>, depth: usize) -> Result<CellVal, String> {
        if let Some(Tok::Op(op)) = self.peek() {
            if op == "+" || op == "-" {
                let op = op.clone();
                self.pos += 1;
                let inner = self.parse_unary(ctx, depth)?;
                if let CellVal::Error(e) = inner {
                    return Ok(CellVal::Error(e));
                }
                return Ok(match require_num(&inner) {
                    Ok(n) => CellVal::Number(if op == "-" { -n } else { n }),
                    Err(e) => CellVal::Error(e),
                });
            }
        }
        let mut val = self.parse_primary(ctx, depth)?;
        while matches!(self.peek(), Some(Tok::Percent)) {
            self.pos += 1;
            if let CellVal::Error(e) = &val {
                val = CellVal::Error(e.clone());
                continue;
            }
            val = match require_num(&val) {
                Ok(n) => CellVal::Number(n / 100.0),
                Err(e) => CellVal::Error(e),
            };
        }
        Ok(val)
    }

    fn parse_primary(&mut self, ctx: &mut EvalCtx<'_>, depth: usize) -> Result<CellVal, String> {
        match self.parse_arg_or_expr(ctx, depth)? {
            ArgVal::Scalar(v) => Ok(v),
            ArgVal::Range { sheet, r1, c1, .. } => Ok(ctx.eval_cell(sheet, r1, c1, depth)),
        }
    }

    fn parse_arg_or_expr(&mut self, ctx: &mut EvalCtx<'_>, depth: usize) -> Result<ArgVal, String> {
        let Some(tok) = self.peek().cloned() else {
            return Err("#VALUE!".into());
        };
        match tok {
            Tok::Num(n) => {
                self.pos += 1;
                Ok(ArgVal::Scalar(CellVal::Number(n)))
            }
            Tok::Str(s) => {
                self.pos += 1;
                Ok(ArgVal::Scalar(CellVal::Text(s)))
            }
            Tok::Bool(b) => {
                self.pos += 1;
                Ok(ArgVal::Scalar(CellVal::Bool(b)))
            }
            Tok::LParen => {
                self.pos += 1;
                let v = self.parse_comparison(ctx, depth)?;
                if matches!(self.peek(), Some(Tok::RParen)) {
                    self.pos += 1;
                }
                Ok(ArgVal::Scalar(v))
            }
            Tok::SheetPrefix(sheet_name) => {
                self.pos += 1;
                let Some(sh) = ctx.resolve_sheet(&sheet_name, self.active_sheet) else {
                    return Err("#REF!".into());
                };
                self.parse_ref_on_sheet(sh, ctx, depth)
            }
            Tok::Ident(name) => {
                if matches!(self.tokens.get(self.pos + 1), Some(Tok::LParen)) {
                    self.pos += 2;
                    let mut args = Vec::new();
                    if !matches!(self.peek(), Some(Tok::RParen)) {
                        loop {
                            args.push(self.parse_fn_arg(ctx, depth)?);
                            if matches!(self.peek(), Some(Tok::Comma)) {
                                self.pos += 1;
                            } else {
                                break;
                            }
                        }
                    }
                    if matches!(self.peek(), Some(Tok::RParen)) {
                        self.pos += 1;
                    }
                    let res = call_excel_fn(&name, args, ctx, self.active_sheet, depth);
                    return Ok(ArgVal::Scalar(res));
                }
                self.parse_ref_on_sheet(self.active_sheet, ctx, depth)
            }
            _ => Err("#VALUE!".into()),
        }
    }

    fn parse_fn_arg(&mut self, ctx: &mut EvalCtx<'_>, depth: usize) -> Result<ArgVal, String> {
        let save = self.pos;
        if let Some(Tok::SheetPrefix(_)) | Some(Tok::Ident(_)) = self.peek() {
            let is_range = matches!(
                self.tokens.get(self.pos + 1),
                Some(Tok::Colon)
            ) || (matches!(self.peek(), Some(Tok::SheetPrefix(_)))
                && matches!(self.tokens.get(self.pos + 2), Some(Tok::Colon)));
            if is_range {
                return self.parse_arg_or_expr(ctx, depth);
            }
            // Also check single standalone cell reference passed to lookup/ROW/COLUMN
            let next_after = if matches!(self.peek(), Some(Tok::SheetPrefix(_))) {
                self.tokens.get(self.pos + 2)
            } else {
                self.tokens.get(self.pos + 1)
            };
            if matches!(next_after, Some(Tok::Comma) | Some(Tok::RParen)) {
                if let Ok(arg @ ArgVal::Range { .. }) = self.parse_arg_or_expr(ctx, depth) {
                    return Ok(arg);
                }
                self.pos = save;
            }
        }
        Ok(ArgVal::Scalar(self.parse_comparison(ctx, depth)?))
    }

    fn parse_ref_on_sheet(
        &mut self,
        sheet: usize,
        ctx: &mut EvalCtx<'_>,
        depth: usize,
    ) -> Result<ArgVal, String> {
        let Some(Tok::Ident(cell1)) = self.peek().cloned() else {
            return Ok(ArgVal::Scalar(CellVal::Error("#NAME?".into())));
        };
        let Some((r1, c1)) = parse_cell_coord(&cell1) else {
            self.pos += 1;
            return Ok(ArgVal::Scalar(CellVal::Error("#NAME?".into())));
        };
        self.pos += 1;
        if matches!(self.peek(), Some(Tok::Colon)) {
            self.pos += 1;
            let Some(Tok::Ident(cell2)) = self.peek().cloned() else {
                return Ok(ArgVal::Scalar(CellVal::Error("#REF!".into())));
            };
            let Some((r2, c2)) = parse_cell_coord(&cell2) else {
                self.pos += 1;
                return Ok(ArgVal::Scalar(CellVal::Error("#REF!".into())));
            };
            self.pos += 1;
            return Ok(ArgVal::Range {
                sheet,
                r1: r1.min(r2),
                c1: c1.min(c2),
                r2: r1.max(r2),
                c2: c1.max(c2),
            });
        }
        let val = ctx.eval_cell(sheet, r1, c1, depth);
        if matches!(
            self.peek(),
            Some(Tok::Comma) | Some(Tok::RParen) | None
        ) {
            return Ok(ArgVal::Range {
                sheet,
                r1,
                c1,
                r2: r1,
                c2: c1,
            });
        }
        Ok(ArgVal::Scalar(val))
    }
}

fn num_pair_or_err(left: &CellVal, right: &CellVal) -> Result<(f64, f64), CellVal> {
    if let CellVal::Error(e) = left {
        return Err(CellVal::Error(e.clone()));
    }
    if let CellVal::Error(e) = right {
        return Err(CellVal::Error(e.clone()));
    }
    match (require_num(left), require_num(right)) {
        (Ok(a), Ok(b)) => Ok((a, b)),
        (Err(e), _) | (_, Err(e)) => Err(CellVal::Error(e)),
    }
}

fn require_num(v: &CellVal) -> Result<f64, String> {
    if let CellVal::Error(e) = v {
        return Err(e.clone());
    }
    v.as_number().ok_or_else(|| "#VALUE!".to_string())
}

fn compare_vals(a: &CellVal, b: &CellVal) -> Result<i32, String> {
    if let CellVal::Error(e) = a {
        return Err(e.clone());
    }
    if let CellVal::Error(e) = b {
        return Err(e.clone());
    }
    match (a, b) {
        (CellVal::Number(x), CellVal::Number(y)) => {
            Ok(if (x - y).abs() < 1e-12 { 0 } else if x < y { -1 } else { 1 })
        }
        (CellVal::Bool(x), CellVal::Bool(y)) => Ok(x.cmp(y) as i32),
        _ => {
            let sa = a.display().to_lowercase();
            let sb = b.display().to_lowercase();
            if sa == sb {
                Ok(0)
            } else if sa < sb {
                Ok(-1)
            } else {
                Ok(1)
            }
        }
    }
}

fn matches_criteria(val: &CellVal, criteria: &CellVal) -> bool {
    let crit = criteria.display();
    let tr = crit.trim();
    for op in [">=", "<=", "<>", ">", "<", "="] {
        if let Some(rest) = tr.strip_prefix(op) {
            let target = CellVal::from_raw(rest);
            let cmp = compare_vals(val, &target).unwrap_or(1);
            return match op {
                ">=" => cmp >= 0,
                "<=" => cmp <= 0,
                "<>" => cmp != 0,
                ">" => cmp > 0,
                "<" => cmp < 0,
                "=" => cmp == 0,
                _ => false,
            };
        }
    }
    if tr.contains('*') || tr.contains('?') {
        return wildcard_match(&tr.to_lowercase(), &val.display().to_lowercase());
    }
    compare_vals(val, criteria).map(|c| c == 0).unwrap_or(false)
}

fn wildcard_match(pat: &str, text: &str) -> bool {
    let p: Vec<char> = pat.chars().collect();
    let t: Vec<char> = text.chars().collect();
    let (mut pi, mut ti) = (0usize, 0usize);
    let (mut star_p, mut star_t) = (None, 0usize);
    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star_p = Some(pi);
            star_t = ti;
            pi += 1;
        } else if let Some(sp) = star_p {
            pi = sp + 1;
            star_t += 1;
            ti = star_t;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

fn collect_numbers(args: &[ArgVal], ctx: &mut EvalCtx<'_>, depth: usize) -> Vec<f64> {
    let mut out = Vec::new();
    for a in args {
        match a {
            ArgVal::Scalar(v) => {
                if let Some(n) = v.as_number() {
                    out.push(n);
                }
            }
            ArgVal::Range { .. } => {
                for v in a.flatten_values(ctx, depth) {
                    if let Some(n) = v.as_strict_number() {
                        out.push(n);
                    }
                }
            }
        }
    }
    out
}

fn scalar_at(args: &[ArgVal], idx: usize, ctx: &mut EvalCtx<'_>, depth: usize) -> Result<CellVal, String> {
    let Some(a) = args.get(idx) else {
        return Err("#VALUE!".into());
    };
    a.clone().into_scalar(ctx, depth)
}

fn num_at(args: &[ArgVal], idx: usize, ctx: &mut EvalCtx<'_>, depth: usize) -> Result<f64, String> {
    let v = scalar_at(args, idx, ctx, depth)?;
    require_num(&v)
}

fn call_excel_fn(
    raw_name: &str,
    args: Vec<ArgVal>,
    ctx: &mut EvalCtx<'_>,
    active_sheet: usize,
    depth: usize,
) -> CellVal {
    let fn_name = raw_name.to_ascii_uppercase();
    let res: Result<CellVal, String> = (|| {
        match fn_name.as_str() {
            // --- MATH & TRIG ---
            "SUM" => Ok(CellVal::Number(collect_numbers(&args, ctx, depth).iter().sum())),
            "PRODUCT" => {
                let nums = collect_numbers(&args, ctx, depth);
                Ok(CellVal::Number(if nums.is_empty() { 0.0 } else { nums.iter().product() }))
            }
            "AVERAGE" => {
                let nums = collect_numbers(&args, ctx, depth);
                if nums.is_empty() {
                    return Err("#DIV/0!".into());
                }
                Ok(CellVal::Number(nums.iter().sum::<f64>() / nums.len() as f64))
            }
            "SUMIF" => {
                let range_vals = args.first().ok_or("#VALUE!")?.flatten_values(ctx, depth);
                let crit = scalar_at(&args, 1, ctx, depth)?;
                let sum_vals = if args.len() > 2 {
                    args[2].flatten_values(ctx, depth)
                } else {
                    range_vals.clone()
                };
                let mut total = 0.0;
                for (idx, v) in range_vals.iter().enumerate() {
                    if matches_criteria(v, &crit) {
                        if let Some(sv) = sum_vals.get(idx).and_then(|x| x.as_number()) {
                            total += sv;
                        }
                    }
                }
                Ok(CellVal::Number(total))
            }
            "AVERAGEIF" => {
                let range_vals = args.first().ok_or("#VALUE!")?.flatten_values(ctx, depth);
                let crit = scalar_at(&args, 1, ctx, depth)?;
                let sum_vals = if args.len() > 2 {
                    args[2].flatten_values(ctx, depth)
                } else {
                    range_vals.clone()
                };
                let (mut total, mut cnt) = (0.0, 0usize);
                for (idx, v) in range_vals.iter().enumerate() {
                    if matches_criteria(v, &crit) {
                        if let Some(sv) = sum_vals.get(idx).and_then(|x| x.as_strict_number()) {
                            total += sv;
                            cnt += 1;
                        }
                    }
                }
                if cnt == 0 {
                    return Err("#DIV/0!".into());
                }
                Ok(CellVal::Number(total / cnt as f64))
            }
            "SUMIFS" => {
                if args.len() < 3 || args.len() % 2 == 0 {
                    return Err("#VALUE!".into());
                }
                let sum_vals = args[0].flatten_values(ctx, depth);
                let mut pairs = Vec::new();
                for pair in args[1..].chunks_exact(2) {
                    let r = pair[0].flatten_values(ctx, depth);
                    let c = pair[1].clone().into_scalar(ctx, depth)?;
                    pairs.push((r, c));
                }
                let mut total = 0.0;
                for (idx, sv) in sum_vals.iter().enumerate() {
                    let ok = pairs.iter().all(|(r, c)| r.get(idx).map(|v| matches_criteria(v, c)).unwrap_or(false));
                    if ok {
                        if let Some(n) = sv.as_strict_number() {
                            total += n;
                        }
                    }
                }
                Ok(CellVal::Number(total))
            }
            "SUMPRODUCT" => {
                if args.is_empty() {
                    return Err("#VALUE!".into());
                }
                let arrays: Vec<Vec<f64>> = args
                    .iter()
                    .map(|a| {
                        a.flatten_values(ctx, depth)
                            .into_iter()
                            .map(|v| v.as_strict_number().unwrap_or(0.0))
                            .collect()
                    })
                    .collect();
                let len = arrays.iter().map(|a| a.len()).min().unwrap_or(0);
                let mut total = 0.0;
                for i in 0..len {
                    let mut prod = 1.0;
                    for a in &arrays {
                        prod *= a[i];
                    }
                    total += prod;
                }
                Ok(CellVal::Number(total))
            }
            "ROUND" => {
                let n = num_at(&args, 0, ctx, depth)?;
                let digits = num_at(&args, 1, ctx, depth).unwrap_or(0.0) as i32;
                let factor = 10f64.powi(digits);
                Ok(CellVal::Number((n * factor).round() / factor))
            }
            "ROUNDUP" => {
                let n = num_at(&args, 0, ctx, depth)?;
                let digits = num_at(&args, 1, ctx, depth).unwrap_or(0.0) as i32;
                let factor = 10f64.powi(digits);
                let r = if n >= 0.0 { (n * factor).ceil() } else { (n * factor).floor() };
                Ok(CellVal::Number(r / factor))
            }
            "ROUNDDOWN" | "TRUNC" => {
                let n = num_at(&args, 0, ctx, depth)?;
                let digits = num_at(&args, 1, ctx, depth).unwrap_or(0.0) as i32;
                let factor = 10f64.powi(digits);
                Ok(CellVal::Number((n * factor).trunc() / factor))
            }
            "INT" => Ok(CellVal::Number(num_at(&args, 0, ctx, depth)?.floor())),
            "ABS" => Ok(CellVal::Number(num_at(&args, 0, ctx, depth)?.abs())),
            "SIGN" => {
                let n = num_at(&args, 0, ctx, depth)?;
                Ok(CellVal::Number(if n > 0.0 { 1.0 } else if n < 0.0 { -1.0 } else { 0.0 }))
            }
            "SQRT" => {
                let n = num_at(&args, 0, ctx, depth)?;
                if n < 0.0 { Err("#NUM!".into()) } else { Ok(CellVal::Number(n.sqrt())) }
            }
            "POWER" => Ok(CellVal::Number(num_at(&args, 0, ctx, depth)?.powf(num_at(&args, 1, ctx, depth)?))),
            "MOD" => {
                let a = num_at(&args, 0, ctx, depth)?;
                let b = num_at(&args, 1, ctx, depth)?;
                if b == 0.0 { Err("#DIV/0!".into()) } else { Ok(CellVal::Number(a - b * (a / b).floor())) }
            }
            "QUOTIENT" => {
                let a = num_at(&args, 0, ctx, depth)?;
                let b = num_at(&args, 1, ctx, depth)?;
                if b == 0.0 { Err("#DIV/0!".into()) } else { Ok(CellVal::Number((a / b).trunc())) }
            }
            "CEILING" => {
                let a = num_at(&args, 0, ctx, depth)?;
                let sig = num_at(&args, 1, ctx, depth).unwrap_or(1.0);
                if sig == 0.0 { Ok(CellVal::Number(0.0)) } else { Ok(CellVal::Number((a / sig).ceil() * sig)) }
            }
            "FLOOR" => {
                let a = num_at(&args, 0, ctx, depth)?;
                let sig = num_at(&args, 1, ctx, depth).unwrap_or(1.0);
                if sig == 0.0 { Err("#DIV/0!".into()) } else { Ok(CellVal::Number((a / sig).floor() * sig)) }
            }
            "PI" => Ok(CellVal::Number(std::f64::consts::PI)),
            "SIN" => Ok(CellVal::Number(num_at(&args, 0, ctx, depth)?.sin())),
            "COS" => Ok(CellVal::Number(num_at(&args, 0, ctx, depth)?.cos())),
            "TAN" => Ok(CellVal::Number(num_at(&args, 0, ctx, depth)?.tan())),
            "LN" => {
                let n = num_at(&args, 0, ctx, depth)?;
                if n <= 0.0 { Err("#NUM!".into()) } else { Ok(CellVal::Number(n.ln())) }
            }
            "LOG10" => {
                let n = num_at(&args, 0, ctx, depth)?;
                if n <= 0.0 { Err("#NUM!".into()) } else { Ok(CellVal::Number(n.log10())) }
            }
            "LOG" => {
                let n = num_at(&args, 0, ctx, depth)?;
                let base = num_at(&args, 1, ctx, depth).unwrap_or(10.0);
                if n <= 0.0 || base <= 0.0 || (base - 1.0).abs() < 1e-12 {
                    Err("#NUM!".into())
                } else {
                    Ok(CellVal::Number(n.log(base)))
                }
            }
            "EXP" => Ok(CellVal::Number(num_at(&args, 0, ctx, depth)?.exp())),

            // --- STATISTICAL ---
            "COUNT" => Ok(CellVal::Number(collect_numbers(&args, ctx, depth).len() as f64)),
            "COUNTA" => {
                let cnt = args
                    .iter()
                    .flat_map(|a| a.flatten_values(ctx, depth))
                    .filter(|v| !matches!(v, CellVal::Empty))
                    .count();
                Ok(CellVal::Number(cnt as f64))
            }
            "COUNTBLANK" => {
                let cnt = args
                    .iter()
                    .flat_map(|a| a.flatten_values(ctx, depth))
                    .filter(|v| matches!(v, CellVal::Empty) || matches!(v, CellVal::Text(s) if s.is_empty()))
                    .count();
                Ok(CellVal::Number(cnt as f64))
            }
            "COUNTIF" => {
                let vals = args.first().ok_or("#VALUE!")?.flatten_values(ctx, depth);
                let crit = scalar_at(&args, 1, ctx, depth)?;
                Ok(CellVal::Number(vals.iter().filter(|v| matches_criteria(v, &crit)).count() as f64))
            }
            "COUNTIFS" => {
                if args.len() < 2 || args.len() % 2 != 0 {
                    return Err("#VALUE!".into());
                }
                let mut pairs = Vec::new();
                for pair in args.chunks_exact(2) {
                    pairs.push((pair[0].flatten_values(ctx, depth), pair[1].clone().into_scalar(ctx, depth)?));
                }
                let len = pairs[0].0.len();
                let mut cnt = 0usize;
                for idx in 0..len {
                    if pairs.iter().all(|(r, c)| r.get(idx).map(|v| matches_criteria(v, c)).unwrap_or(false)) {
                        cnt += 1;
                    }
                }
                Ok(CellVal::Number(cnt as f64))
            }
            "MIN" => {
                let nums = collect_numbers(&args, ctx, depth);
                Ok(CellVal::Number(nums.into_iter().reduce(f64::min).unwrap_or(0.0)))
            }
            "MAX" => {
                let nums = collect_numbers(&args, ctx, depth);
                Ok(CellVal::Number(nums.into_iter().reduce(f64::max).unwrap_or(0.0)))
            }
            "MEDIAN" => {
                let mut nums = collect_numbers(&args, ctx, depth);
                if nums.is_empty() {
                    return Err("#NUM!".into());
                }
                nums.sort_by(|a, b| a.total_cmp(b));
                let m = nums.len() / 2;
                let res = if nums.len() % 2 == 1 { nums[m] } else { (nums[m - 1] + nums[m]) / 2.0 };
                Ok(CellVal::Number(res))
            }
            "LARGE" | "SMALL" => {
                let mut nums = args.first().ok_or("#VALUE!")?.flatten_values(ctx, depth)
                    .into_iter().filter_map(|v| v.as_strict_number()).collect::<Vec<_>>();
                let k = num_at(&args, 1, ctx, depth)? as usize;
                if k == 0 || k > nums.len() {
                    return Err("#NUM!".into());
                }
                nums.sort_by(|a, b| a.total_cmp(b));
                let val = if fn_name == "LARGE" { nums[nums.len() - k] } else { nums[k - 1] };
                Ok(CellVal::Number(val))
            }
            "STDEV" | "STDEV.S" | "STDEVP" | "STDEV.P" | "VAR" | "VAR.S" | "VARP" | "VAR.P" => {
                let nums = collect_numbers(&args, ctx, depth);
                let is_pop = fn_name.ends_with('P') || fn_name.ends_with(".P");
                if nums.len() < if is_pop { 1 } else { 2 } {
                    return Err("#DIV/0!".into());
                }
                let mean = nums.iter().sum::<f64>() / nums.len() as f64;
                let denom = (nums.len() - if is_pop { 0 } else { 1 }) as f64;
                let var = nums.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / denom;
                let out = if fn_name.starts_with("VAR") { var } else { var.sqrt() };
                Ok(CellVal::Number(out))
            }

            // --- LOGICAL ---
            "IF" => {
                let cond = scalar_at(&args, 0, ctx, depth)?.as_bool()?;
                if cond {
                    Ok(scalar_at(&args, 1, ctx, depth).unwrap_or(CellVal::Bool(true)))
                } else {
                    Ok(scalar_at(&args, 2, ctx, depth).unwrap_or(CellVal::Bool(false)))
                }
            }
            "IFS" => {
                for pair in args.chunks_exact(2) {
                    if pair[0].clone().into_scalar(ctx, depth)?.as_bool()? {
                        return pair[1].clone().into_scalar(ctx, depth);
                    }
                }
                Err("#N/A".into())
            }
            "SWITCH" => {
                let expr = scalar_at(&args, 0, ctx, depth)?;
                let mut i = 1;
                while i + 1 < args.len() {
                    let case_val = scalar_at(&args, i, ctx, depth)?;
                    if compare_vals(&expr, &case_val)? == 0 {
                        return scalar_at(&args, i + 1, ctx, depth);
                    }
                    i += 2;
                }
                if i < args.len() {
                    scalar_at(&args, i, ctx, depth)
                } else {
                    Err("#N/A".into())
                }
            }
            "AND" | "OR" | "XOR" => {
                let mut true_count = 0usize;
                let mut total = 0usize;
                for a in args {
                    for v in a.flatten_values(ctx, depth) {
                        if let Some(b) = match v {
                            CellVal::Empty => None,
                            _ => Some(v.as_bool()?),
                        } {
                            total += 1;
                            if b {
                                true_count += 1;
                            }
                        }
                    }
                }
                if total == 0 {
                    return Err("#VALUE!".into());
                }
                let out = match fn_name.as_str() {
                    "AND" => true_count == total,
                    "OR" => true_count > 0,
                    _ => true_count % 2 == 1,
                };
                Ok(CellVal::Bool(out))
            }
            "NOT" => Ok(CellVal::Bool(!scalar_at(&args, 0, ctx, depth)?.as_bool()?)),
            "IFERROR" => {
                let val = scalar_at(&args, 0, ctx, depth)?;
                if matches!(val, CellVal::Error(_)) {
                    Ok(scalar_at(&args, 1, ctx, depth).unwrap_or(CellVal::Empty))
                } else {
                    Ok(val)
                }
            }
            "IFNA" => {
                let val = scalar_at(&args, 0, ctx, depth)?;
                if matches!(val, CellVal::Error(ref s) if s == "#N/A") {
                    Ok(scalar_at(&args, 1, ctx, depth).unwrap_or(CellVal::Empty))
                } else {
                    Ok(val)
                }
            }

            // --- LOOKUP & REFERENCE ---
            "VLOOKUP" => {
                let key = scalar_at(&args, 0, ctx, depth)?;
                let Some(ArgVal::Range { sheet, r1, c1, r2, c2 }) = args.get(1) else {
                    return Err("#VALUE!".into());
                };
                let col_idx = num_at(&args, 2, ctx, depth)? as usize;
                let approx = args.get(3).and_then(|a| a.clone().into_scalar(ctx, depth).ok()).and_then(|v| v.as_bool().ok()).unwrap_or(true);
                if col_idx == 0 || c1 + col_idx - 1 > *c2 {
                    return Err("#REF!".into());
                }
                let target_c = c1 + col_idx - 1;
                let mut best_r = None;
                for r in *r1..=*r2 {
                    let v = ctx.eval_cell(*sheet, r, *c1, depth);
                    let cmp = compare_vals(&v, &key).unwrap_or(1);
                    if cmp == 0 {
                        return Ok(ctx.eval_cell(*sheet, r, target_c, depth));
                    }
                    if approx && cmp < 0 {
                        best_r = Some(r);
                    }
                }
                best_r.map(|r| ctx.eval_cell(*sheet, r, target_c, depth)).ok_or_else(|| "#N/A".into())
            }
            "HLOOKUP" => {
                let key = scalar_at(&args, 0, ctx, depth)?;
                let Some(ArgVal::Range { sheet, r1, c1, r2, c2 }) = args.get(1) else {
                    return Err("#VALUE!".into());
                };
                let row_idx = num_at(&args, 2, ctx, depth)? as usize;
                if row_idx == 0 || r1 + row_idx - 1 > *r2 {
                    return Err("#REF!".into());
                }
                let target_r = r1 + row_idx - 1;
                for c in *c1..=*c2 {
                    let v = ctx.eval_cell(*sheet, *r1, c, depth);
                    if compare_vals(&v, &key).unwrap_or(1) == 0 {
                        return Ok(ctx.eval_cell(*sheet, target_r, c, depth));
                    }
                }
                Err("#N/A".into())
            }
            "XLOOKUP" => {
                let key = scalar_at(&args, 0, ctx, depth)?;
                let lookup_vals = args.get(1).ok_or("#VALUE!")?.flatten_values(ctx, depth);
                let ret_vals = args.get(2).ok_or("#VALUE!")?.flatten_values(ctx, depth);
                for (i, v) in lookup_vals.iter().enumerate() {
                    if compare_vals(v, &key).unwrap_or(1) == 0 {
                        return Ok(ret_vals.get(i).cloned().unwrap_or(CellVal::Empty));
                    }
                }
                if args.len() > 3 {
                    scalar_at(&args, 3, ctx, depth)
                } else {
                    Err("#N/A".into())
                }
            }
            "INDEX" => {
                let Some(ArgVal::Range { sheet, r1, c1, r2, c2 }) = args.first() else {
                    return Err("#REF!".into());
                };
                let row_off = num_at(&args, 1, ctx, depth)? as usize;
                let col_off = args.get(2).and_then(|_| num_at(&args, 2, ctx, depth).ok()).unwrap_or(1.0) as usize;
                if row_off == 0 || col_off == 0 || r1 + row_off - 1 > *r2 || c1 + col_off - 1 > *c2 {
                    return Err("#REF!".into());
                }
                Ok(ctx.eval_cell(*sheet, r1 + row_off - 1, c1 + col_off - 1, depth))
            }
            "MATCH" => {
                let key = scalar_at(&args, 0, ctx, depth)?;
                let vals = args.get(1).ok_or("#VALUE!")?.flatten_values(ctx, depth);
                let match_type = num_at(&args, 2, ctx, depth).unwrap_or(1.0) as i32;
                for (i, v) in vals.iter().enumerate() {
                    let c = compare_vals(v, &key).unwrap_or(1);
                    if c == 0 {
                        return Ok(CellVal::Number((i + 1) as f64));
                    }
                    if match_type == 1 && c > 0 && i > 0 {
                        return Ok(CellVal::Number(i as f64));
                    }
                }
                Err("#N/A".into())
            }
            "ROW" => match args.first() {
                Some(ArgVal::Range { r1, .. }) => Ok(CellVal::Number((*r1 + 1) as f64)),
                _ => Ok(CellVal::Number(1.0)),
            },
            "COLUMN" => match args.first() {
                Some(ArgVal::Range { c1, .. }) => Ok(CellVal::Number((*c1 + 1) as f64)),
                _ => Ok(CellVal::Number(1.0)),
            },
            "ROWS" => match args.first() {
                Some(ArgVal::Range { r1, r2, .. }) => Ok(CellVal::Number((r2 - r1 + 1) as f64)),
                _ => Ok(CellVal::Number(1.0)),
            },
            "COLUMNS" => match args.first() {
                Some(ArgVal::Range { c1, c2, .. }) => Ok(CellVal::Number((c2 - c1 + 1) as f64)),
                _ => Ok(CellVal::Number(1.0)),
            },
            "CHOOSE" => {
                let idx = num_at(&args, 0, ctx, depth)? as usize;
                if idx == 0 || idx >= args.len() {
                    return Err("#VALUE!".into());
                }
                scalar_at(&args, idx, ctx, depth)
            }

            // --- TEXT ---
            "CONCAT" | "CONCATENATE" => {
                let mut s = String::new();
                for a in args {
                    for v in a.flatten_values(ctx, depth) {
                        s.push_str(&v.display());
                    }
                }
                Ok(CellVal::Text(s))
            }
            "TEXTJOIN" => {
                let delim = scalar_at(&args, 0, ctx, depth)?.display();
                let ignore_empty = scalar_at(&args, 1, ctx, depth)?.as_bool().unwrap_or(true);
                let mut parts = Vec::new();
                for a in args.iter().skip(2) {
                    for v in a.flatten_values(ctx, depth) {
                        let s = v.display();
                        if !ignore_empty || !s.is_empty() {
                            parts.push(s);
                        }
                    }
                }
                Ok(CellVal::Text(parts.join(&delim)))
            }
            "LEN" => Ok(CellVal::Number(scalar_at(&args, 0, ctx, depth)?.display().chars().count() as f64)),
            "LOWER" => Ok(CellVal::Text(scalar_at(&args, 0, ctx, depth)?.display().to_lowercase())),
            "UPPER" => Ok(CellVal::Text(scalar_at(&args, 0, ctx, depth)?.display().to_uppercase())),
            "PROPER" => {
                let src = scalar_at(&args, 0, ctx, depth)?.display();
                let mut out = String::with_capacity(src.len());
                let mut new_word = true;
                for c in src.chars() {
                    if c.is_alphabetic() {
                        if new_word {
                            out.extend(c.to_uppercase());
                            new_word = false;
                        } else {
                            out.extend(c.to_lowercase());
                        }
                    } else {
                        out.push(c);
                        new_word = true;
                    }
                }
                Ok(CellVal::Text(out))
            }
            "TRIM" => {
                let raw = scalar_at(&args, 0, ctx, depth)?.display();
                let words: Vec<&str> = raw.split_whitespace().collect();
                Ok(CellVal::Text(words.join(" ")))
            }
            "LEFT" => {
                let s = scalar_at(&args, 0, ctx, depth)?.display();
                let n = num_at(&args, 1, ctx, depth).unwrap_or(1.0).max(0.0) as usize;
                Ok(CellVal::Text(s.chars().take(n).collect()))
            }
            "RIGHT" => {
                let s: Vec<char> = scalar_at(&args, 0, ctx, depth)?.display().chars().collect();
                let n = num_at(&args, 1, ctx, depth).unwrap_or(1.0).max(0.0) as usize;
                let start = s.len().saturating_sub(n);
                Ok(CellVal::Text(s[start..].iter().collect()))
            }
            "MID" => {
                let s: Vec<char> = scalar_at(&args, 0, ctx, depth)?.display().chars().collect();
                let start = (num_at(&args, 1, ctx, depth)? as isize - 1).max(0) as usize;
                let len = num_at(&args, 2, ctx, depth)?.max(0.0) as usize;
                Ok(CellVal::Text(s.into_iter().skip(start).take(len).collect()))
            }
            "FIND" | "SEARCH" => {
                let needle = scalar_at(&args, 0, ctx, depth)?.display();
                let hay = scalar_at(&args, 1, ctx, depth)?.display();
                let start = (num_at(&args, 2, ctx, depth).unwrap_or(1.0) as isize - 1).max(0) as usize;
                let hay_slice: String = hay.chars().skip(start).collect();
                let found = if fn_name == "SEARCH" {
                    hay_slice.to_lowercase().find(&needle.to_lowercase())
                } else {
                    hay_slice.find(&needle)
                };
                match found {
                    Some(byte_idx) => {
                        let char_off = hay_slice[..byte_idx].chars().count();
                        Ok(CellVal::Number((start + char_off + 1) as f64))
                    }
                    None => Err("#VALUE!".into()),
                }
            }
            "SUBSTITUTE" => {
                let s = scalar_at(&args, 0, ctx, depth)?.display();
                let old = scalar_at(&args, 1, ctx, depth)?.display();
                let new = scalar_at(&args, 2, ctx, depth)?.display();
                Ok(CellVal::Text(if old.is_empty() { s } else { s.replace(&old, &new) }))
            }
            "REPLACE" => {
                let mut s: Vec<char> = scalar_at(&args, 0, ctx, depth)?.display().chars().collect();
                let start = (num_at(&args, 1, ctx, depth)? as usize).saturating_sub(1).min(s.len());
                let count = (num_at(&args, 2, ctx, depth)? as usize).min(s.len() - start);
                let rep: Vec<char> = scalar_at(&args, 3, ctx, depth)?.display().chars().collect();
                s.splice(start..start + count, rep);
                Ok(CellVal::Text(s.into_iter().collect()))
            }
            "REPT" => {
                let s = scalar_at(&args, 0, ctx, depth)?.display();
                let n = (num_at(&args, 1, ctx, depth)? as usize).min(500);
                Ok(CellVal::Text(s.repeat(n)))
            }
            "VALUE" => {
                let v = CellVal::from_raw(&scalar_at(&args, 0, ctx, depth)?.display());
                Ok(CellVal::Number(v.as_number().ok_or("#VALUE!")?))
            }
            "TEXT" => {
                let val = scalar_at(&args, 0, ctx, depth)?;
                let fmt = scalar_at(&args, 1, ctx, depth)?.display();
                if let Some(n) = val.as_number() {
                    if fmt.contains('%') {
                        return Ok(CellVal::Text(format!("{:.1}%", n * 100.0)));
                    }
                    let decimals = fmt.split('.').nth(1).map(|p| p.chars().filter(|c| *c == '0' || *c == '#').count()).unwrap_or(0);
                    let formatted = format!("{n:.prec$}", prec = decimals);
                    if fmt.contains('$') {
                        return Ok(CellVal::Text(format!("${formatted}")));
                    }
                    return Ok(CellVal::Text(formatted));
                }
                Ok(CellVal::Text(val.display()))
            }
            "EXACT" => Ok(CellVal::Bool(scalar_at(&args, 0, ctx, depth)?.display() == scalar_at(&args, 1, ctx, depth)?.display())),

            // --- DATE & TIME ---
            "TODAY" => Ok(CellVal::Text(chrono::Local::now().format("%Y-%m-%d").to_string())),
            "NOW" => Ok(CellVal::Text(chrono::Local::now().format("%Y-%m-%d %H:%M").to_string())),
            "DATE" => {
                let y = num_at(&args, 0, ctx, depth)? as i32;
                let m = num_at(&args, 1, ctx, depth)? as u32;
                let d = num_at(&args, 2, ctx, depth)? as u32;
                let dt = chrono::NaiveDate::from_ymd_opt(y, m, d).ok_or("#VALUE!")?;
                Ok(CellVal::Text(dt.format("%Y-%m-%d").to_string()))
            }
            "YEAR" | "MONTH" | "DAY" => {
                let s = scalar_at(&args, 0, ctx, depth)?.display();
                let dt = chrono::NaiveDate::parse_from_str(s.split(['T', ' ']).next().unwrap_or(&s), "%Y-%m-%d")
                    .or_else(|_| chrono::NaiveDate::parse_from_str(&s, "%m/%d/%Y"))
                    .map_err(|_| "#VALUE!".to_string())?;
                use chrono::Datelike;
                let v = match fn_name.as_str() {
                    "YEAR" => dt.year() as f64,
                    "MONTH" => dt.month() as f64,
                    _ => dt.day() as f64,
                };
                Ok(CellVal::Number(v))
            }
            "DAYS" => {
                let end_s = scalar_at(&args, 0, ctx, depth)?.display();
                let start_s = scalar_at(&args, 1, ctx, depth)?.display();
                let d2 = chrono::NaiveDate::parse_from_str(end_s.split(['T', ' ']).next().unwrap_or(&end_s), "%Y-%m-%d").map_err(|_| "#VALUE!")?;
                let d1 = chrono::NaiveDate::parse_from_str(start_s.split(['T', ' ']).next().unwrap_or(&start_s), "%Y-%m-%d").map_err(|_| "#VALUE!")?;
                Ok(CellVal::Number((d2 - d1).num_days() as f64))
            }

            // --- FINANCIAL ---
            "PMT" => {
                let rate = num_at(&args, 0, ctx, depth)?;
                let nper = num_at(&args, 1, ctx, depth)?;
                let pv = num_at(&args, 2, ctx, depth)?;
                let fv = num_at(&args, 3, ctx, depth).unwrap_or(0.0);
                if nper == 0.0 {
                    return Err("#NUM!".into());
                }
                let pmt = if rate.abs() < 1e-12 {
                    -(pv + fv) / nper
                } else {
                    let r1 = (1.0 + rate).powf(nper);
                    -(pv * r1 + fv) * rate / (r1 - 1.0)
                };
                Ok(CellVal::Number(pmt))
            }
            "FV" => {
                let rate = num_at(&args, 0, ctx, depth)?;
                let nper = num_at(&args, 1, ctx, depth)?;
                let pmt = num_at(&args, 2, ctx, depth)?;
                let pv = num_at(&args, 3, ctx, depth).unwrap_or(0.0);
                let fv = if rate.abs() < 1e-12 {
                    -(pv + pmt * nper)
                } else {
                    let r1 = (1.0 + rate).powf(nper);
                    -(pv * r1 + pmt * ((r1 - 1.0) / rate))
                };
                Ok(CellVal::Number(fv))
            }
            "PV" => {
                let rate = num_at(&args, 0, ctx, depth)?;
                let nper = num_at(&args, 1, ctx, depth)?;
                let pmt = num_at(&args, 2, ctx, depth)?;
                let fv = num_at(&args, 3, ctx, depth).unwrap_or(0.0);
                let pv = if rate.abs() < 1e-12 {
                    -(fv + pmt * nper)
                } else {
                    let r1 = (1.0 + rate).powf(nper);
                    -(fv + pmt * ((r1 - 1.0) / rate)) / r1
                };
                Ok(CellVal::Number(pv))
            }
            "NPV" => {
                let rate = num_at(&args, 0, ctx, depth)?;
                let vals = collect_numbers(&args[1..], ctx, depth);
                let mut total = 0.0;
                for (i, cf) in vals.iter().enumerate() {
                    total += cf / (1.0 + rate).powi((i + 1) as i32);
                }
                Ok(CellVal::Number(total))
            }

            // --- INFORMATION ---
            "ISBLANK" => Ok(CellVal::Bool(matches!(scalar_at(&args, 0, ctx, depth)?, CellVal::Empty))),
            "ISNUMBER" => Ok(CellVal::Bool(matches!(scalar_at(&args, 0, ctx, depth)?, CellVal::Number(_)))),
            "ISTEXT" => Ok(CellVal::Bool(matches!(scalar_at(&args, 0, ctx, depth)?, CellVal::Text(_)))),
            "ISERROR" => Ok(CellVal::Bool(matches!(scalar_at(&args, 0, ctx, depth)?, CellVal::Error(_)))),
            "ISNA" => Ok(CellVal::Bool(matches!(scalar_at(&args, 0, ctx, depth)?, CellVal::Error(ref s) if s == "#N/A"))),
            "ISLOGICAL" => Ok(CellVal::Bool(matches!(scalar_at(&args, 0, ctx, depth)?, CellVal::Bool(_)))),
            "ISFORMULA" => {
                if let Some(ArgVal::Range { sheet, r1, c1, .. }) = args.first() {
                    let has = ctx.sheets.get(*sheet).map(|s| s.formulas.contains_key(&format!("{r1},{c1}"))).unwrap_or(false);
                    Ok(CellVal::Bool(has))
                } else {
                    Ok(CellVal::Bool(false))
                }
            }
            "N" => Ok(CellVal::Number(scalar_at(&args, 0, ctx, depth)?.as_number().unwrap_or(0.0))),
            "NA" => Err("#N/A".into()),
            "SHEET" => Ok(CellVal::Number((active_sheet + 1) as f64)),
            "SHEETS" => Ok(CellVal::Number(ctx.sheets.len().max(1) as f64)),

            _ => Err("#NAME?".into()),
        }
    })();

    res.unwrap_or_else(CellVal::Error)
}

macro_rules! fn_def {
    ($name:expr, $cat:expr, $syn:expr, $sum:expr, $ex:expr) => {
        ExcelFunctionDef { name: $name, category: $cat, syntax: $syn, summary: $sum, example: $ex }
    };
}

static CATALOG: &[ExcelFunctionDef] = &[
    fn_def!("SUM", "Math & Trig", "SUM(number1, [number2], ...)", "Adds values across cells and ranges", "=SUM(B2:B10)"),
    fn_def!("SUMIF", "Math & Trig", "SUMIF(range, criteria, [sum_range])", "Sums cells meeting a condition", "=SUMIF(C2:C10, \"Approved\", B2:B10)"),
    fn_def!("SUMIFS", "Math & Trig", "SUMIFS(sum_range, range1, crit1, ...)", "Sums cells meeting multiple criteria", "=SUMIFS(B2:B10, C2:C10, \"Approved\")"),
    fn_def!("SUMPRODUCT", "Math & Trig", "SUMPRODUCT(array1, [array2], ...)", "Multiplies arrays and sums products", "=SUMPRODUCT(B2:B5, C2:C5)"),
    fn_def!("AVERAGE", "Statistical", "AVERAGE(number1, [number2], ...)", "Arithmetic mean of numeric values", "=AVERAGE(B2:B10)"),
    fn_def!("AVERAGEIF", "Statistical", "AVERAGEIF(range, criteria, [avg_range])", "Average of cells matching condition", "=AVERAGEIF(C2:C10, \"Approved\", B2:B10)"),
    fn_def!("COUNT", "Statistical", "COUNT(value1, [value2], ...)", "Counts numeric cells in a range", "=COUNT(B2:B10)"),
    fn_def!("COUNTA", "Statistical", "COUNTA(value1, [value2], ...)", "Counts all non-empty cells", "=COUNTA(A2:A10)"),
    fn_def!("COUNTBLANK", "Statistical", "COUNTBLANK(range)", "Counts empty cells in range", "=COUNTBLANK(A2:C10)"),
    fn_def!("COUNTIF", "Statistical", "COUNTIF(range, criteria)", "Counts cells matching condition", "=COUNTIF(C2:C10, \"Approved\")"),
    fn_def!("COUNTIFS", "Statistical", "COUNTIFS(range1, crit1, ...)", "Counts cells meeting multiple rules", "=COUNTIFS(C2:C10, \"Approved\", B2:B10, \">1000\")"),
    fn_def!("MIN", "Statistical", "MIN(number1, [number2], ...)", "Smallest value in range", "=MIN(B2:B10)"),
    fn_def!("MAX", "Statistical", "MAX(number1, [number2], ...)", "Largest value in range", "=MAX(B2:B10)"),
    fn_def!("MEDIAN", "Statistical", "MEDIAN(number1, ...)", "Middle numeric value", "=MEDIAN(B2:B10)"),
    fn_def!("LARGE", "Statistical", "LARGE(array, k)", "k-th largest number", "=LARGE(B2:B10, 2)"),
    fn_def!("SMALL", "Statistical", "SMALL(array, k)", "k-th smallest number", "=SMALL(B2:B10, 2)"),
    fn_def!("STDEV.S", "Statistical", "STDEV.S(number1, ...)", "Sample standard deviation", "=STDEV.S(B2:B10)"),
    fn_def!("VAR.S", "Statistical", "VAR.S(number1, ...)", "Sample variance", "=VAR.S(B2:B10)"),
    fn_def!("IF", "Logical", "IF(logical_test, true_val, [false_val])", "Conditional branch", "=IF(B2>100000, \"Target Met\", \"Pending\")"),
    fn_def!("IFS", "Logical", "IFS(test1, val1, test2, val2, ...)", "Checks multiple conditions in order", "=IFS(B2>=90, \"A\", B2>=80, \"B\", TRUE, \"C\")"),
    fn_def!("AND", "Logical", "AND(logical1, [logical2], ...)", "TRUE when all arguments are TRUE", "=AND(B2>0, C2=\"Approved\")"),
    fn_def!("OR", "Logical", "OR(logical1, [logical2], ...)", "TRUE when any argument is TRUE", "=OR(B2>100, C2=\"Priority\")"),
    fn_def!("NOT", "Logical", "NOT(logical)", "Inverts boolean truth value", "=NOT(C2=\"Cancelled\")"),
    fn_def!("XOR", "Logical", "XOR(logical1, [logical2], ...)", "Exclusive OR of booleans", "=XOR(A2=1, B2=1)"),
    fn_def!("IFERROR", "Logical", "IFERROR(value, fallback)", "Returns fallback if formula errors", "=IFERROR(B2/C2, 0)"),
    fn_def!("IFNA", "Logical", "IFNA(value, fallback)", "Fallback when lookup returns #N/A", "=IFNA(VLOOKUP(\"Item\", A2:C10, 2, FALSE), 0)"),
    fn_def!("SWITCH", "Logical", "SWITCH(expr, val1, res1, ..., [default])", "Matches expression against cases", "=SWITCH(C2, \"Approved\", 1, \"Pending\", 0, -1)"),
    fn_def!("VLOOKUP", "Lookup & Ref", "VLOOKUP(key, table, col_idx, [approx])", "Finds row by first column and returns column", "=VLOOKUP(\"Q4 2026\", A2:C10, 2, FALSE)"),
    fn_def!("HLOOKUP", "Lookup & Ref", "HLOOKUP(key, table, row_idx)", "Horizontal lookup across top row", "=HLOOKUP(\"Revenue\", A1:D5, 2)"),
    fn_def!("XLOOKUP", "Lookup & Ref", "XLOOKUP(key, lookup_arr, return_arr, [not_found])", "Modern flexible lookup", "=XLOOKUP(\"Approved\", C2:C10, B2:B10, 0)"),
    fn_def!("INDEX", "Lookup & Ref", "INDEX(array, row_num, [col_num])", "Returns value at row & column offset", "=INDEX(A2:C10, 1, 2)"),
    fn_def!("MATCH", "Lookup & Ref", "MATCH(key, array, [match_type])", "Returns 1-based position of item", "=MATCH(\"Approved\", C2:C10, 0)"),
    fn_def!("ROW", "Lookup & Ref", "ROW([reference])", "Row number of cell", "=ROW(B2)"),
    fn_def!("COLUMN", "Lookup & Ref", "COLUMN([reference])", "Column number of cell", "=COLUMN(B2)"),
    fn_def!("ROWS", "Lookup & Ref", "ROWS(array)", "Row count in range", "=ROWS(A2:C10)"),
    fn_def!("COLUMNS", "Lookup & Ref", "COLUMNS(array)", "Column count in range", "=COLUMNS(A2:C10)"),
    fn_def!("CHOOSE", "Lookup & Ref", "CHOOSE(index_num, val1, val2, ...)", "Picks value by index", "=CHOOSE(2, \"Low\", \"Med\", \"High\")"),
    fn_def!("ROUND", "Math & Trig", "ROUND(number, num_digits)", "Rounds to specified decimal places", "=ROUND(AVERAGE(B2:B10), 2)"),
    fn_def!("ROUNDUP", "Math & Trig", "ROUNDUP(number, num_digits)", "Rounds away from zero", "=ROUNDUP(3.1415, 2)"),
    fn_def!("ROUNDDOWN", "Math & Trig", "ROUNDDOWN(number, num_digits)", "Rounds toward zero", "=ROUNDDOWN(3.98, 1)"),
    fn_def!("ABS", "Math & Trig", "ABS(number)", "Absolute value", "=ABS(-42.5)"),
    fn_def!("SQRT", "Math & Trig", "SQRT(number)", "Positive square root", "=SQRT(144)"),
    fn_def!("POWER", "Math & Trig", "POWER(number, power)", "Exponentiation", "=POWER(2, 10)"),
    fn_def!("MOD", "Math & Trig", "MOD(number, divisor)", "Remainder after division", "=MOD(17, 5)"),
    fn_def!("CEILING", "Math & Trig", "CEILING(number, significance)", "Rounds up to nearest multiple", "=CEILING(23, 5)"),
    fn_def!("FLOOR", "Math & Trig", "FLOOR(number, significance)", "Rounds down to nearest multiple", "=FLOOR(23, 5)"),
    fn_def!("PRODUCT", "Math & Trig", "PRODUCT(number1, ...)", "Multiplies numbers together", "=PRODUCT(B2:B4)"),
    fn_def!("LN", "Math & Trig", "LN(number)", "Natural logarithm", "=LN(2.71828)"),
    fn_def!("LOG10", "Math & Trig", "LOG10(number)", "Base-10 logarithm", "=LOG10(1000)"),
    fn_def!("EXP", "Math & Trig", "EXP(number)", "e raised to power", "=EXP(1)"),
    fn_def!("CONCAT", "Text", "CONCAT(text1, [text2], ...)", "Joins strings across cells/ranges", "=CONCAT(A2, \" - \", C2)"),
    fn_def!("TEXTJOIN", "Text", "TEXTJOIN(delim, ignore_empty, text1, ...)", "Joins items with delimiter", "=TEXTJOIN(\", \", TRUE, A2:A5)"),
    fn_def!("LEN", "Text", "LEN(text)", "Character length", "=LEN(A2)"),
    fn_def!("UPPER", "Text", "UPPER(text)", "Converts text to uppercase", "=UPPER(C2)"),
    fn_def!("LOWER", "Text", "LOWER(text)", "Converts text to lowercase", "=LOWER(C2)"),
    fn_def!("PROPER", "Text", "PROPER(text)", "Capitalizes each word", "=PROPER(A2)"),
    fn_def!("TRIM", "Text", "TRIM(text)", "Removes redundant spaces", "=TRIM(A2)"),
    fn_def!("LEFT", "Text", "LEFT(text, [num_chars])", "Leading characters from text", "=LEFT(A2, 2)"),
    fn_def!("RIGHT", "Text", "RIGHT(text, [num_chars])", "Trailing characters from text", "=RIGHT(A2, 4)"),
    fn_def!("MID", "Text", "MID(text, start_num, num_chars)", "Substring at offset", "=MID(A2, 2, 4)"),
    fn_def!("FIND", "Text", "FIND(find_text, within_text, [start])", "Case-sensitive substring position", "=FIND(\"202\", A2)"),
    fn_def!("SEARCH", "Text", "SEARCH(find_text, within_text, [start])", "Case-insensitive substring position", "=SEARCH(\"q4\", A2)"),
    fn_def!("SUBSTITUTE", "Text", "SUBSTITUTE(text, old, new)", "Replaces matching substrings", "=SUBSTITUTE(A2, \"2026\", \"2027\")"),
    fn_def!("VALUE", "Text", "VALUE(text)", "Parses text string into number", "=VALUE(\"148,500\")"),
    fn_def!("TEXT", "Text", "TEXT(value, format_text)", "Formats number cleanly", "=TEXT(B2, \"$#,##0.00\")"),
    fn_def!("TODAY", "Date & Time", "TODAY()", "Current local date (ISO)", "=TODAY()"),
    fn_def!("NOW", "Date & Time", "NOW()", "Current date and time", "=NOW()"),
    fn_def!("DATE", "Date & Time", "DATE(year, month, day)", "Builds ISO date string", "=DATE(2026, 12, 15)"),
    fn_def!("YEAR", "Date & Time", "YEAR(date)", "Extracts 4-digit year", "=YEAR(TODAY())"),
    fn_def!("MONTH", "Date & Time", "MONTH(date)", "Extracts month 1..12", "=MONTH(TODAY())"),
    fn_def!("DAY", "Date & Time", "DAY(date)", "Extracts day 1..31", "=DAY(TODAY())"),
    fn_def!("DAYS", "Date & Time", "DAYS(end_date, start_date)", "Days elapsed between dates", "=DAYS(\"2027-01-01\", \"2026-12-15\")"),
    fn_def!("PMT", "Financial", "PMT(rate, nper, pv, [fv])", "Periodic loan payment", "=PMT(0.06/12, 360, -200000)"),
    fn_def!("FV", "Financial", "FV(rate, nper, pmt, [pv])", "Future investment value", "=FV(0.07/12, 120, -500)"),
    fn_def!("PV", "Financial", "PV(rate, nper, pmt, [fv])", "Present value of cashflows", "=PV(0.05/12, 60, 450)"),
    fn_def!("NPV", "Financial", "NPV(rate, value1, ...)", "Net present value of series", "=NPV(0.08, -1000, 400, 500, 600)"),
    fn_def!("ISNUMBER", "Information", "ISNUMBER(value)", "TRUE when value is numeric", "=ISNUMBER(B2)"),
    fn_def!("ISTEXT", "Information", "ISTEXT(value)", "TRUE when value is text", "=ISTEXT(A2)"),
    fn_def!("ISBLANK", "Information", "ISBLANK(value)", "TRUE when cell is empty", "=ISBLANK(A2)"),
    fn_def!("ISERROR", "Information", "ISERROR(value)", "TRUE when value is an error", "=ISERROR(B2/0)"),
    fn_def!("ISFORMULA", "Information", "ISFORMULA(reference)", "TRUE when cell stores formula", "=ISFORMULA(B2)"),
];

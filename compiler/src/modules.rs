use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::ast::*;
use crate::diag::{Diagnostic, SourceFile, Span};
use crate::lexer::Lexer;
use crate::parser::Parser;
use crate::types::{is_builtin, is_constructor};

pub struct Project {
    pub program: Program,
    pub files: Vec<SourceFile>,
}

pub struct LoadError {
    pub diag: Diagnostic,
    pub files: Vec<SourceFile>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DeclKind {
    Fn,
    Struct,
    Enum,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LoadState {
    Visiting,
    Loaded,
}

struct ImportSpec {
    alias: String,
    target: usize,
}

struct Module {
    prefix: Option<String>,
    symbols: HashMap<String, DeclKind>,
    reserved: Vec<String>,
    imports: Vec<ImportSpec>,
    program: Program,
}

struct Loader {
    files: Vec<SourceFile>,
    modules: Vec<Option<Module>>,
    by_path: HashMap<PathBuf, usize>,
    states: Vec<LoadState>,
    used_prefixes: HashSet<String>,
    stack: Vec<usize>,
}

impl Loader {
    fn error(&self, diag: Diagnostic) -> LoadError {
        LoadError {
            diag,
            files: self.files.clone(),
        }
    }

    fn alloc_prefix(&mut self, canonical: &Path) -> String {
        let stem = canonical
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("mod");
        let base = sanitize_module_ident(stem);
        let mut candidate = base.clone();
        let mut n = 2usize;
        while self.used_prefixes.contains(&candidate) {
            candidate = format!("{}{}", base, n);
            n += 1;
        }
        self.used_prefixes.insert(candidate.clone());
        candidate
    }

    fn load_file(
        &mut self,
        display_path: String,
        canonical: PathBuf,
        source: String,
    ) -> Result<usize, LoadError> {
        if let Some(&id) = self.by_path.get(&canonical) {
            return Ok(id);
        }
        let id = self.modules.len();
        self.files.push(SourceFile {
            path: display_path,
            source: source.clone(),
        });
        self.modules.push(None);
        self.states.push(LoadState::Visiting);
        self.by_path.insert(canonical.clone(), id);

        let mut tokens = match Lexer::new(&source).tokenize() {
            Ok(t) => t,
            Err(mut d) => {
                d.span.file = id as u32;
                return Err(self.error(d));
            }
        };
        for tok in &mut tokens {
            tok.span.file = id as u32;
        }
        let program = match Parser::new(tokens).parse() {
            Ok(p) => p,
            Err(d) => return Err(self.error(d)),
        };

        let prefix = if id == 0 {
            None
        } else {
            Some(self.alloc_prefix(&canonical))
        };
        let (symbols, local_names, import_decls) = collect_module_info(&program);
        let mut reserved = local_names;
        let mut imports = Vec::new();
        let mut aliases: HashSet<String> = HashSet::new();

        self.stack.push(id);
        for imp in import_decls {
            if imp.path.trim().is_empty() {
                return Err(self.error(Diagnostic::new(
                    "E_IMPORT",
                    "import path cannot be empty",
                    imp.path_span,
                )));
            }
            let base_dir = canonical.parent().unwrap_or_else(|| Path::new("."));
            let raw_target = PathBuf::from(&imp.path);
            let mut target_path = if raw_target.is_absolute() {
                raw_target
            } else {
                base_dir.join(raw_target)
            };
            if target_path.extension().and_then(|s| s.to_str()) != Some("cx") {
                let mut os = target_path.into_os_string();
                os.push(".cx");
                target_path = PathBuf::from(os);
            }
            let canonical_target = match fs::canonicalize(&target_path) {
                Ok(p) => p,
                Err(e) => {
                    return Err(self.error(Diagnostic::new(
                        "E_IMPORT",
                        format!("cannot load import `{}`: {}", imp.path, e),
                        imp.path_span,
                    )));
                }
            };

            let target_id = if let Some(&tid) = self.by_path.get(&canonical_target) {
                if self.states[tid] == LoadState::Visiting {
                    let msg = if let Some(pos) = self.stack.iter().position(|&m| m == tid) {
                        let mut chain: Vec<String> = self.stack[pos..]
                            .iter()
                            .map(|&m| self.files[m].path.clone())
                            .collect();
                        chain.push(self.files[tid].path.clone());
                        format!("import cycle detected: {}", chain.join(" -> "))
                    } else {
                        format!(
                            "import cycle detected involving `{}`",
                            self.files[tid].path
                        )
                    };
                    return Err(self.error(Diagnostic::new("E_IMPORT", msg, imp.path_span)));
                }
                tid
            } else {
                let target_source = match fs::read_to_string(&canonical_target) {
                    Ok(s) => s,
                    Err(e) => {
                        return Err(self.error(Diagnostic::new(
                            "E_IMPORT",
                            format!("cannot load import `{}`: {}", imp.path, e),
                            imp.path_span,
                        )));
                    }
                };
                let display = canonical_target.to_string_lossy().into_owned();
                self.load_file(display, canonical_target.clone(), target_source)?
            };

            let alias_span = imp
                .alias
                .as_ref()
                .map(|(_, s)| *s)
                .unwrap_or(imp.path_span);
            let alias = match &imp.alias {
                Some((a, _)) => {
                    if is_reserved_alias(a) {
                        return Err(self.error(Diagnostic::new(
                            "E_IMPORT",
                            format!("`{}` cannot be used as an import alias", a),
                            alias_span,
                        )));
                    }
                    a.clone()
                }
                None => {
                    let stem = canonical_target
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("mod");
                    sanitize_module_ident(stem)
                }
            };
            if !aliases.insert(alias.clone()) {
                return Err(self.error(Diagnostic::new(
                    "E_IMPORT",
                    format!("duplicate import alias `{}`", alias),
                    alias_span,
                )));
            }
            if reserved.iter().any(|n| n == &alias) {
                return Err(self.error(Diagnostic::new(
                    "E_IMPORT",
                    format!(
                        "import alias `{}` conflicts with a top-level declaration or import",
                        alias
                    ),
                    alias_span,
                )));
            }
            reserved.push(alias.clone());
            imports.push(ImportSpec {
                alias,
                target: target_id,
            });
        }

        self.states[id] = LoadState::Loaded;
        self.modules[id] = Some(Module {
            prefix,
            symbols,
            reserved,
            imports,
            program,
        });
        self.stack.pop();
        Ok(id)
    }
}

fn collect_module_info(
    program: &Program,
) -> (HashMap<String, DeclKind>, Vec<String>, Vec<ImportDecl>) {
    let mut symbols = HashMap::new();
    let mut names = Vec::new();
    let mut imports = Vec::new();
    for item in &program.items {
        match item {
            Item::Import(i) => imports.push(i.clone()),
            Item::Fn(f) => {
                symbols.insert(f.name.clone(), DeclKind::Fn);
                names.push(f.name.clone());
            }
            Item::Struct(s) => {
                symbols.insert(s.name.clone(), DeclKind::Struct);
                names.push(s.name.clone());
            }
            Item::Enum(e) => {
                symbols.insert(e.name.clone(), DeclKind::Enum);
                names.push(e.name.clone());
            }
            Item::Test(_) => {}
        }
    }
    (symbols, names, imports)
}

fn is_keyword(s: &str) -> bool {
    matches!(
        s,
        "import"
            | "fn"
            | "struct"
            | "enum"
            | "let"
            | "mut"
            | "if"
            | "else"
            | "while"
            | "for"
            | "in"
            | "return"
            | "match"
            | "test"
            | "true"
            | "false"
    )
}

fn is_type_builtin(s: &str) -> bool {
    matches!(
        s,
        "Int" | "Float" | "Bool" | "String" | "List" | "Option" | "Result"
    )
}

fn is_reserved_alias(s: &str) -> bool {
    s == "_"
        || is_builtin(s)
        || is_constructor(s)
        || is_type_builtin(s)
        || is_keyword(s)
}

fn sanitize_module_ident(stem: &str) -> String {
    let mut out: String = stem
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if out.is_empty() {
        out = "mod".to_string();
    }
    if out.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false) {
        out.insert(0, 'm');
    }
    if out.starts_with("__") {
        out.insert(0, 'm');
    }
    if is_reserved_alias(&out) {
        out = format!("m_{}", out);
    }
    out
}

pub fn load_project(entry_path: &str, entry_source: &str) -> Result<Project, LoadError> {
    let canonical = fs::canonicalize(entry_path).unwrap_or_else(|_| PathBuf::from(entry_path));
    let mut loader = Loader {
        files: Vec::new(),
        modules: Vec::new(),
        by_path: HashMap::new(),
        states: Vec::new(),
        used_prefixes: HashSet::new(),
        stack: Vec::new(),
    };
    loader.load_file(entry_path.to_string(), canonical, entry_source.to_string())?;
    let files = loader.files;
    let modules: Vec<Module> = loader
        .modules
        .into_iter()
        .map(|m| m.expect("loaded module should be present"))
        .collect();
    let prefixes: Vec<Option<String>> = modules.iter().map(|m| m.prefix.clone()).collect();
    let symbol_table: Vec<HashMap<String, DeclKind>> =
        modules.iter().map(|m| m.symbols.clone()).collect();

    let mut rewriter = Rewriter {
        next_id: 0,
        items: Vec::new(),
        locals: HashSet::new(),
    };
    for module in &modules {
        let mut imports_map: HashMap<String, ImportTarget> = HashMap::new();
        for imp in &module.imports {
            let target_prefix = prefixes[imp.target].clone().unwrap_or_default();
            imports_map.insert(
                imp.alias.clone(),
                ImportTarget {
                    prefix: target_prefix,
                    symbols: symbol_table[imp.target].clone(),
                },
            );
        }
        let ctx = ModuleCtx {
            prefix: module.prefix.clone(),
            imports: imports_map,
            symbols: module.symbols.clone(),
            reserved: module.reserved.clone(),
        };
        for item in &module.program.items {
            if let Some(new_item) = match rewriter.rewrite_item(item, &ctx) {
                Ok(v) => v,
                Err(diag) => {
                    return Err(LoadError {
                        diag,
                        files,
                    });
                }
            } {
                rewriter.items.push(new_item);
            }
        }
    }

    Ok(Project {
        program: Program {
            items: rewriter.items,
            expr_count: rewriter.next_id,
        },
        files,
    })
}

struct ImportTarget {
    prefix: String,
    symbols: HashMap<String, DeclKind>,
}

struct ModuleCtx {
    prefix: Option<String>,
    imports: HashMap<String, ImportTarget>,
    symbols: HashMap<String, DeclKind>,
    reserved: Vec<String>,
}

impl ModuleCtx {
    fn qualify_local(&self, name: &str) -> String {
        match &self.prefix {
            Some(prefix) => format!("{}.{}", prefix, name),
            None => name.to_string(),
        }
    }
}

fn resolve_type_name(raw: &str, span: Span, ctx: &ModuleCtx) -> Result<String, Diagnostic> {
    if let Some((alias, member)) = raw.split_once('.') {
        let Some(target) = ctx.imports.get(alias) else {
            return Err(Diagnostic::new(
                "E_NAME",
                format!("unknown module `{}`", alias),
                span,
            ));
        };
        return match target.symbols.get(member) {
            Some(DeclKind::Struct) | Some(DeclKind::Enum) => {
                Ok(format!("{}.{}", target.prefix, member))
            }
            Some(DeclKind::Fn) => Err(Diagnostic::new(
                "E_TYPE",
                format!("`{}.{}` is not a type", alias, member),
                span,
            )),
            None => Err(Diagnostic::new(
                "E_NAME",
                format!("module `{}` has no declaration `{}`", alias, member),
                span,
            )),
        };
    }
    if ctx.symbols.contains_key(raw) {
        Ok(ctx.qualify_local(raw))
    } else if ctx.prefix.is_none() || is_type_builtin(raw) {
        Ok(raw.to_string())
    } else {
        Err(Diagnostic::new(
            "E_NAME",
            format!("unknown type `{}`", raw),
            span,
        ))
    }
}

fn resolve_struct_name(raw: &str, span: Span, ctx: &ModuleCtx) -> Result<String, Diagnostic> {
    if let Some((alias, member)) = raw.split_once('.') {
        let Some(target) = ctx.imports.get(alias) else {
            return Err(Diagnostic::new(
                "E_NAME",
                format!("unknown module `{}`", alias),
                span,
            ));
        };
        if target.symbols.contains_key(member) {
            return Ok(format!("{}.{}", target.prefix, member));
        }
        return Err(Diagnostic::new(
            "E_NAME",
            format!("module `{}` has no declaration `{}`", alias, member),
            span,
        ));
    }
    if ctx.symbols.contains_key(raw) {
        Ok(ctx.qualify_local(raw))
    } else if ctx.prefix.is_none() {
        Ok(raw.to_string())
    } else {
        Err(Diagnostic::new(
            "E_NAME",
            format!("unknown type `{}`", raw),
            span,
        ))
    }
}

fn resolve_enum_name(raw: &str, span: Span, ctx: &ModuleCtx) -> Result<String, Diagnostic> {
    if let Some((alias, member)) = raw.split_once('.') {
        let Some(target) = ctx.imports.get(alias) else {
            return Err(Diagnostic::new(
                "E_NAME",
                format!("unknown module `{}`", alias),
                span,
            ));
        };
        return match target.symbols.get(member) {
            Some(DeclKind::Enum) => Ok(format!("{}.{}", target.prefix, member)),
            Some(_) => Err(Diagnostic::new(
                "E_TYPE",
                format!("`{}.{}` is not an enum", alias, member),
                span,
            )),
            None => Err(Diagnostic::new(
                "E_NAME",
                format!("module `{}` has no declaration `{}`", alias, member),
                span,
            )),
        };
    }
    if ctx.symbols.contains_key(raw) {
        Ok(ctx.qualify_local(raw))
    } else if ctx.prefix.is_none() {
        Ok(raw.to_string())
    } else {
        Err(Diagnostic::new(
            "E_NAME",
            format!("unknown type `{}`", raw),
            span,
        ))
    }
}

struct Rewriter {
    next_id: u32,
    items: Vec<Item>,
    locals: HashSet<String>,
}

impl Rewriter {
    fn mk(&mut self, kind: ExprKind, span: Span) -> Expr {
        let id = self.next_id;
        self.next_id += 1;
        Expr { id, kind, span }
    }

    fn rewrite_item(&mut self, item: &Item, ctx: &ModuleCtx) -> Result<Option<Item>, Diagnostic> {
        match item {
            Item::Import(_) => Ok(None),
            Item::Fn(f) => {
                let mut params = Vec::new();
                for p in &f.params {
                    params.push(Param {
                        name: p.name.clone(),
                        name_span: p.name_span,
                        ty: self.rewrite_type(&p.ty, ctx)?,
                        span: p.span,
                    });
                }
                let ret = match &f.ret {
                    Some(t) => Some(self.rewrite_type(t, ctx)?),
                    None => None,
                };
                self.locals.clear();
                for p in &f.params {
                    self.locals.insert(p.name.clone());
                }
                collect_block_names(&f.body, &mut self.locals);
                let body = self.rewrite_block(&f.body, ctx)?;
                self.locals.clear();
                Ok(Some(Item::Fn(FnDecl {
                    name: ctx.qualify_local(&f.name),
                    name_span: f.name_span,
                    params,
                    ret,
                    body,
                    span: f.span,
                    reserved_names: ctx.reserved.clone(),
                })))
            }
            Item::Struct(s) => {
                let mut fields = Vec::new();
                for f in &s.fields {
                    fields.push(FieldDecl {
                        name: f.name.clone(),
                        name_span: f.name_span,
                        ty: self.rewrite_type(&f.ty, ctx)?,
                        span: f.span,
                    });
                }
                Ok(Some(Item::Struct(StructDecl {
                    name: ctx.qualify_local(&s.name),
                    name_span: s.name_span,
                    fields,
                    span: s.span,
                })))
            }
            Item::Enum(e) => {
                let mut variants = Vec::new();
                for v in &e.variants {
                    let mut payload = Vec::new();
                    for p in &v.payload {
                        payload.push(self.rewrite_type(p, ctx)?);
                    }
                    variants.push(VariantDecl {
                        name: v.name.clone(),
                        name_span: v.name_span,
                        payload,
                        span: v.span,
                    });
                }
                Ok(Some(Item::Enum(EnumDecl {
                    name: ctx.qualify_local(&e.name),
                    name_span: e.name_span,
                    variants,
                    span: e.span,
                })))
            }
            Item::Test(t) => {
                let name = match &ctx.prefix {
                    Some(prefix) => format!("{}: {}", prefix, t.name),
                    None => t.name.clone(),
                };
                self.locals.clear();
                collect_block_names(&t.body, &mut self.locals);
                let body = self.rewrite_block(&t.body, ctx)?;
                self.locals.clear();
                Ok(Some(Item::Test(TestDecl {
                    name,
                    name_span: t.name_span,
                    body,
                    span: t.span,
                    reserved_names: ctx.reserved.clone(),
                })))
            }
        }
    }

    fn rewrite_type(&mut self, te: &TypeExpr, ctx: &ModuleCtx) -> Result<TypeExpr, Diagnostic> {
        let kind = match &te.kind {
            TypeExprKind::Named(raw) => {
                TypeExprKind::Named(resolve_type_name(raw, te.span, ctx)?)
            }
            TypeExprKind::List(inner) => {
                TypeExprKind::List(Box::new(self.rewrite_type(inner, ctx)?))
            }
            TypeExprKind::Option(inner) => {
                TypeExprKind::Option(Box::new(self.rewrite_type(inner, ctx)?))
            }
            TypeExprKind::Result(ok, err) => TypeExprKind::Result(
                Box::new(self.rewrite_type(ok, ctx)?),
                Box::new(self.rewrite_type(err, ctx)?),
            ),
        };
        Ok(TypeExpr {
            kind,
            span: te.span,
        })
    }

    fn rewrite_block(&mut self, block: &Block, ctx: &ModuleCtx) -> Result<Block, Diagnostic> {
        let mut stmts = Vec::new();
        for stmt in &block.stmts {
            stmts.push(self.rewrite_stmt(stmt, ctx)?);
        }
        let tail = match &block.tail {
            Some(t) => Some(Box::new(self.rewrite_expr(t, ctx)?)),
            None => None,
        };
        Ok(Block {
            stmts,
            tail,
            span: block.span,
        })
    }

    fn rewrite_stmt(&mut self, stmt: &Stmt, ctx: &ModuleCtx) -> Result<Stmt, Diagnostic> {
        match stmt {
            Stmt::Let(s) => {
                let ty = match &s.ty {
                    Some(te) => Some(self.rewrite_type(te, ctx)?),
                    None => None,
                };
                let value = self.rewrite_expr(&s.value, ctx)?;
                Ok(Stmt::Let(LetStmt {
                    name: s.name.clone(),
                    name_span: s.name_span,
                    mutable: s.mutable,
                    ty,
                    value,
                    span: s.span,
                }))
            }
            Stmt::Return(s) => {
                let value = match &s.value {
                    Some(e) => Some(self.rewrite_expr(e, ctx)?),
                    None => None,
                };
                Ok(Stmt::Return(ReturnStmt {
                    value,
                    span: s.span,
                }))
            }
            Stmt::While(s) => {
                let cond = self.rewrite_expr(&s.cond, ctx)?;
                let body = self.rewrite_block(&s.body, ctx)?;
                Ok(Stmt::While(WhileStmt {
                    cond,
                    body,
                    span: s.span,
                }))
            }
            Stmt::For(s) => {
                let iter = self.rewrite_expr(&s.iter, ctx)?;
                let body = self.rewrite_block(&s.body, ctx)?;
                Ok(Stmt::For(ForStmt {
                    index: s.index.clone(),
                    item: s.item.clone(),
                    iter,
                    body,
                    span: s.span,
                }))
            }
            Stmt::Expr(e) => Ok(Stmt::Expr(self.rewrite_expr(e, ctx)?)),
        }
    }

    fn rewrite_expr(&mut self, expr: &Expr, ctx: &ModuleCtx) -> Result<Expr, Diagnostic> {
        match &expr.kind {
            ExprKind::Int(v) => Ok(self.mk(ExprKind::Int(*v), expr.span)),
            ExprKind::Float(v) => Ok(self.mk(ExprKind::Float(*v), expr.span)),
            ExprKind::Bool(b) => Ok(self.mk(ExprKind::Bool(*b), expr.span)),
            ExprKind::String(s) => Ok(self.mk(ExprKind::String(s.clone()), expr.span)),
            ExprKind::Var(name) => {
                if ctx.symbols.contains_key(name) {
                    Ok(self.mk(ExprKind::Var(ctx.qualify_local(name)), expr.span))
                } else if ctx.imports.contains_key(name) {
                    Err(Diagnostic::new(
                        "E_NAME",
                        format!("module `{}` cannot be used as a value", name),
                        expr.span,
                    ))
                } else if self.locals.contains(name)
                    || is_builtin(name)
                    || is_constructor(name)
                    || ctx.prefix.is_none()
                {
                    Ok(self.mk(ExprKind::Var(name.clone()), expr.span))
                } else {
                    Err(Diagnostic::new(
                        "E_NAME",
                        format!("unknown name `{}`", name),
                        expr.span,
                    ))
                }
            }
            ExprKind::ListLit(elems) => {
                let mut new_elems = Vec::new();
                for e in elems {
                    new_elems.push(self.rewrite_expr(e, ctx)?);
                }
                Ok(self.mk(ExprKind::ListLit(new_elems), expr.span))
            }
            ExprKind::StructLit {
                name,
                name_span,
                fields,
            } => {
                let resolved = resolve_struct_name(name, *name_span, ctx)?;
                let mut new_fields = Vec::new();
                for (fname, fspan, fexpr) in fields {
                    new_fields.push((
                        fname.clone(),
                        *fspan,
                        self.rewrite_expr(fexpr, ctx)?,
                    ));
                }
                Ok(self.mk(
                    ExprKind::StructLit {
                        name: resolved,
                        name_span: *name_span,
                        fields: new_fields,
                    },
                    expr.span,
                ))
            }
            ExprKind::Unary { op, expr: inner } => {
                let inner = self.rewrite_expr(inner, ctx)?;
                Ok(self.mk(
                    ExprKind::Unary {
                        op: *op,
                        expr: Box::new(inner),
                    },
                    expr.span,
                ))
            }
            ExprKind::Binary { op, left, right } => {
                let left = self.rewrite_expr(left, ctx)?;
                let right = self.rewrite_expr(right, ctx)?;
                Ok(self.mk(
                    ExprKind::Binary {
                        op: *op,
                        left: Box::new(left),
                        right: Box::new(right),
                    },
                    expr.span,
                ))
            }
            ExprKind::Assign { target, value } => {
                let new_target = match &target.kind {
                    ExprKind::Var(name) => self.mk(ExprKind::Var(name.clone()), target.span),
                    _ => self.rewrite_expr(target, ctx)?,
                };
                let value = self.rewrite_expr(value, ctx)?;
                Ok(self.mk(
                    ExprKind::Assign {
                        target: Box::new(new_target),
                        value: Box::new(value),
                    },
                    expr.span,
                ))
            }
            ExprKind::Call { callee, args } => {
                let callee = self.rewrite_expr(callee, ctx)?;
                let mut new_args = Vec::new();
                for a in args {
                    new_args.push(self.rewrite_expr(a, ctx)?);
                }
                Ok(self.mk(
                    ExprKind::Call {
                        callee: Box::new(callee),
                        args: new_args,
                    },
                    expr.span,
                ))
            }
            ExprKind::Field {
                base,
                name,
                name_span,
            } => {
                if let ExprKind::Var(alias) = &base.kind {
                    if let Some(target) = ctx.imports.get(alias) {
                        if !target.symbols.contains_key(name) {
                            return Err(Diagnostic::new(
                                "E_NAME",
                                format!(
                                    "module `{}` has no declaration `{}`",
                                    alias, name
                                ),
                                *name_span,
                            ));
                        }
                        let canonical = format!("{}.{}", target.prefix, name);
                        return Ok(self.mk(ExprKind::Var(canonical), expr.span));
                    }
                }
                let base = self.rewrite_expr(base, ctx)?;
                Ok(self.mk(
                    ExprKind::Field {
                        base: Box::new(base),
                        name: name.clone(),
                        name_span: *name_span,
                    },
                    expr.span,
                ))
            }
            ExprKind::Index { base, index } => {
                let base = self.rewrite_expr(base, ctx)?;
                let index = self.rewrite_expr(index, ctx)?;
                Ok(self.mk(
                    ExprKind::Index {
                        base: Box::new(base),
                        index: Box::new(index),
                    },
                    expr.span,
                ))
            }
            ExprKind::If {
                cond,
                then_block,
                else_branch,
            } => {
                let cond = self.rewrite_expr(cond, ctx)?;
                let then_block = self.rewrite_block(then_block, ctx)?;
                let else_branch = match else_branch {
                    Some(ElseBranch::Block(b)) => {
                        Some(ElseBranch::Block(self.rewrite_block(b, ctx)?))
                    }
                    Some(ElseBranch::If(e)) => {
                        Some(ElseBranch::If(Box::new(self.rewrite_expr(e, ctx)?)))
                    }
                    None => None,
                };
                Ok(self.mk(
                    ExprKind::If {
                        cond: Box::new(cond),
                        then_block,
                        else_branch,
                    },
                    expr.span,
                ))
            }
            ExprKind::Match { scrutinee, arms } => {
                let scrutinee = self.rewrite_expr(scrutinee, ctx)?;
                let mut new_arms = Vec::new();
                for arm in arms {
                    let pattern = self.rewrite_pattern(&arm.pattern, ctx)?;
                    let body = self.rewrite_expr(&arm.body, ctx)?;
                    new_arms.push(MatchArm {
                        pattern,
                        body,
                        span: arm.span,
                    });
                }
                Ok(self.mk(
                    ExprKind::Match {
                        scrutinee: Box::new(scrutinee),
                        arms: new_arms,
                    },
                    expr.span,
                ))
            }
            ExprKind::Try(inner) => {
                let inner = self.rewrite_expr(inner, ctx)?;
                Ok(self.mk(ExprKind::Try(Box::new(inner)), expr.span))
            }
            ExprKind::Block(block) => {
                let block = self.rewrite_block(block, ctx)?;
                Ok(self.mk(ExprKind::Block(block), expr.span))
            }
        }
    }

    fn rewrite_pattern(&mut self, pat: &Pattern, ctx: &ModuleCtx) -> Result<Pattern, Diagnostic> {
        let kind = match &pat.kind {
            PatternKind::Wildcard => PatternKind::Wildcard,
            PatternKind::Bind(n) => PatternKind::Bind(n.clone()),
            PatternKind::Int(v) => PatternKind::Int(*v),
            PatternKind::String(s) => PatternKind::String(s.clone()),
            PatternKind::Bool(b) => PatternKind::Bool(*b),
            PatternKind::Variant {
                enum_name,
                enum_span,
                variant,
                variant_span,
                args,
            } => {
                let resolved = resolve_enum_name(enum_name, *enum_span, ctx)?;
                let mut new_args = Vec::new();
                for a in args {
                    new_args.push(self.rewrite_pattern(a, ctx)?);
                }
                PatternKind::Variant {
                    enum_name: resolved,
                    enum_span: *enum_span,
                    variant: variant.clone(),
                    variant_span: *variant_span,
                    args: new_args,
                }
            }
            PatternKind::OptionSome(inner) => {
                PatternKind::OptionSome(Box::new(self.rewrite_pattern(inner, ctx)?))
            }
            PatternKind::OptionNone => PatternKind::OptionNone,
            PatternKind::ResultOk(inner) => {
                PatternKind::ResultOk(Box::new(self.rewrite_pattern(inner, ctx)?))
            }
            PatternKind::ResultErr(inner) => {
                PatternKind::ResultErr(Box::new(self.rewrite_pattern(inner, ctx)?))
            }
        };
        Ok(Pattern {
            kind,
            span: pat.span,
        })
    }
}

fn collect_block_names(block: &Block, out: &mut HashSet<String>) {
    for stmt in &block.stmts {
        match stmt {
            Stmt::Let(s) => {
                out.insert(s.name.clone());
                collect_expr_names(&s.value, out);
            }
            Stmt::Return(s) => {
                if let Some(e) = &s.value {
                    collect_expr_names(e, out);
                }
            }
            Stmt::While(s) => {
                collect_expr_names(&s.cond, out);
                collect_block_names(&s.body, out);
            }
            Stmt::For(s) => {
                if let Some((name, _)) = &s.index {
                    out.insert(name.clone());
                }
                out.insert(s.item.0.clone());
                collect_expr_names(&s.iter, out);
                collect_block_names(&s.body, out);
            }
            Stmt::Expr(e) => collect_expr_names(e, out),
        }
    }
    if let Some(tail) = &block.tail {
        collect_expr_names(tail, out);
    }
}

fn collect_expr_names(expr: &Expr, out: &mut HashSet<String>) {
    match &expr.kind {
        ExprKind::Int(_)
        | ExprKind::Float(_)
        | ExprKind::Bool(_)
        | ExprKind::String(_)
        | ExprKind::Var(_) => {}
        ExprKind::ListLit(elems) => {
            for e in elems {
                collect_expr_names(e, out);
            }
        }
        ExprKind::StructLit { fields, .. } => {
            for (_, _, e) in fields {
                collect_expr_names(e, out);
            }
        }
        ExprKind::Unary { expr, .. } => collect_expr_names(expr, out),
        ExprKind::Binary { left, right, .. } => {
            collect_expr_names(left, out);
            collect_expr_names(right, out);
        }
        ExprKind::Assign { target, value } => {
            collect_expr_names(target, out);
            collect_expr_names(value, out);
        }
        ExprKind::Call { callee, args } => {
            collect_expr_names(callee, out);
            for a in args {
                collect_expr_names(a, out);
            }
        }
        ExprKind::Field { base, .. } => collect_expr_names(base, out),
        ExprKind::Index { base, index } => {
            collect_expr_names(base, out);
            collect_expr_names(index, out);
        }
        ExprKind::If {
            cond,
            then_block,
            else_branch,
        } => {
            collect_expr_names(cond, out);
            collect_block_names(then_block, out);
            match else_branch {
                Some(ElseBranch::Block(b)) => collect_block_names(b, out),
                Some(ElseBranch::If(e)) => collect_expr_names(e, out),
                None => {}
            }
        }
        ExprKind::Match { scrutinee, arms } => {
            collect_expr_names(scrutinee, out);
            for arm in arms {
                collect_pattern_names(&arm.pattern, out);
                collect_expr_names(&arm.body, out);
            }
        }
        ExprKind::Try(inner) => collect_expr_names(inner, out),
        ExprKind::Block(block) => collect_block_names(block, out),
    }
}

fn collect_pattern_names(pat: &Pattern, out: &mut HashSet<String>) {
    match &pat.kind {
        PatternKind::Bind(name) => {
            out.insert(name.clone());
        }
        PatternKind::Variant { args, .. } => {
            for a in args {
                collect_pattern_names(a, out);
            }
        }
        PatternKind::OptionSome(inner)
        | PatternKind::ResultOk(inner)
        | PatternKind::ResultErr(inner) => collect_pattern_names(inner, out),
        PatternKind::Wildcard
        | PatternKind::Int(_)
        | PatternKind::String(_)
        | PatternKind::Bool(_)
        | PatternKind::OptionNone => {}
    }
}

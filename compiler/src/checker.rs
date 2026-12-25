use std::collections::{HashMap, HashSet};

use crate::ast::*;
use crate::diag::{Diagnostic, Span};
use crate::types::{is_builtin, is_constructor, Type};

#[derive(Clone, Debug)]
pub struct FnSig {
    pub params: Vec<(String, Type)>,
    pub ret: Type,
}

#[derive(Clone, Debug)]
pub struct StructInfo {
    pub fields: Vec<(String, Type)>,
}

#[derive(Clone, Debug)]
pub struct VariantInfo {
    pub name: String,
    pub payload: Vec<Type>,
}

#[derive(Clone, Debug)]
pub struct EnumInfo {
    pub variants: Vec<VariantInfo>,
}

#[derive(Clone, Debug)]
pub struct Checked {
    pub types: Vec<Type>,
    pub fn_sigs: HashMap<String, FnSig>,
    pub structs: HashMap<String, StructInfo>,
    pub enums: HashMap<String, EnumInfo>,
    pub has_tests: bool,
    pub has_main: bool,
}

#[derive(Clone, Debug)]
struct Local {
    ty: Type,
    mutable: bool,
}

#[derive(Default)]
struct Coverage {
    catch_all: bool,
    variants: HashSet<String>,
    bools: HashSet<bool>,
    ints: HashSet<i64>,
    strings: HashSet<String>,
    option_some: bool,
    option_none: bool,
    result_ok: bool,
    result_err: bool,
}

pub fn check(program: &Program) -> Result<Checked, Diagnostic> {
    let mut struct_names: HashSet<String> = HashSet::new();
    let mut enum_names: HashSet<String> = HashSet::new();
    let mut top_names: HashMap<String, Span> = HashMap::new();
    let mut test_names: HashSet<String> = HashSet::new();
    let mut has_tests = false;
    let mut has_main = false;

    for item in &program.items {
        match item {
            Item::Import(_) => {
                return Err(Diagnostic::new(
                    "E_IMPORT",
                    "unresolved import; imports are resolved when loading a project",
                    item.span(),
                ));
            }
            Item::Struct(s) => {
                declare_top(&s.name, s.name_span, &mut top_names)?;
                struct_names.insert(s.name.clone());
            }
            Item::Enum(e) => {
                declare_top(&e.name, e.name_span, &mut top_names)?;
                enum_names.insert(e.name.clone());
            }
            Item::Fn(f) => {
                declare_top(&f.name, f.name_span, &mut top_names)?;
                if f.name == "main" {
                    has_main = true;
                }
            }
            Item::Test(t) => {
                has_tests = true;
                if !test_names.insert(t.name.clone()) {
                    return Err(Diagnostic::new(
                        "E_NAME",
                        format!("duplicate test name `{}`", t.name),
                        t.name_span,
                    ));
                }
            }
        }
    }

    let mut structs: HashMap<String, StructInfo> = HashMap::new();
    for item in &program.items {
        if let Item::Struct(s) = item {
            let mut field_names = HashSet::new();
            let mut fields = Vec::new();
            for f in &s.fields {
                if f.name == "_" {
                    return Err(Diagnostic::new(
                        "E_NAME",
                        "`_` cannot be used as a field name",
                        f.name_span,
                    ));
                }
                if !field_names.insert(f.name.clone()) {
                    return Err(Diagnostic::new(
                        "E_TYPE",
                        format!("duplicate field `{}` in struct `{}`", f.name, s.name),
                        f.name_span,
                    ));
                }
                let ty = resolve_type(&f.ty, &struct_names, &enum_names)?;
                fields.push((f.name.clone(), ty));
            }
            structs.insert(s.name.clone(), StructInfo { fields });
        }
    }

    let mut enums: HashMap<String, EnumInfo> = HashMap::new();
    for item in &program.items {
        if let Item::Enum(e) = item {
            let mut variant_names = HashSet::new();
            let mut variants = Vec::new();
            for v in &e.variants {
                if v.name == "_" {
                    return Err(Diagnostic::new(
                        "E_NAME",
                        "`_` cannot be used as a variant name",
                        v.name_span,
                    ));
                }
                if !variant_names.insert(v.name.clone()) {
                    return Err(Diagnostic::new(
                        "E_NAME",
                        format!("duplicate variant `{}` in enum `{}`", v.name, e.name),
                        v.name_span,
                    ));
                }
                let mut payload = Vec::new();
                for p in &v.payload {
                    payload.push(resolve_type(p, &struct_names, &enum_names)?);
                }
                variants.push(VariantInfo {
                    name: v.name.clone(),
                    payload,
                });
            }
            enums.insert(e.name.clone(), EnumInfo { variants });
        }
    }

    let mut fn_sigs: HashMap<String, FnSig> = HashMap::new();
    for item in &program.items {
        if let Item::Fn(f) = item {
            let mut params = Vec::new();
            for p in &f.params {
                let ty = resolve_type(&p.ty, &struct_names, &enum_names)?;
                params.push((p.name.clone(), ty));
            }
            let ret = match &f.ret {
                Some(t) => resolve_type(t, &struct_names, &enum_names)?,
                None => Type::Unit,
            };
            if f.name == "main" {
                if !f.params.is_empty() {
                    return Err(Diagnostic::new(
                        "E_TYPE",
                        "`main` must not take parameters",
                        f.name_span,
                    ));
                }
                if ret != Type::Unit {
                    return Err(Diagnostic::new(
                        "E_TYPE",
                        "`main` must not return a value",
                        f.name_span,
                    ));
                }
            }
            fn_sigs.insert(f.name.clone(), FnSig { params, ret });
        }
    }

    check_value_cycles(&structs, &enums, &top_names)?;

    let mut checker = Checker {
        types: vec![Type::Unit; program.expr_count as usize],
        fn_sigs,
        structs,
        enums,
        top_names,
        scopes: Vec::new(),
        ret_type: Type::Unit,
        current_fn_name: String::new(),
        reserved_names: Vec::new(),
    };

    for item in &program.items {
        match item {
            Item::Fn(f) => checker.check_fn(f)?,
            Item::Test(t) => checker.check_test(t)?,
            _ => {}
        }
    }

    Ok(Checked {
        types: checker.types,
        fn_sigs: checker.fn_sigs,
        structs: checker.structs,
        enums: checker.enums,
        has_tests,
        has_main,
    })
}

fn declare_top(name: &str, span: Span, top_names: &mut HashMap<String, Span>) -> Result<(), Diagnostic> {
    if name == "_" {
        return Err(Diagnostic::new(
            "E_NAME",
            "`_` cannot be used as a declaration name",
            span,
        ));
    }
    if is_builtin(name) {
        return Err(Diagnostic::new(
            "E_NAME",
            format!("builtin `{}` is reserved and cannot be declared", name),
            span,
        ));
    }
    if is_constructor(name) {
        return Err(Diagnostic::new(
            "E_NAME",
            format!("constructor `{}` is reserved and cannot be declared", name),
            span,
        ));
    }
    if top_names.contains_key(name) {
        return Err(Diagnostic::new(
            "E_NAME",
            format!("duplicate declaration of `{}`", name),
            span,
        ));
    }
    top_names.insert(name.to_string(), span);
    Ok(())
}

fn resolve_type(
    te: &TypeExpr,
    struct_names: &HashSet<String>,
    enum_names: &HashSet<String>,
) -> Result<Type, Diagnostic> {
    match &te.kind {
        TypeExprKind::Named(name) => match name.as_str() {
            "Int" => Ok(Type::Int),
            "Float" => Ok(Type::Float),
            "Bool" => Ok(Type::Bool),
            "String" => Ok(Type::String),
            "List" => Err(Diagnostic::new(
                "E_TYPE",
                "`List` requires a type argument, e.g. `List<Int>`",
                te.span,
            )),
            "Option" => Err(Diagnostic::new(
                "E_TYPE",
                "`Option` requires a type argument, e.g. `Option<Int>`",
                te.span,
            )),
            "Result" => Err(Diagnostic::new(
                "E_TYPE",
                "`Result` requires two type arguments, e.g. `Result<Int, String>`",
                te.span,
            )),
            other => {
                if struct_names.contains(other) {
                    Ok(Type::Struct(other.to_string()))
                } else if enum_names.contains(other) {
                    Ok(Type::Enum(other.to_string()))
                } else {
                    Err(Diagnostic::new(
                        "E_TYPE",
                        format!("unknown type `{}`", other),
                        te.span,
                    ))
                }
            }
        },
        TypeExprKind::List(inner) => {
            let t = resolve_type(inner, struct_names, enum_names)?;
            Ok(Type::List(Box::new(t)))
        }
        TypeExprKind::Option(inner) => {
            let t = resolve_type(inner, struct_names, enum_names)?;
            Ok(Type::Option(Box::new(t)))
        }
        TypeExprKind::Result(ok, err) => {
            let ok = resolve_type(ok, struct_names, enum_names)?;
            let err = resolve_type(err, struct_names, enum_names)?;
            Ok(Type::Result(Box::new(ok), Box::new(err)))
        }
    }
}

fn collect_deps(ty: &Type, out: &mut Vec<String>) {
    match ty {
        Type::Struct(name) | Type::Enum(name) => out.push(name.clone()),
        Type::Option(inner) => collect_deps(inner, out),
        Type::Result(ok, err) => {
            collect_deps(ok, out);
            collect_deps(err, out);
        }
        Type::List(_) => {}
        _ => {}
    }
}

fn check_value_cycles(
    structs: &HashMap<String, StructInfo>,
    enums: &HashMap<String, EnumInfo>,
    top_names: &HashMap<String, Span>,
) -> Result<(), Diagnostic> {
    let mut graph: HashMap<String, Vec<String>> = HashMap::new();
    for (name, info) in structs {
        let mut deps = Vec::new();
        for (_, ty) in &info.fields {
            collect_deps(ty, &mut deps);
        }
        graph.insert(name.clone(), deps);
    }
    for (name, info) in enums {
        let mut deps = Vec::new();
        for v in &info.variants {
            for ty in &v.payload {
                collect_deps(ty, &mut deps);
            }
        }
        graph.insert(name.clone(), deps);
    }
    let mut keys: Vec<String> = graph.keys().cloned().collect();
    keys.sort();
    let mut state: HashMap<String, u8> = HashMap::new();
    for key in keys {
        if let Some(cycle) = visit_cycle(&key, &graph, &mut state) {
            let span = top_names
                .get(&cycle)
                .copied()
                .unwrap_or(Span::new(0, 0));
            return Err(Diagnostic::new(
                "E_TYPE",
                format!(
                    "recursive type `{}` is not allowed by value; use `List<...>` to break the cycle",
                    cycle
                ),
                span,
            ));
        }
    }
    Ok(())
}

fn visit_cycle(
    name: &str,
    graph: &HashMap<String, Vec<String>>,
    state: &mut HashMap<String, u8>,
) -> Option<String> {
    match state.get(name).copied() {
        Some(1) => return Some(name.to_string()),
        Some(2) => return None,
        _ => {}
    }
    state.insert(name.to_string(), 1);
    if let Some(deps) = graph.get(name) {
        for dep in deps {
            if let Some(cycle) = visit_cycle(dep, graph, state) {
                return Some(cycle);
            }
        }
    }
    state.insert(name.to_string(), 2);
    None
}

struct Checker {
    types: Vec<Type>,
    fn_sigs: HashMap<String, FnSig>,
    structs: HashMap<String, StructInfo>,
    enums: HashMap<String, EnumInfo>,
    top_names: HashMap<String, Span>,
    scopes: Vec<HashMap<String, Local>>,
    ret_type: Type,
    current_fn_name: String,
    reserved_names: Vec<String>,
}

impl Checker {
    fn check_fn(&mut self, f: &FnDecl) -> Result<(), Diagnostic> {
        let sig = self.fn_sigs.get(&f.name).cloned().unwrap();
        self.ret_type = sig.ret.clone();
        self.current_fn_name = f.name.clone();
        self.reserved_names = f.reserved_names.clone();
        self.scopes.clear();
        self.scopes.push(HashMap::new());
        for (i, p) in f.params.iter().enumerate() {
            let ty = sig.params[i].1.clone();
            self.declare_local(&p.name, ty, false, p.name_span)?;
        }
        self.scopes.push(HashMap::new());
        self.check_stmts(&f.body.stmts)?;
        let ret = self.ret_type.clone();
        if let Some(tail) = &f.body.tail {
            self.check_expr(tail, Some(&ret))?;
        } else if ret != Type::Unit && !block_diverges(&f.body) {
            return Err(Diagnostic::new(
                "E_TYPE",
                format!(
                    "function `{}` must return a value of type `{}`",
                    self.current_fn_name, ret
                ),
                f.body.span,
            ));
        }
        self.scopes.clear();
        Ok(())
    }

    fn check_test(&mut self, t: &TestDecl) -> Result<(), Diagnostic> {
        self.ret_type = Type::Unit;
        self.current_fn_name = format!("test `{}`", t.name);
        self.reserved_names = t.reserved_names.clone();
        self.scopes.clear();
        self.scopes.push(HashMap::new());
        self.scopes.push(HashMap::new());
        self.check_stmts(&t.body.stmts)?;
        if let Some(tail) = &t.body.tail {
            self.check_expr(tail, Some(&Type::Unit))?;
        }
        self.scopes.clear();
        Ok(())
    }

    fn lookup_local(&self, name: &str) -> Option<Local> {
        for scope in self.scopes.iter().rev() {
            if let Some(local) = scope.get(name) {
                return Some(local.clone());
            }
        }
        None
    }

    fn declare_local(
        &mut self,
        name: &str,
        ty: Type,
        mutable: bool,
        span: Span,
    ) -> Result<(), Diagnostic> {
        if name == "_" {
            return Err(Diagnostic::new(
                "E_NAME",
                "`_` cannot be used as a binding name",
                span,
            ));
        }
        if is_builtin(name) {
            return Err(Diagnostic::new(
                "E_NAME",
                format!("builtin `{}` is reserved and cannot be rebound", name),
                span,
            ));
        }
        if is_constructor(name) {
            return Err(Diagnostic::new(
                "E_NAME",
                format!("constructor `{}` is reserved and cannot be rebound", name),
                span,
            ));
        }
        if self.top_names.contains_key(name) {
            return Err(Diagnostic::new(
                "E_NAME",
                format!("local `{}` conflicts with top-level declaration `{}`", name, name),
                span,
            ));
        }
        if self.reserved_names.iter().any(|n| n == name) {
            return Err(Diagnostic::new(
                "E_NAME",
                format!(
                    "local `{}` conflicts with a top-level declaration or import alias",
                    name
                ),
                span,
            ));
        }
        for scope in self.scopes.iter() {
            if scope.contains_key(name) {
                return Err(Diagnostic::new(
                    "E_NAME",
                    format!("duplicate local variable `{}`", name),
                    span,
                ));
            }
        }
        if self.scopes.is_empty() {
            self.scopes.push(HashMap::new());
        }
        self.scopes
            .last_mut()
            .unwrap()
            .insert(name.to_string(), Local { ty, mutable });
        Ok(())
    }

    fn check_stmts(&mut self, stmts: &[Stmt]) -> Result<(), Diagnostic> {
        for stmt in stmts {
            match stmt {
                Stmt::Let(s) => {
                    let ann = match &s.ty {
                        Some(te) => Some(self.resolve_type_expr(te)?),
                        None => None,
                    };
                    let actual = self.check_expr(&s.value, ann.as_ref())?;
                    let ty = ann.unwrap_or(actual);
                    self.declare_local(&s.name, ty, s.mutable, s.name_span)?;
                }
                Stmt::Return(s) => {
                    if self.ret_type == Type::Unit {
                        if let Some(v) = &s.value {
                            return Err(Diagnostic::new(
                                "E_TYPE",
                                "cannot return a value from a function returning Unit",
                                v.span,
                            ));
                        }
                    } else {
                        let ret = self.ret_type.clone();
                        match &s.value {
                            Some(v) => {
                                self.check_expr(v, Some(&ret))?;
                            }
                            None => {
                                return Err(Diagnostic::new(
                                    "E_TYPE",
                                    format!("missing return value of type `{}`", ret),
                                    s.span,
                                ));
                            }
                        }
                    }
                }
                Stmt::While(s) => {
                    self.check_expr(&s.cond, Some(&Type::Bool))?;
                    self.check_block(&s.body, None)?;
                }
                Stmt::For(s) => {
                    let it = self.check_expr(&s.iter, None)?;
                    let elem = match it {
                        Type::List(elem) => *elem,
                        other => {
                            return Err(Diagnostic::new(
                                "E_TYPE",
                                format!("`for` loop expects a List, found `{}`", other),
                                s.iter.span,
                            ));
                        }
                    };
                    self.scopes.push(HashMap::new());
                    if let Some((idx_name, idx_span)) = &s.index {
                        self.declare_local(idx_name, Type::Int, false, *idx_span)?;
                    }
                    self.declare_local(&s.item.0, elem, false, s.item.1)?;
                    self.check_block(&s.body, None)?;
                    self.scopes.pop();
                }
                Stmt::Expr(e) => {
                    self.check_expr(e, None)?;
                }
            }
        }
        Ok(())
    }

    fn resolve_type_expr(&self, te: &TypeExpr) -> Result<Type, Diagnostic> {
        match &te.kind {
            TypeExprKind::Named(name) => match name.as_str() {
                "Int" => Ok(Type::Int),
                "Float" => Ok(Type::Float),
                "Bool" => Ok(Type::Bool),
                "String" => Ok(Type::String),
                "List" => Err(Diagnostic::new(
                    "E_TYPE",
                    "`List` requires a type argument, e.g. `List<Int>`",
                    te.span,
                )),
                "Option" => Err(Diagnostic::new(
                    "E_TYPE",
                    "`Option` requires a type argument, e.g. `Option<Int>`",
                    te.span,
                )),
                "Result" => Err(Diagnostic::new(
                    "E_TYPE",
                    "`Result` requires two type arguments, e.g. `Result<Int, String>`",
                    te.span,
                )),
                other => {
                    let is_struct = self
                        .structs
                        .keys()
                        .any(|k| k == other);
                    let is_enum = self.enums.keys().any(|k| k == other);
                    if is_struct {
                        Ok(Type::Struct(other.to_string()))
                    } else if is_enum {
                        Ok(Type::Enum(other.to_string()))
                    } else {
                        Err(Diagnostic::new(
                            "E_TYPE",
                            format!("unknown type `{}`", other),
                            te.span,
                        ))
                    }
                }
            },
            TypeExprKind::List(inner) => {
                let t = self.resolve_type_expr(inner)?;
                Ok(Type::List(Box::new(t)))
            }
            TypeExprKind::Option(inner) => {
                let t = self.resolve_type_expr(inner)?;
                Ok(Type::Option(Box::new(t)))
            }
            TypeExprKind::Result(ok, err) => {
                let ok = self.resolve_type_expr(ok)?;
                let err = self.resolve_type_expr(err)?;
                Ok(Type::Result(Box::new(ok), Box::new(err)))
            }
        }
    }

    fn check_block(&mut self, block: &Block, expected: Option<&Type>) -> Result<Type, Diagnostic> {
        self.scopes.push(HashMap::new());
        let res = self.check_block_inner(block, expected);
        self.scopes.pop();
        res
    }

    fn check_block_inner(
        &mut self,
        block: &Block,
        expected: Option<&Type>,
    ) -> Result<Type, Diagnostic> {
        self.check_stmts(&block.stmts)?;
        if let Some(tail) = &block.tail {
            self.check_expr(tail, expected)
        } else if let Some(exp) = expected {
            if *exp != Type::Unit && !block_diverges(block) {
                Err(Diagnostic::new(
                    "E_TYPE",
                    format!("expected `{}`, found `Unit`", exp),
                    block.span,
                ))
            } else {
                Ok(exp.clone())
            }
        } else {
            Ok(Type::Unit)
        }
    }

    fn check_expr(&mut self, expr: &Expr, expected: Option<&Type>) -> Result<Type, Diagnostic> {
        let actual = self.check_expr_inner(expr, expected)?;
        if let Some(exp) = expected {
            if &actual != exp {
                return Err(Diagnostic::new(
                    "E_TYPE",
                    format!("expected `{}`, found `{}`", exp, actual),
                    expr.span,
                ));
            }
        }
        self.types[expr.id as usize] = actual.clone();
        Ok(actual)
    }

    fn check_expr_inner(&mut self, expr: &Expr, expected: Option<&Type>) -> Result<Type, Diagnostic> {
        match &expr.kind {
            ExprKind::Int(_) => Ok(Type::Int),
            ExprKind::Float(_) => Ok(Type::Float),
            ExprKind::Bool(_) => Ok(Type::Bool),
            ExprKind::String(_) => Ok(Type::String),
            ExprKind::Var(name) => {
                if name == "_" {
                    return Err(Diagnostic::new(
                        "E_NAME",
                        "`_` cannot be used as an expression",
                        expr.span,
                    ));
                }
                if matches!(name.as_str(), "Some" | "Ok" | "Err") {
                    return Err(Diagnostic::new(
                        "E_TYPE",
                        format!("`{}` must be called with one argument", name),
                        expr.span,
                    ));
                }
                if name == "None" {
                    return match expected {
                        Some(Type::Option(inner)) => Ok(Type::Option(inner.clone())),
                        Some(other) => Err(Diagnostic::new(
                            "E_TYPE",
                            format!("expected `{}`, found `None`", other),
                            expr.span,
                        )),
                        None => Err(Diagnostic::new(
                            "E_INFER",
                            "cannot infer type of `None`",
                            expr.span,
                        )
                        .with_help(
                            "add a type annotation, e.g. `let x: Option<Int> = None;`",
                        )),
                    };
                }
                if let Some(local) = self.lookup_local(name) {
                    return Ok(local.ty);
                }
                if is_builtin(name) {
                    return Err(Diagnostic::new(
                        "E_TYPE",
                        format!("builtin `{}` must be called", name),
                        expr.span,
                    ));
                }
                if self.fn_sigs.contains_key(name) {
                    return Err(Diagnostic::new(
                        "E_TYPE",
                        format!("function `{}` cannot be used as a value", name),
                        expr.span,
                    ));
                }
                if self.top_names.contains_key(name) {
                    return Err(Diagnostic::new(
                        "E_TYPE",
                        format!("type `{}` cannot be used as a value", name),
                        expr.span,
                    ));
                }
                Err(Diagnostic::new(
                    "E_NAME",
                    format!("unknown name `{}`", name),
                    expr.span,
                ))
            }
            ExprKind::ListLit(elems) => {
                if elems.is_empty() {
                    match expected {
                        Some(Type::List(inner)) => Ok(Type::List(inner.clone())),
                        Some(exp) => Err(Diagnostic::new(
                            "E_TYPE",
                            format!("expected `{}`, found empty list", exp),
                            expr.span,
                        )),
                        None => Err(Diagnostic::new(
                            "E_INFER",
                            "cannot infer type of empty list",
                            expr.span,
                        )
                        .with_help("add a type annotation, e.g. `let xs: List<Int> = [];`")),
                    }
                } else {
                    let elem_expected: Option<Type> = match expected {
                        Some(Type::List(inner)) => Some((**inner).clone()),
                        _ => None,
                    };
                    let ty = if let Some(e) = elem_expected {
                        self.check_expr(&elems[0], Some(&e))?;
                        e
                    } else {
                        self.check_expr(&elems[0], None)?
                    };
                    for e in &elems[1..] {
                        self.check_expr(e, Some(&ty))?;
                    }
                    Ok(Type::List(Box::new(ty)))
                }
            }
            ExprKind::StructLit {
                name,
                fields,
                ..
            } => {
                let info = if let Some(info) = self.structs.get(name).cloned() {
                    info
                } else if self.enums.contains_key(name) {
                    return Err(Diagnostic::new(
                        "E_TYPE",
                        format!(
                            "`{}` is an enum, not a struct; construct variants with `{}.Variant`",
                            name, name
                        ),
                        expr.span,
                    ));
                } else {
                    return Err(Diagnostic::new(
                        "E_NAME",
                        format!("unknown struct `{}`", name),
                        expr.span,
                    ));
                };
                let mut seen = HashSet::new();
                for (fname, fspan, fexpr) in fields {
                    let Some((_, fty)) = info.fields.iter().find(|(n, _)| n == fname) else {
                        return Err(Diagnostic::new(
                            "E_TYPE",
                            format!("struct `{}` has no field `{}`", name, fname),
                            *fspan,
                        ));
                    };
                    if !seen.insert(fname.clone()) {
                        return Err(Diagnostic::new(
                            "E_TYPE",
                            format!("duplicate field `{}` in struct literal", fname),
                            *fspan,
                        ));
                    }
                    let fty = fty.clone();
                    self.check_expr(fexpr, Some(&fty))?;
                }
                for (fname, _) in &info.fields {
                    if !seen.contains(fname) {
                        return Err(Diagnostic::new(
                            "E_TYPE",
                            format!("missing field `{}` in struct `{}`", fname, name),
                            expr.span,
                        ));
                    }
                }
                Ok(Type::Struct(name.clone()))
            }
            ExprKind::Unary { op, expr: inner } => match op {
                UnaryOp::Not => {
                    self.check_expr(inner, Some(&Type::Bool))?;
                    Ok(Type::Bool)
                }
                UnaryOp::Neg => {
                    let t = self.check_expr(inner, None)?;
                    if t.is_numeric() {
                        Ok(t)
                    } else {
                        Err(Diagnostic::new(
                            "E_TYPE",
                            format!("cannot apply unary `-` to type `{}`", t),
                            expr.span,
                        ))
                    }
                }
            },
            ExprKind::Binary { op, left, right } => self.check_binary(*op, left, right, expr.span),
            ExprKind::Assign { target, value } => {
                let ExprKind::Var(name) = &target.kind else {
                    return Err(Diagnostic::new(
                        "E_MUT",
                        "assignment target must be a mutable local variable",
                        target.span,
                    ));
                };
                let Some(local) = self.lookup_local(name) else {
                    if is_builtin(name)
                        || is_constructor(name)
                        || self.fn_sigs.contains_key(name)
                        || self.top_names.contains_key(name)
                    {
                        return Err(Diagnostic::new(
                            "E_MUT",
                            format!("cannot assign to non-local `{}`", name),
                            target.span,
                        ));
                    }
                    return Err(Diagnostic::new(
                        "E_NAME",
                        format!("unknown variable `{}`", name),
                        target.span,
                    ));
                };
                if !local.mutable {
                    return Err(Diagnostic::new(
                        "E_MUT",
                        format!(
                            "cannot assign to immutable variable `{}`; declare it with `let mut`",
                            name
                        ),
                        target.span,
                    ));
                }
                self.check_expr(value, Some(&local.ty))?;
                self.types[target.id as usize] = local.ty;
                Ok(Type::Unit)
            }
            ExprKind::Call { callee, args } => self.check_call(callee, args, expected, expr.span),
            ExprKind::Field {
                base,
                name,
                name_span,
            } => self.check_field(base, name, *name_span, expr.span),
            ExprKind::Index { base, index } => {
                let bt = self.check_expr(base, None)?;
                match bt {
                    Type::List(elem) => {
                        self.check_expr(index, Some(&Type::Int))?;
                        Ok(*elem)
                    }
                    other => Err(Diagnostic::new(
                        "E_TYPE",
                        format!("cannot index value of type `{}`", other),
                        expr.span,
                    )),
                }
            }
            ExprKind::If {
                cond,
                then_block,
                else_branch,
            } => {
                self.check_expr(cond, Some(&Type::Bool))?;
                self.check_if(then_block, else_branch, expected)
            }
            ExprKind::Match { scrutinee, arms } => {
                self.check_match(scrutinee, arms, expected, expr.span)
            }
            ExprKind::Try(inner) => self.check_try(inner, expr.span),
            ExprKind::Block(block) => self.check_block(block, expected),
        }
    }

    fn check_binary(
        &mut self,
        op: BinaryOp,
        left: &Expr,
        right: &Expr,
        span: Span,
    ) -> Result<Type, Diagnostic> {
        match op {
            BinaryOp::And | BinaryOp::Or => {
                self.check_expr(left, Some(&Type::Bool))?;
                self.check_expr(right, Some(&Type::Bool))?;
                Ok(Type::Bool)
            }
            BinaryOp::Eq | BinaryOp::Ne => {
                let lt = self.check_expr(left, None)?;
                self.check_expr(right, Some(&lt))?;
                if matches!(
                    lt,
                    Type::Int
                        | Type::Float
                        | Type::Bool
                        | Type::String
                        | Type::Enum(_)
                        | Type::Option(_)
                        | Type::Result(_, _)
                ) {
                    Ok(Type::Bool)
                } else {
                    Err(Diagnostic::new(
                        "E_TYPE",
                        format!("cannot compare values of type `{}`", lt),
                        span,
                    ))
                }
            }
            BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge => {
                let lt = self.check_expr(left, None)?;
                self.check_expr(right, Some(&lt))?;
                if matches!(lt, Type::Int | Type::Float | Type::String) {
                    Ok(Type::Bool)
                } else {
                    Err(Diagnostic::new(
                        "E_TYPE",
                        format!("cannot order values of type `{}`", lt),
                        span,
                    ))
                }
            }
            BinaryOp::Add => {
                let lt = self.check_expr(left, None)?;
                self.check_expr(right, Some(&lt))?;
                if matches!(lt, Type::Int | Type::Float | Type::String) {
                    Ok(lt)
                } else {
                    Err(Diagnostic::new(
                        "E_TYPE",
                        format!("operator `+` is not supported for type `{}`", lt),
                        span,
                    ))
                }
            }
            BinaryOp::Sub | BinaryOp::Mul | BinaryOp::Div => {
                let lt = self.check_expr(left, None)?;
                self.check_expr(right, Some(&lt))?;
                if lt.is_numeric() {
                    Ok(lt)
                } else {
                    Err(Diagnostic::new(
                        "E_TYPE",
                        format!("operator is not supported for type `{}`", lt),
                        span,
                    ))
                }
            }
            BinaryOp::Rem => {
                let lt = self.check_expr(left, None)?;
                self.check_expr(right, Some(&lt))?;
                if lt == Type::Int {
                    Ok(Type::Int)
                } else {
                    Err(Diagnostic::new(
                        "E_TYPE",
                        format!("operator `%` requires Int operands, found `{}`", lt),
                        span,
                    ))
                }
            }
        }
    }

    fn check_call(
        &mut self,
        callee: &Expr,
        args: &[Expr],
        expected: Option<&Type>,
        span: Span,
    ) -> Result<Type, Diagnostic> {
        if let ExprKind::Var(name) = &callee.kind {
            if is_constructor(name) {
                let ty = self.check_constructor(name, args, expected, span)?;
                self.types[callee.id as usize] = Type::Unit;
                return Ok(ty);
            }
            if is_builtin(name) {
                let ty = self.check_builtin(name, args, span)?;
                self.types[callee.id as usize] = Type::Unit;
                return Ok(ty);
            }
            if let Some(sig) = self.fn_sigs.get(name).cloned() {
                if name == "main" {
                    return Err(Diagnostic::new(
                        "E_CALL",
                        "`main` cannot be called",
                        callee.span,
                    ));
                }
                if args.len() != sig.params.len() {
                    return Err(Diagnostic::new(
                        "E_CALL",
                        format!(
                            "function `{}` expects {} argument(s), found {}",
                            name,
                            sig.params.len(),
                            args.len()
                        ),
                        span,
                    ));
                }
                for (arg, (_, pty)) in args.iter().zip(sig.params.iter()) {
                    let pty = pty.clone();
                    self.check_expr(arg, Some(&pty))?;
                }
                self.types[callee.id as usize] = Type::Unit;
                return Ok(sig.ret.clone());
            }
            if self.lookup_local(name).is_some() {
                return Err(Diagnostic::new(
                    "E_CALL",
                    format!("local variable `{}` is not callable", name),
                    callee.span,
                ));
            }
            if self.top_names.contains_key(name) {
                return Err(Diagnostic::new(
                    "E_CALL",
                    format!("`{}` is not callable", name),
                    callee.span,
                ));
            }
            return Err(Diagnostic::new(
                "E_NAME",
                format!("unknown function `{}`", name),
                callee.span,
            ));
        }

        if let ExprKind::Field {
            base,
            name: variant,
            name_span,
        } = &callee.kind
        {
            if let ExprKind::Var(ename) = &base.kind {
                if let Some(info) = self.enums.get(ename).cloned() {
                    let Some(vinfo) = info.variants.iter().find(|v| v.name == *variant).cloned()
                    else {
                        return Err(Diagnostic::new(
                            "E_NAME",
                            format!("enum `{}` has no variant `{}`", ename, variant),
                            *name_span,
                        ));
                    };
                    if args.len() != vinfo.payload.len() {
                        return Err(Diagnostic::new(
                            "E_CALL",
                            format!(
                                "variant `{}.{}` expects {} argument(s), found {}",
                                ename,
                                variant,
                                vinfo.payload.len(),
                                args.len()
                            ),
                            span,
                        ));
                    }
                    for (arg, pty) in args.iter().zip(vinfo.payload.iter()) {
                        let pty = pty.clone();
                        self.check_expr(arg, Some(&pty))?;
                    }
                    self.types[callee.id as usize] = Type::Unit;
                    self.types[base.id as usize] = Type::Unit;
                    return Ok(Type::Enum(ename.clone()));
                }
            }
            let t = self.check_expr(callee, None)?;
            return Err(Diagnostic::new(
                "E_CALL",
                format!("value of type `{}` is not callable", t),
                callee.span,
            ));
        }

        let t = self.check_expr(callee, None)?;
        Err(Diagnostic::new(
            "E_CALL",
            format!("value of type `{}` is not callable", t),
            callee.span,
        ))
    }

    fn check_builtin(
        &mut self,
        name: &str,
        args: &[Expr],
        span: Span,
    ) -> Result<Type, Diagnostic> {
        match name {
            "println" | "print" | "eprintln" => {
                for a in args {
                    let t = self.check_expr(a, None)?;
                    if !t.is_printable() {
                        return Err(Diagnostic::new(
                            "E_TYPE",
                            format!("cannot pass value of type `{}` to `{}`", t, name),
                            a.span,
                        ));
                    }
                }
                Ok(Type::Unit)
            }
            "len" => {
                if args.len() != 1 {
                    return Err(Diagnostic::new(
                        "E_CALL",
                        format!("`len` expects 1 argument, found {}", args.len()),
                        span,
                    ));
                }
                let t = self.check_expr(&args[0], None)?;
                match t {
                    Type::List(_) | Type::String => Ok(Type::Int),
                    other => Err(Diagnostic::new(
                        "E_TYPE",
                        format!("`len` expects List<T> or String, found `{}`", other),
                        args[0].span,
                    )),
                }
            }
            "str" => {
                if args.len() != 1 {
                    return Err(Diagnostic::new(
                        "E_CALL",
                        format!("`str` expects 1 argument, found {}", args.len()),
                        span,
                    ));
                }
                let t = self.check_expr(&args[0], None)?;
                if !t.is_printable() {
                    return Err(Diagnostic::new(
                        "E_TYPE",
                        format!("cannot convert value of type `{}` to String", t),
                        args[0].span,
                    ));
                }
                Ok(Type::String)
            }
            "assert" => {
                if args.len() != 1 {
                    return Err(Diagnostic::new(
                        "E_CALL",
                        format!("`assert` expects 1 argument, found {}", args.len()),
                        span,
                    ));
                }
                self.check_expr(&args[0], Some(&Type::Bool))?;
                Ok(Type::Unit)
            }
            "now_ms" => {
                if !args.is_empty() {
                    return Err(Diagnostic::new(
                        "E_CALL",
                        format!("`now_ms` expects 0 arguments, found {}", args.len()),
                        span,
                    ));
                }
                Ok(Type::Int)
            }
            "sleep" => {
                if args.len() != 1 {
                    return Err(Diagnostic::new(
                        "E_CALL",
                        format!("`sleep` expects 1 argument, found {}", args.len()),
                        span,
                    ));
                }
                self.check_expr(&args[0], Some(&Type::Int))?;
                Ok(Type::Unit)
            }
            _ => unreachable!("unknown builtin"),
        }
    }

    fn check_constructor(
        &mut self,
        name: &str,
        args: &[Expr],
        expected: Option<&Type>,
        span: Span,
    ) -> Result<Type, Diagnostic> {
        if name == "None" {
            return Err(Diagnostic::new(
                "E_CALL",
                "`None` is not callable; write `None` without parentheses",
                span,
            ));
        }
        if args.len() != 1 {
            return Err(Diagnostic::new(
                "E_CALL",
                format!("`{}` expects 1 argument, found {}", name, args.len()),
                span,
            ));
        }
        match name {
            "Some" => match expected {
                Some(Type::Option(inner)) => {
                    let inner = (**inner).clone();
                    self.check_expr(&args[0], Some(&inner))?;
                    Ok(Type::Option(Box::new(inner)))
                }
                Some(other) => Err(Diagnostic::new(
                    "E_TYPE",
                    format!("expected `{}`, found `Some(...)`", other),
                    span,
                )),
                None => {
                    let inner = self.check_expr(&args[0], None)?;
                    Ok(Type::Option(Box::new(inner)))
                }
            },
            "Ok" => match expected {
                Some(Type::Result(ok, err)) => {
                    let ok = (**ok).clone();
                    self.check_expr(&args[0], Some(&ok))?;
                    Ok(Type::Result(Box::new(ok), err.clone()))
                }
                Some(other) => Err(Diagnostic::new(
                    "E_TYPE",
                    format!("expected `{}`, found `Ok(...)`", other),
                    span,
                )),
                None => Err(Diagnostic::new(
                    "E_INFER",
                    "cannot infer the error type of `Ok`",
                    span,
                )
                .with_help(
                    "add a type annotation, e.g. `let x: Result<Int, String> = Ok(1);`",
                )),
            },
            "Err" => match expected {
                Some(Type::Result(ok, err)) => {
                    let err = (**err).clone();
                    self.check_expr(&args[0], Some(&err))?;
                    Ok(Type::Result(ok.clone(), Box::new(err)))
                }
                Some(other) => Err(Diagnostic::new(
                    "E_TYPE",
                    format!("expected `{}`, found `Err(...)`", other),
                    span,
                )),
                None => Err(Diagnostic::new(
                    "E_INFER",
                    "cannot infer the success type of `Err`",
                    span,
                )
                .with_help(
                    "add a type annotation, e.g. `let x: Result<Int, String> = Err(\"bad\");`",
                )),
            },
            _ => unreachable!("unknown constructor"),
        }
    }

    fn check_try(&mut self, inner: &Expr, span: Span) -> Result<Type, Diagnostic> {
        let inner_ty = self.check_expr(inner, None)?;
        let ret_ty = self.ret_type.clone();
        match &inner_ty {
            Type::Option(payload) => match &ret_ty {
                Type::Option(_) => Ok((**payload).clone()),
                other => Err(Diagnostic::new(
                    "E_TYPE",
                    format!(
                        "`?` on `Option<{}>` requires the enclosing function to return `Option<...>`, but it returns `{}`",
                        payload, other
                    ),
                    span,
                )),
            },
            Type::Result(ok, err) => match &ret_ty {
                Type::Result(_, ret_err) if ret_err == err => Ok((**ok).clone()),
                other => Err(Diagnostic::new(
                    "E_TYPE",
                    format!(
                        "`?` on `Result<{}, {}>` requires the enclosing function to return `Result<..., {}>`, but it returns `{}`",
                        ok, err, err, other
                    ),
                    span,
                )),
            },
            other => Err(Diagnostic::new(
                "E_TYPE",
                format!(
                    "`?` expects `Option<T>` or `Result<T, E>`, found `{}`",
                    other
                ),
                span,
            )),
        }
    }

    fn check_field(
        &mut self,
        base: &Expr,
        name: &str,
        name_span: Span,
        expr_span: Span,
    ) -> Result<Type, Diagnostic> {
        if let ExprKind::Var(ename) = &base.kind {
            if let Some(info) = self.enums.get(ename).cloned() {
                let Some(vinfo) = info.variants.iter().find(|v| v.name == name) else {
                    return Err(Diagnostic::new(
                        "E_NAME",
                        format!("enum `{}` has no variant `{}`", ename, name),
                        name_span,
                    ));
                };
                if !vinfo.payload.is_empty() {
                    return Err(Diagnostic::new(
                        "E_TYPE",
                        format!(
                            "variant `{}.{}` requires {} argument(s)",
                            ename,
                            name,
                            vinfo.payload.len()
                        ),
                        expr_span,
                    ));
                }
                self.types[base.id as usize] = Type::Unit;
                return Ok(Type::Enum(ename.clone()));
            }
        }
        let bt = self.check_expr(base, None)?;
        match bt {
            Type::Struct(sname) => {
                let info = self.structs.get(&sname).cloned().unwrap();
                if let Some((_, ft)) = info.fields.iter().find(|(n, _)| n == name) {
                    Ok(ft.clone())
                } else {
                    Err(Diagnostic::new(
                        "E_TYPE",
                        format!("struct `{}` has no field `{}`", sname, name),
                        name_span,
                    ))
                }
            }
            other => Err(Diagnostic::new(
                "E_TYPE",
                format!("type `{}` has no field `{}`", other, name),
                name_span,
            )),
        }
    }

    fn check_if(
        &mut self,
        then_block: &Block,
        else_branch: &Option<ElseBranch>,
        expected: Option<&Type>,
    ) -> Result<Type, Diagnostic> {
        let Some(else_b) = else_branch else {
            self.check_block(then_block, None)?;
            return Ok(Type::Unit);
        };
        if let Some(exp) = expected {
            self.check_block(then_block, Some(exp))?;
            self.check_else(else_b, Some(exp))?;
            return Ok(exp.clone());
        }
        let then_div = block_diverges(then_block);
        let else_div = match else_b {
            ElseBranch::Block(b) => block_diverges(b),
            ElseBranch::If(e) => expr_diverges(e),
        };
        if then_div && else_div {
            self.check_block(then_block, None)?;
            self.check_else(else_b, None)?;
            Ok(Type::Unit)
        } else if then_div {
            self.check_block(then_block, None)?;
            self.check_else(else_b, None)
        } else {
            let tt = self.check_block(then_block, None)?;
            self.check_else(else_b, Some(&tt))?;
            Ok(tt)
        }
    }

    fn check_else(
        &mut self,
        else_b: &ElseBranch,
        expected: Option<&Type>,
    ) -> Result<Type, Diagnostic> {
        match else_b {
            ElseBranch::Block(b) => self.check_block(b, expected),
            ElseBranch::If(e) => self.check_expr(e, expected),
        }
    }

    fn check_match(
        &mut self,
        scrutinee: &Expr,
        arms: &[MatchArm],
        expected: Option<&Type>,
        span: Span,
    ) -> Result<Type, Diagnostic> {
        let scrut_ty = self.check_expr(scrutinee, None)?;
        let mut coverage = Coverage::default();
        let mut result_ty: Option<Type> = None;

        for (i, arm) in arms.iter().enumerate() {
            if arm.pattern.is_catch_all() && i + 1 != arms.len() {
                return Err(Diagnostic::new(
                    "E_MATCH_ORDER",
                    "catch-all pattern must be the last match arm",
                    arm.pattern.span,
                ));
            }
            self.scopes.push(HashMap::new());
            let mut bound = HashSet::new();
            if let Err(e) = self.check_pattern(&arm.pattern, &scrut_ty, &mut coverage, &mut bound)
            {
                self.scopes.pop();
                return Err(e);
            }
            let body_div = expr_diverges(&arm.body);
            let body_res: Result<(), Diagnostic> = if let Some(exp) = expected {
                self.check_expr(&arm.body, Some(exp)).map(|_| ())
            } else if let Some(rt) = result_ty.clone() {
                if body_div {
                    self.check_expr(&arm.body, None).map(|_| ())
                } else {
                    self.check_expr(&arm.body, Some(&rt)).map(|_| ())
                }
            } else if body_div {
                self.check_expr(&arm.body, None).map(|_| ())
            } else {
                match self.check_expr(&arm.body, None) {
                    Ok(t) => {
                        result_ty = Some(t);
                        Ok(())
                    }
                    Err(e) => Err(e),
                }
            };
            self.scopes.pop();
            body_res?;
        }

        if !coverage.catch_all {
            match &scrut_ty {
                Type::Enum(name) => {
                    let info = self.enums.get(name).cloned().unwrap();
                    for v in &info.variants {
                        if !coverage.variants.contains(&v.name) {
                            return Err(Diagnostic::new(
                                "E_MATCH_NOT_EXHAUSTIVE",
                                format!(
                                    "non-exhaustive match: missing variant `{}.{}`",
                                    name, v.name
                                ),
                                span,
                            ));
                        }
                    }
                }
                Type::Bool => {
                    let mut missing = Vec::new();
                    if !coverage.bools.contains(&true) {
                        missing.push("true");
                    }
                    if !coverage.bools.contains(&false) {
                        missing.push("false");
                    }
                    if !missing.is_empty() {
                        return Err(Diagnostic::new(
                            "E_MATCH_NOT_EXHAUSTIVE",
                            format!("non-exhaustive match: missing {}", missing.join(" and ")),
                            span,
                        ));
                    }
                }
                Type::Option(_) => {
                    let mut missing = Vec::new();
                    if !coverage.option_some {
                        missing.push("`Some`");
                    }
                    if !coverage.option_none {
                        missing.push("`None`");
                    }
                    if !missing.is_empty() {
                        return Err(Diagnostic::new(
                            "E_MATCH_NOT_EXHAUSTIVE",
                            format!("non-exhaustive match: missing {}", missing.join(" and ")),
                            span,
                        ));
                    }
                }
                Type::Result(_, _) => {
                    let mut missing = Vec::new();
                    if !coverage.result_ok {
                        missing.push("`Ok`");
                    }
                    if !coverage.result_err {
                        missing.push("`Err`");
                    }
                    if !missing.is_empty() {
                        return Err(Diagnostic::new(
                            "E_MATCH_NOT_EXHAUSTIVE",
                            format!("non-exhaustive match: missing {}", missing.join(" and ")),
                            span,
                        ));
                    }
                }
                other => {
                    return Err(Diagnostic::new(
                        "E_MATCH_NOT_EXHAUSTIVE",
                        format!(
                            "non-exhaustive match on `{}`: add a `_` or binding arm",
                            other
                        ),
                        span,
                    ));
                }
            }
        }

        if let Some(exp) = expected {
            Ok(exp.clone())
        } else {
            Ok(result_ty.unwrap_or(Type::Unit))
        }
    }

    fn check_pattern(
        &mut self,
        pat: &Pattern,
        scrut_ty: &Type,
        coverage: &mut Coverage,
        bound: &mut HashSet<String>,
    ) -> Result<(), Diagnostic> {
        match &pat.kind {
            PatternKind::Wildcard => {
                coverage.catch_all = true;
                Ok(())
            }
            PatternKind::Bind(name) => {
                if !bound.insert(name.clone()) {
                    return Err(Diagnostic::new(
                        "E_MATCH",
                        format!("duplicate binding `{}` in pattern", name),
                        pat.span,
                    ));
                }
                coverage.catch_all = true;
                let ty = scrut_ty.clone();
                self.declare_local(name, ty, false, pat.span)
            }
            PatternKind::Int(v) => {
                if *scrut_ty != Type::Int {
                    return Err(Diagnostic::new(
                        "E_MATCH",
                        format!("integer pattern cannot match value of type `{}`", scrut_ty),
                        pat.span,
                    ));
                }
                if !coverage.ints.insert(*v) {
                    return Err(Diagnostic::new(
                        "E_MATCH",
                        format!("duplicate match arm for `{}`", v),
                        pat.span,
                    ));
                }
                Ok(())
            }
            PatternKind::String(s) => {
                if *scrut_ty != Type::String {
                    return Err(Diagnostic::new(
                        "E_MATCH",
                        format!("string pattern cannot match value of type `{}`", scrut_ty),
                        pat.span,
                    ));
                }
                if !coverage.strings.insert(s.clone()) {
                    return Err(Diagnostic::new(
                        "E_MATCH",
                        format!("duplicate match arm for `{:?}`", s),
                        pat.span,
                    ));
                }
                Ok(())
            }
            PatternKind::Bool(b) => {
                if *scrut_ty != Type::Bool {
                    return Err(Diagnostic::new(
                        "E_MATCH",
                        format!("boolean pattern cannot match value of type `{}`", scrut_ty),
                        pat.span,
                    ));
                }
                if !coverage.bools.insert(*b) {
                    return Err(Diagnostic::new(
                        "E_MATCH",
                        format!("duplicate match arm for `{}`", b),
                        pat.span,
                    ));
                }
                Ok(())
            }
            PatternKind::Variant {
                enum_name,
                enum_span,
                variant,
                variant_span,
                args,
            } => {
                let Type::Enum(scrut_enum) = scrut_ty else {
                    return Err(Diagnostic::new(
                        "E_MATCH",
                        format!("variant pattern cannot match value of type `{}`", scrut_ty),
                        pat.span,
                    ));
                };
                if scrut_enum != enum_name {
                    return Err(Diagnostic::new(
                        "E_MATCH",
                        format!(
                            "pattern matches enum `{}` but scrutinee has type `{}`",
                            enum_name, scrut_ty
                        ),
                        *enum_span,
                    ));
                }
                let info = self.enums.get(enum_name).cloned().unwrap();
                let Some(vinfo) = info.variants.iter().find(|v| v.name == *variant).cloned()
                else {
                    return Err(Diagnostic::new(
                        "E_NAME",
                        format!("enum `{}` has no variant `{}`", enum_name, variant),
                        *variant_span,
                    ));
                };
                if args.len() != vinfo.payload.len() {
                    return Err(Diagnostic::new(
                        "E_MATCH",
                        format!(
                            "variant `{}.{}` expects {} payload pattern(s), found {}",
                            enum_name,
                            variant,
                            vinfo.payload.len(),
                            args.len()
                        ),
                        pat.span,
                    ));
                }
                if !coverage.variants.insert(variant.clone()) {
                    return Err(Diagnostic::new(
                        "E_MATCH",
                        format!("duplicate match arm for variant `{}.{}`", enum_name, variant),
                        pat.span,
                    ));
                }
                for (arg_pat, pty) in args.iter().zip(vinfo.payload.iter()) {
                    let pty = pty.clone();
                    self.check_payload_pattern(arg_pat, &pty, bound)?;
                }
                Ok(())
            }
            PatternKind::OptionSome(inner) => {
                let Type::Option(payload) = scrut_ty else {
                    return Err(Diagnostic::new(
                        "E_MATCH",
                        format!("option pattern cannot match value of type `{}`", scrut_ty),
                        pat.span,
                    ));
                };
                if coverage.option_some {
                    return Err(Diagnostic::new(
                        "E_MATCH",
                        "duplicate match arm for `Some`",
                        pat.span,
                    ));
                }
                coverage.option_some = true;
                let payload = (**payload).clone();
                self.check_payload_pattern(inner, &payload, bound)
            }
            PatternKind::OptionNone => {
                if !matches!(scrut_ty, Type::Option(_)) {
                    return Err(Diagnostic::new(
                        "E_MATCH",
                        format!("option pattern cannot match value of type `{}`", scrut_ty),
                        pat.span,
                    ));
                }
                if coverage.option_none {
                    return Err(Diagnostic::new(
                        "E_MATCH",
                        "duplicate match arm for `None`",
                        pat.span,
                    ));
                }
                coverage.option_none = true;
                Ok(())
            }
            PatternKind::ResultOk(inner) => {
                let Type::Result(ok, _) = scrut_ty else {
                    return Err(Diagnostic::new(
                        "E_MATCH",
                        format!("result pattern cannot match value of type `{}`", scrut_ty),
                        pat.span,
                    ));
                };
                if coverage.result_ok {
                    return Err(Diagnostic::new(
                        "E_MATCH",
                        "duplicate match arm for `Ok`",
                        pat.span,
                    ));
                }
                coverage.result_ok = true;
                let ok = (**ok).clone();
                self.check_payload_pattern(inner, &ok, bound)
            }
            PatternKind::ResultErr(inner) => {
                let Type::Result(_, err) = scrut_ty else {
                    return Err(Diagnostic::new(
                        "E_MATCH",
                        format!("result pattern cannot match value of type `{}`", scrut_ty),
                        pat.span,
                    ));
                };
                if coverage.result_err {
                    return Err(Diagnostic::new(
                        "E_MATCH",
                        "duplicate match arm for `Err`",
                        pat.span,
                    ));
                }
                coverage.result_err = true;
                let err = (**err).clone();
                self.check_payload_pattern(inner, &err, bound)
            }
        }
    }

    fn check_payload_pattern(
        &mut self,
        pat: &Pattern,
        payload_ty: &Type,
        bound: &mut HashSet<String>,
    ) -> Result<(), Diagnostic> {
        match &pat.kind {
            PatternKind::Wildcard => Ok(()),
            PatternKind::Bind(name) => {
                if !bound.insert(name.clone()) {
                    return Err(Diagnostic::new(
                        "E_MATCH",
                        format!("duplicate binding `{}` in pattern", name),
                        pat.span,
                    ));
                }
                let ty = payload_ty.clone();
                self.declare_local(name, ty, false, pat.span)
            }
            _ => Err(Diagnostic::new(
                "E_MATCH",
                "payload pattern must be `_` or a binding name",
                pat.span,
            )),
        }
    }
}

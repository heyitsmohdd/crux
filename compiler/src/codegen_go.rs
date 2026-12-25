use crate::ast::*;
use crate::checker::Checked;
use crate::diag::{line_of, Diagnostic, SourceFile, Span};
use crate::types::{is_builtin, is_constructor, Type};

#[allow(dead_code)]
pub fn generate_program(
    program: &Program,
    checked: &Checked,
    file: &str,
    source: &str,
) -> Result<String, Diagnostic> {
    let files = [SourceFile {
        path: file.to_string(),
        source: source.to_string(),
    }];
    generate_program_with_files(program, checked, &files)
}

pub fn generate_program_with_files(
    program: &Program,
    checked: &Checked,
    files: &[SourceFile],
) -> Result<String, Diagnostic> {
    if !checked.has_main {
        return Err(Diagnostic::new(
            "E_NAME",
            "program has no `main` function",
            Span::new(0, 0),
        ));
    }
    generate(program, checked, files, false)
}

#[allow(dead_code)]
pub fn generate_tests(
    program: &Program,
    checked: &Checked,
    file: &str,
    source: &str,
) -> Result<String, Diagnostic> {
    let files = [SourceFile {
        path: file.to_string(),
        source: source.to_string(),
    }];
    generate_tests_with_files(program, checked, &files)
}

pub fn generate_tests_with_files(
    program: &Program,
    checked: &Checked,
    files: &[SourceFile],
) -> Result<String, Diagnostic> {
    if !checked.has_tests {
        return Err(Diagnostic::new(
            "E_NAME",
            "no tests found in file",
            Span::new(0, 0),
        ));
    }
    generate(program, checked, files, true)
}

fn generate(
    program: &Program,
    checked: &Checked,
    files: &[SourceFile],
    include_tests: bool,
) -> Result<String, Diagnostic> {
    let need_option_result = checked_uses_option_result(checked);
    let mut gen = GoGen {
        program,
        checked,
        files,
        out: String::new(),
        tmp_counter: 0,
        use_fmt: need_option_result,
        use_os: false,
        use_reflect: false,
        use_time: false,
        use_testing: false,
        need_assert: false,
        need_println: false,
        need_print: false,
        need_eprintln: false,
        need_sleep: false,
        need_option_result,
        current_fn_main: false,
        current_ret: Type::Unit,
        go_returns_nothing: false,
    };

    gen.emit_type_decls();
    for item in &program.items {
        if let Item::Fn(f) = item {
            gen.emit_fn(f)?;
        }
    }
    if include_tests {
        if !checked.has_main {
            gen.emit(0, "func main() {}");
            gen.emit(0, "");
        }
        let mut idx = 0usize;
        for item in &program.items {
            if let Item::Test(t) = item {
                gen.emit_test(t, idx)?;
                idx += 1;
            }
        }
    }

    let mut out = String::from("package main\n\n");
    let mut imports = Vec::new();
    if gen.use_fmt {
        imports.push("__cx_fmt \"fmt\"");
    }
    if gen.use_os {
        imports.push("__cx_os \"os\"");
    }
    if gen.use_reflect {
        imports.push("__cx_reflect \"reflect\"");
    }
    if gen.use_testing {
        imports.push("__cx_testing \"testing\"");
    }
    if gen.use_time {
        imports.push("__cx_time \"time\"");
    }
    if !imports.is_empty() {
        out.push_str("import (\n");
        for imp in imports {
            out.push('\t');
            out.push_str(imp);
            out.push('\n');
        }
        out.push_str(")\n\n");
    }
    if gen.need_assert {
        out.push_str("func __cx_assert(cond bool, where string) struct{} {\n\tif !cond {\n\t\tpanic(where + \": assertion failed\")\n\t}\n\treturn struct{}{}\n}\n\n");
    }
    if gen.need_println {
        out.push_str("func __cx_println(args ...any) struct{} {\n\t__cx_fmt.Println(args...)\n\treturn struct{}{}\n}\n\n");
    }
    if gen.need_print {
        out.push_str("func __cx_print(args ...any) struct{} {\n\t__cx_fmt.Print(args...)\n\treturn struct{}{}\n}\n\n");
    }
    if gen.need_eprintln {
        out.push_str("func __cx_eprintln(args ...any) struct{} {\n\t__cx_fmt.Fprintln(__cx_os.Stderr, args...)\n\treturn struct{}{}\n}\n\n");
    }
    if gen.need_sleep {
        out.push_str("func __cx_sleep(ms int64) struct{} {\n\t__cx_time.Sleep(__cx_time.Duration(ms) * __cx_time.Millisecond)\n\treturn struct{}{}\n}\n\n");
    }
    out.push_str(&gen.out);
    Ok(out)
}

struct GoGen<'a> {
    program: &'a Program,
    checked: &'a Checked,
    files: &'a [SourceFile],
    out: String,
    tmp_counter: usize,
    use_fmt: bool,
    use_os: bool,
    use_reflect: bool,
    use_time: bool,
    use_testing: bool,
    need_assert: bool,
    need_println: bool,
    need_print: bool,
    need_eprintln: bool,
    need_sleep: bool,
    need_option_result: bool,
    current_fn_main: bool,
    current_ret: Type,
    go_returns_nothing: bool,
}

fn type_uses_option_result(ty: &Type) -> bool {
    match ty {
        Type::Option(_) | Type::Result(_, _) => true,
        Type::List(inner) => type_uses_option_result(inner),
        _ => false,
    }
}

fn checked_uses_option_result(checked: &Checked) -> bool {
    if checked.types.iter().any(type_uses_option_result) {
        return true;
    }
    if checked.fn_sigs.values().any(|sig| {
        sig.params.iter().any(|(_, t)| type_uses_option_result(t))
            || type_uses_option_result(&sig.ret)
    }) {
        return true;
    }
    if checked
        .structs
        .values()
        .any(|info| info.fields.iter().any(|(_, t)| type_uses_option_result(t)))
    {
        return true;
    }
    checked.enums.values().any(|info| {
        info.variants
            .iter()
            .any(|v| v.payload.iter().any(type_uses_option_result))
    })
}

fn go_keyword_or_predeclared(name: &str) -> bool {
    matches!(
        name,
        "break"
            | "default"
            | "func"
            | "interface"
            | "select"
            | "case"
            | "defer"
            | "go"
            | "map"
            | "struct"
            | "chan"
            | "else"
            | "goto"
            | "package"
            | "switch"
            | "const"
            | "fallthrough"
            | "if"
            | "range"
            | "type"
            | "continue"
            | "for"
            | "import"
            | "return"
            | "var"
            | "append"
            | "cap"
            | "close"
            | "complex"
            | "copy"
            | "delete"
            | "imag"
            | "len"
            | "make"
            | "new"
            | "panic"
            | "print"
            | "println"
            | "real"
            | "recover"
            | "any"
            | "bool"
            | "byte"
            | "comparable"
            | "complex64"
            | "complex128"
            | "error"
            | "float32"
            | "float64"
            | "int"
            | "int8"
            | "int16"
            | "int32"
            | "int64"
            | "rune"
            | "string"
            | "uint"
            | "uint8"
            | "uint16"
            | "uint32"
            | "uint64"
            | "uintptr"
            | "true"
            | "false"
            | "iota"
            | "nil"
            | "main"
            | "init"
    )
}

fn go_ident(name: &str) -> String {
    if let Some((module, member)) = name.split_once('.') {
        let module: String = module
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' })
            .collect();
        return format!("__cx_mod_{}__{}", module, go_ident(member));
    }
    if go_keyword_or_predeclared(name) {
        format!("__cx_id_{}", name)
    } else {
        name.to_string()
    }
}

fn go_string_lit(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 || c as u32 == 0x7f => {
                out.push_str(&format!("\\x{:02x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn go_float_lit(v: f64) -> String {
    let mut s = format!("{}", v);
    if !s.contains('.') && !s.contains('e') && !s.contains('E') {
        s.push_str(".0");
    }
    s
}

fn is_simple(expr: &Expr) -> bool {
    match &expr.kind {
        ExprKind::Int(_)
        | ExprKind::Float(_)
        | ExprKind::Bool(_)
        | ExprKind::String(_)
        | ExprKind::Var(_) => true,
        ExprKind::ListLit(elems) => elems.iter().all(is_simple),
        ExprKind::StructLit { fields, .. } => fields.iter().all(|(_, _, e)| is_simple(e)),
        ExprKind::Unary { expr, .. } => is_simple(expr),
        ExprKind::Binary { left, right, .. } => is_simple(left) && is_simple(right),
        ExprKind::Assign { .. } => false,
        ExprKind::Call { callee, args } => {
            args.iter().all(is_simple)
                && (matches!(callee.kind, ExprKind::Var(_))
                    || matches!(&callee.kind, ExprKind::Field { base, .. } if matches!(base.kind, ExprKind::Var(_))))
        }
        ExprKind::Field { base, .. } => is_simple(base),
        ExprKind::Index { base, index } => is_simple(base) && is_simple(index),
        ExprKind::If { .. } | ExprKind::Match { .. } | ExprKind::Try(_) | ExprKind::Block(_) => false,
    }
}

impl<'a> GoGen<'a> {
    fn span_location(&self, span: Span) -> (String, usize) {
        if let Some(file) = self.files.get(span.file as usize) {
            (file.path.clone(), line_of(&file.source, span.start))
        } else if let Some(file) = self.files.first() {
            (file.path.clone(), line_of(&file.source, span.start))
        } else {
            ("<input>".to_string(), 1)
        }
    }

    fn emit(&mut self, indent: usize, s: &str) {
        for _ in 0..indent {
            self.out.push_str("    ");
        }
        self.out.push_str(s);
        self.out.push('\n');
    }

    fn fresh(&mut self, prefix: &str) -> String {
        let n = self.tmp_counter;
        self.tmp_counter += 1;
        format!("__cx_{}{}", prefix, n)
    }

    fn go_type(&self, ty: &Type) -> String {
        match ty {
            Type::Int => "int64".to_string(),
            Type::Float => "float64".to_string(),
            Type::Bool => "bool".to_string(),
            Type::String => "string".to_string(),
            Type::Unit => "struct{}".to_string(),
            Type::List(inner) => format!("[]{}", self.go_type(inner)),
            Type::Option(inner) => format!("__cx_Option[{}]", self.go_type(inner)),
            Type::Result(ok, err) => format!(
                "__cx_Result[{}, {}]",
                self.go_type(ok),
                self.go_type(err)
            ),
            Type::Struct(name) | Type::Enum(name) => go_ident(name),
        }
    }

    fn emit_type_decls(&mut self) {
        if self.need_option_result {
            self.out.push_str(
                "type __cx_Option[T any] struct {\n\t__cx_tag int64\n\t__cx_v0_0 T\n}\n\n\
                 func (o __cx_Option[T]) String() string {\n\tif o.__cx_tag == 0 {\n\t\treturn \"Some(\" + __cx_fmt.Sprint(o.__cx_v0_0) + \")\"\n\t}\n\treturn \"None\"\n}\n\n\
                 type __cx_Result[T any, E any] struct {\n\t__cx_tag int64\n\t__cx_v0_0 T\n\t__cx_v1_0 E\n}\n\n\
                 func (r __cx_Result[T, E]) String() string {\n\tif r.__cx_tag == 0 {\n\t\treturn \"Ok(\" + __cx_fmt.Sprint(r.__cx_v0_0) + \")\"\n\t}\n\treturn \"Err(\" + __cx_fmt.Sprint(r.__cx_v1_0) + \")\"\n}\n\n",
            );
        }
        for item in &self.program.items {
            match item {
                Item::Struct(s) => {
                    let info = self.checked.structs.get(&s.name).cloned().unwrap();
                    let go_name = go_ident(&s.name);
                    if info.fields.is_empty() {
                        self.emit(0, &format!("type {} struct{{}}", go_name));
                    } else {
                        self.emit(0, &format!("type {} struct {{", go_name));
                        for (fname, fty) in &info.fields {
                            let ty = self.go_type(fty);
                            self.emit(1, &format!("{} {}", go_ident(fname), ty));
                        }
                        self.emit(0, "}");
                    }
                    self.emit(0, "");
                }
                Item::Enum(e) => {
                    let info = self.checked.enums.get(&e.name).cloned().unwrap();
                    self.emit(0, &format!("type {} struct {{", go_ident(&e.name)));
                    self.emit(1, "__cx_tag int64");
                    for (vi, v) in info.variants.iter().enumerate() {
                        for (fi, pty) in v.payload.iter().enumerate() {
                            let ty = self.go_type(pty);
                            self.emit(1, &format!("__cx_v{}_{} {}", vi, fi, ty));
                        }
                    }
                    self.emit(0, "}");
                    self.emit(0, "");
                }
                _ => {}
            }
        }
    }

    fn emit_fn(&mut self, f: &FnDecl) -> Result<(), Diagnostic> {
        let sig = self.checked.fn_sigs.get(&f.name).cloned().unwrap();
        let is_main = f.name == "main";
        self.current_fn_main = is_main;
        self.current_ret = sig.ret.clone();
        self.go_returns_nothing = is_main;

        let mut header = String::new();
        if is_main {
            header.push_str("func main()");
        } else {
            header.push_str("func ");
            header.push_str(&go_ident(&f.name));
            header.push('(');
            for (i, p) in f.params.iter().enumerate() {
                if i > 0 {
                    header.push_str(", ");
                }
                let ty = self.go_type(&sig.params[i].1);
                header.push_str(&format!("{} {}", go_ident(&p.name), ty));
            }
            header.push(')');
            let ret = self.go_type(&sig.ret);
            header.push(' ');
            header.push_str(&ret);
        }
        header.push_str(" {");
        self.emit(0, &header);
        self.emit_fn_body(&f.body)?;
        self.emit(0, "}");
        self.emit(0, "");
        Ok(())
    }

    fn emit_fn_body(&mut self, body: &Block) -> Result<(), Diagnostic> {
        self.emit_stmts(&body.stmts, 1)?;
        let ret = self.current_ret.clone();
        if self.current_fn_main {
            if let Some(tail) = &body.tail {
                let v = self.lower_expr(tail, 1)?;
                self.emit(1, &format!("_ = {};", v));
            }
            return Ok(());
        }
        if ret == Type::Unit {
            if let Some(tail) = &body.tail {
                let v = self.lower_expr(tail, 1)?;
                self.emit(1, &format!("_ = {};", v));
            }
            self.emit(1, "return struct{}{};");
        } else if let Some(tail) = &body.tail {
            let v = self.lower_expr(tail, 1)?;
            self.emit(1, &format!("return {};", v));
        } else {
            self.emit(1, "panic(\"unreachable\");");
        }
        Ok(())
    }

    fn emit_stmts(&mut self, stmts: &[Stmt], indent: usize) -> Result<(), Diagnostic> {
        for stmt in stmts {
            match stmt {
                Stmt::Let(s) => {
                    let v = self.lower_expr(&s.value, indent)?;
                    let name = go_ident(&s.name);
                    self.emit(indent, &format!("{} := {}", name, v));
                    self.emit(indent, &format!("_ = {}", name));
                }
                Stmt::Return(s) => {
                    if let Some(v) = &s.value {
                        let val = self.lower_expr(v, indent)?;
                        self.emit(indent, &format!("return {};", val));
                    } else if self.go_returns_nothing {
                        self.emit(indent, "return;");
                    } else {
                        self.emit(indent, "return struct{}{};");
                    }
                }
                Stmt::While(s) => {
                    self.emit(indent, "for {");
                    let c = self.lower_expr(&s.cond, indent + 1)?;
                    self.emit(indent + 1, &format!("if !({}) {{", c));
                    self.emit(indent + 2, "break");
                    self.emit(indent + 1, "}");
                    self.emit_block_contents(&s.body, indent + 1, None)?;
                    self.emit(indent, "}");
                }
                Stmt::For(s) => {
                    let iter_val = self.lower_expr(&s.iter, indent)?;
                    let list = self.fresh("list");
                    self.emit(indent, &format!("{} := {}", list, iter_val));
                    let item = go_ident(&s.item.0);
                    if let Some((idx_name, _)) = &s.index {
                        let idx_var = go_ident(idx_name);
                        let range_i = self.fresh("i");
                        self.emit(
                            indent,
                            &format!("for {}, {} := range {} {{", range_i, item, list),
                        );
                        self.emit(indent + 1, &format!("{} := int64({})", idx_var, range_i));
                        self.emit(indent + 1, &format!("_ = {}", idx_var));
                        self.emit(indent + 1, &format!("_ = {}", item));
                    } else {
                        self.emit(indent, &format!("for _, {} := range {} {{", item, list));
                        self.emit(indent + 1, &format!("_ = {}", item));
                    }
                    self.emit_block_contents(&s.body, indent + 1, None)?;
                    self.emit(indent, "}");
                }
                Stmt::Expr(e) => {
                    let v = self.lower_expr(e, indent)?;
                    self.emit(indent, &format!("_ = {};", v));
                }
            }
        }
        Ok(())
    }

    fn emit_block_contents(
        &mut self,
        block: &Block,
        indent: usize,
        result_target: Option<&str>,
    ) -> Result<(), Diagnostic> {
        self.emit_stmts(&block.stmts, indent)?;
        let diverges = block_diverges(block);
        if let Some(tail) = &block.tail {
            let v = self.lower_expr(tail, indent)?;
            if diverges {
                self.emit(indent, &format!("_ = {};", v));
            } else if let Some(t) = result_target {
                self.emit(indent, &format!("{} = {};", t, v));
            } else {
                self.emit(indent, &format!("_ = {};", v));
            }
        }
        Ok(())
    }

    fn lower_operands(
        &mut self,
        exprs: &[&Expr],
        indent: usize,
    ) -> Result<Vec<String>, Diagnostic> {
        let any_complex = exprs.iter().any(|e| !is_simple(e));
        let mut vals = Vec::with_capacity(exprs.len());
        for e in exprs {
            let v = self.lower_expr(e, indent)?;
            if any_complex {
                let t = self.fresh("v");
                self.emit(indent, &format!("{} := {}", t, v));
                vals.push(t);
            } else {
                vals.push(v);
            }
        }
        Ok(vals)
    }

    fn lower_expr(&mut self, expr: &Expr, indent: usize) -> Result<String, Diagnostic> {
        let ty = self.checked.types[expr.id as usize].clone();
        match &expr.kind {
            ExprKind::Int(v) => Ok(format!("int64({})", v)),
            ExprKind::Float(v) => Ok(format!("float64({})", go_float_lit(*v))),
            ExprKind::Bool(b) => Ok(b.to_string()),
            ExprKind::String(s) => Ok(go_string_lit(s)),
            ExprKind::Var(name) => {
                if name == "None" {
                    let go_ty = self.go_type(&ty);
                    Ok(format!("{}{{__cx_tag: 1}}", go_ty))
                } else {
                    Ok(go_ident(name))
                }
            }
            ExprKind::ListLit(elems) => {
                let elem_ty = match &ty {
                    Type::List(inner) => (**inner).clone(),
                    _ => Type::Unit,
                };
                let refs: Vec<&Expr> = elems.iter().collect();
                let vals = self.lower_operands(&refs, indent)?;
                let go_et = self.go_type(&elem_ty);
                if vals.is_empty() {
                    Ok(format!("[]{}{{}}", go_et))
                } else {
                    Ok(format!("[]{}{{{}}}", go_et, vals.join(", ")))
                }
            }
            ExprKind::StructLit { name, fields, .. } => {
                let refs: Vec<&Expr> = fields.iter().map(|(_, _, e)| e).collect();
                let vals = self.lower_operands(&refs, indent)?;
                let mut parts = Vec::new();
                for (i, (fname, _, _)) in fields.iter().enumerate() {
                    parts.push(format!("{}: {}", go_ident(fname), vals[i]));
                }
                Ok(format!("{}{{{}}}", go_ident(name), parts.join(", ")))
            }
            ExprKind::Unary { op, expr: inner } => {
                let v = self.lower_expr(inner, indent)?;
                match op {
                    UnaryOp::Not => Ok(format!("(!{})", v)),
                    UnaryOp::Neg => Ok(format!("(-{})", v)),
                }
            }
            ExprKind::Binary { op, left, right } => {
                if matches!(op, BinaryOp::And | BinaryOp::Or)
                    && (!is_simple(left) || !is_simple(right))
                {
                    let l = self.lower_expr(left, indent)?;
                    let t = self.fresh("bool");
                    self.emit(indent, &format!("{} := {}", t, l));
                    match op {
                        BinaryOp::And => {
                            self.emit(indent, &format!("if {} {{", t));
                        }
                        _ => {
                            self.emit(indent, &format!("if !{} {{", t));
                        }
                    }
                    let r = self.lower_expr(right, indent + 1)?;
                    self.emit(indent + 1, &format!("{} = {}", t, r));
                    self.emit(indent, "}");
                    return Ok(t);
                }
                let refs = [left.as_ref(), right.as_ref()];
                let left_ty = self.checked.types[left.id as usize].clone();
                let vals = self.lower_operands(&refs, indent)?;
                if matches!(op, BinaryOp::Eq | BinaryOp::Ne)
                    && matches!(left_ty, Type::Enum(_) | Type::Option(_) | Type::Result(_, _))
                {
                    self.use_reflect = true;
                    let eq = format!("__cx_reflect.DeepEqual({}, {})", vals[0], vals[1]);
                    return Ok(if *op == BinaryOp::Eq {
                        eq
                    } else {
                        format!("(!{})", eq)
                    });
                }
                let op_str = match op {
                    BinaryOp::Or => "||",
                    BinaryOp::And => "&&",
                    BinaryOp::Eq => "==",
                    BinaryOp::Ne => "!=",
                    BinaryOp::Lt => "<",
                    BinaryOp::Le => "<=",
                    BinaryOp::Gt => ">",
                    BinaryOp::Ge => ">=",
                    BinaryOp::Add => "+",
                    BinaryOp::Sub => "-",
                    BinaryOp::Mul => "*",
                    BinaryOp::Div => "/",
                    BinaryOp::Rem => "%",
                };
                Ok(format!("({} {} {})", vals[0], op_str, vals[1]))
            }
            ExprKind::Assign { target, value } => {
                let ExprKind::Var(name) = &target.kind else {
                    return Ok("struct{}{}".to_string());
                };
                let v = self.lower_expr(value, indent)?;
                self.emit(indent, &format!("{} = {};", go_ident(name), v));
                Ok("struct{}{}".to_string())
            }
            ExprKind::Call { callee, args } => {
                self.lower_call(expr.id, callee, args, expr.span, indent)
            }
            ExprKind::Field {
                base, name, ..
            } => {
                if let ExprKind::Var(ename) = &base.kind {
                    if let Some(info) = self.checked.enums.get(ename).cloned() {
                        if let Some(vi) = info.variants.iter().position(|v| v.name == *name) {
                            return Ok(format!("{}{{__cx_tag: {}}}", go_ident(ename), vi));
                        }
                    }
                }
                let b = self.lower_expr(base, indent)?;
                Ok(format!("({}).{}", b, go_ident(name)))
            }
            ExprKind::Index { base, index } => {
                let refs = [base.as_ref(), index.as_ref()];
                let vals = self.lower_operands(&refs, indent)?;
                Ok(format!("({})[{}]", vals[0], vals[1]))
            }
            ExprKind::If {
                cond,
                then_block,
                else_branch,
            } => self.lower_if(expr.id, cond, then_block, else_branch, indent),
            ExprKind::Match { scrutinee, arms } => {
                self.lower_match(expr.id, scrutinee, arms, indent)
            }
            ExprKind::Try(inner) => self.lower_try(inner, indent),
            ExprKind::Block(block) => self.lower_block_expr(expr.id, block, indent),
        }
    }

    fn lower_try(&mut self, inner: &Expr, indent: usize) -> Result<String, Diagnostic> {
        let inner_ty = self.checked.types[inner.id as usize].clone();
        let inner_val = self.lower_expr(inner, indent)?;
        let tmp = self.fresh("try");
        self.emit(indent, &format!("{} := {}", tmp, inner_val));
        let ret_go = self.go_type(&self.current_ret);
        match &inner_ty {
            Type::Option(_) => {
                self.emit(indent, &format!("if {}.__cx_tag != 0 {{", tmp));
                self.emit(indent + 1, &format!("return {}{{__cx_tag: 1}};", ret_go));
                self.emit(indent, "}");
                let res = self.fresh("ok");
                self.emit(indent, &format!("{} := {}.__cx_v0_0;", res, tmp));
                Ok(res)
            }
            Type::Result(_, _) => {
                self.emit(indent, &format!("if {}.__cx_tag != 0 {{", tmp));
                self.emit(
                    indent + 1,
                    &format!(
                        "return {}{{__cx_tag: 1, __cx_v1_0: {}.__cx_v1_0}};",
                        ret_go, tmp
                    ),
                );
                self.emit(indent, "}");
                let res = self.fresh("ok");
                self.emit(indent, &format!("{} := {}.__cx_v0_0;", res, tmp));
                Ok(res)
            }
            _ => Ok(tmp),
        }
    }

    fn lower_call(
        &mut self,
        expr_id: ExprId,
        callee: &Expr,
        args: &[Expr],
        span: Span,
        indent: usize,
    ) -> Result<String, Diagnostic> {
        if let ExprKind::Var(name) = &callee.kind {
            if is_constructor(name) {
                let ty = self.checked.types[expr_id as usize].clone();
                let arg = self.lower_expr(&args[0], indent)?;
                return match (name.as_str(), ty) {
                    ("Some", Type::Option(inner)) => {
                        let inner_go = self.go_type(&inner);
                        Ok(format!(
                            "__cx_Option[{}]{{__cx_tag: 0, __cx_v0_0: {}}}",
                            inner_go, arg
                        ))
                    }
                    ("Ok", Type::Result(ok, err)) => {
                        let ok_go = self.go_type(&ok);
                        let err_go = self.go_type(&err);
                        Ok(format!(
                            "__cx_Result[{}, {}]{{__cx_tag: 0, __cx_v0_0: {}}}",
                            ok_go, err_go, arg
                        ))
                    }
                    ("Err", Type::Result(ok, err)) => {
                        let ok_go = self.go_type(&ok);
                        let err_go = self.go_type(&err);
                        Ok(format!(
                            "__cx_Result[{}, {}]{{__cx_tag: 1, __cx_v1_0: {}}}",
                            ok_go, err_go, arg
                        ))
                    }
                    _ => Ok("struct{}{}".to_string()),
                };
            }
            if is_builtin(name) {
                let refs: Vec<&Expr> = args.iter().collect();
                let vals = self.lower_operands(&refs, indent)?;
                return match name.as_str() {
                    "println" => {
                        self.use_fmt = true;
                        self.need_println = true;
                        Ok(format!("__cx_println({})", vals.join(", ")))
                    }
                    "print" => {
                        self.use_fmt = true;
                        self.need_print = true;
                        Ok(format!("__cx_print({})", vals.join(", ")))
                    }
                    "eprintln" => {
                        self.use_fmt = true;
                        self.use_os = true;
                        self.need_eprintln = true;
                        Ok(format!("__cx_eprintln({})", vals.join(", ")))
                    }
                    "len" => Ok(format!("int64(len({}))", vals[0])),
                    "str" => {
                        self.use_fmt = true;
                        Ok(format!("__cx_fmt.Sprint({})", vals[0]))
                    }
                    "assert" => {
                        self.need_assert = true;
                        let (file, line) = self.span_location(span);
                        let where_str = format!("{}:{}", file, line);
                        Ok(format!(
                            "__cx_assert({}, {})",
                            vals[0],
                            go_string_lit(&where_str)
                        ))
                    }
                    "now_ms" => {
                        self.use_time = true;
                        Ok("__cx_time.Now().UnixMilli()".to_string())
                    }
                    "sleep" => {
                        self.use_time = true;
                        self.need_sleep = true;
                        Ok(format!("__cx_sleep({})", vals[0]))
                    }
                    _ => Ok("struct{}{}".to_string()),
                };
            }
            let refs: Vec<&Expr> = args.iter().collect();
            let vals = self.lower_operands(&refs, indent)?;
            return Ok(format!("{}({})", go_ident(name), vals.join(", ")));
        }

        if let ExprKind::Field {
            base, name: variant, ..
        } = &callee.kind
        {
            if let ExprKind::Var(ename) = &base.kind {
                if let Some(info) = self.checked.enums.get(ename).cloned() {
                    if let Some(vi) = info.variants.iter().position(|v| v.name == *variant) {
                        let refs: Vec<&Expr> = args.iter().collect();
                        let vals = self.lower_operands(&refs, indent)?;
                        let mut parts = vec![format!("__cx_tag: {}", vi)];
                        for (fi, val) in vals.iter().enumerate() {
                            parts.push(format!("__cx_v{}_{}: {}", vi, fi, val));
                        }
                        return Ok(format!(
                            "{}{{{}}}",
                            go_ident(ename),
                            parts.join(", ")
                        ));
                    }
                }
            }
        }
        Ok("struct{}{}".to_string())
    }

    fn lower_block_expr(
        &mut self,
        expr_id: ExprId,
        block: &Block,
        indent: usize,
    ) -> Result<String, Diagnostic> {
        let ty = self.checked.types[expr_id as usize].clone();
        if ty == Type::Unit {
            self.emit(indent, "{");
            self.emit_block_contents(block, indent + 1, None)?;
            self.emit(indent, "}");
            Ok("struct{}{}".to_string())
        } else {
            let tmp = self.fresh("b");
            let go_ty = self.go_type(&ty);
            self.emit(indent, &format!("var {} {}", tmp, go_ty));
            self.emit(indent, "{");
            self.emit_block_contents(block, indent + 1, Some(&tmp))?;
            self.emit(indent, "}");
            Ok(tmp)
        }
    }

    fn lower_if(
        &mut self,
        expr_id: ExprId,
        cond: &Expr,
        then_block: &Block,
        else_branch: &Option<ElseBranch>,
        indent: usize,
    ) -> Result<String, Diagnostic> {
        let ty = self.checked.types[expr_id as usize].clone();
        let c = self.lower_expr(cond, indent)?;
        if ty == Type::Unit {
            self.emit(indent, &format!("if {} {{", c));
            self.emit_block_contents(then_block, indent + 1, None)?;
            match else_branch {
                Some(ElseBranch::Block(b)) => {
                    self.emit(indent, "} else {");
                    self.emit_block_contents(b, indent + 1, None)?;
                    self.emit(indent, "}");
                }
                Some(ElseBranch::If(e)) => {
                    self.emit(indent, "} else {");
                    let v = self.lower_expr(e, indent + 1)?;
                    self.emit(indent + 1, &format!("_ = {};", v));
                    self.emit(indent, "}");
                }
                None => self.emit(indent, "}"),
            }
            Ok("struct{}{}".to_string())
        } else {
            let tmp = self.fresh("if");
            let go_ty = self.go_type(&ty);
            self.emit(indent, &format!("var {} {}", tmp, go_ty));
            self.emit(indent, &format!("if {} {{", c));
            self.emit_block_contents(then_block, indent + 1, Some(&tmp))?;
            match else_branch {
                Some(ElseBranch::Block(b)) => {
                    self.emit(indent, "} else {");
                    self.emit_block_contents(b, indent + 1, Some(&tmp))?;
                    self.emit(indent, "}");
                }
                Some(ElseBranch::If(e)) => {
                    self.emit(indent, "} else {");
                    let v = self.lower_expr(e, indent + 1)?;
                    self.emit(indent + 1, &format!("{} = {};", tmp, v));
                    self.emit(indent, "}");
                }
                None => self.emit(indent, "}"),
            }
            Ok(tmp)
        }
    }

    fn lower_match(
        &mut self,
        expr_id: ExprId,
        scrutinee: &Expr,
        arms: &[MatchArm],
        indent: usize,
    ) -> Result<String, Diagnostic> {
        let ty = self.checked.types[expr_id as usize].clone();
        let scrut_ty = self.checked.types[scrutinee.id as usize].clone();
        let sv_expr = self.lower_expr(scrutinee, indent)?;
        let sv = self.fresh("s");
        self.emit(indent, &format!("{} := {}", sv, sv_expr));
        let target = if ty == Type::Unit {
            None
        } else {
            let t = self.fresh("m");
            let go_ty = self.go_type(&ty);
            self.emit(indent, &format!("var {} {}", t, go_ty));
            Some(t)
        };

        match &scrut_ty {
            Type::Enum(ename) => {
                let info = self.checked.enums.get(ename).cloned().unwrap();
                self.emit(indent, &format!("switch {}.__cx_tag {{", sv));
                for arm in arms {
                    match &arm.pattern.kind {
                        PatternKind::Variant { variant, .. } => {
                            let vi = info
                                .variants
                                .iter()
                                .position(|v| v.name == *variant)
                                .unwrap();
                            self.emit(indent + 1, &format!("case {}: {{", vi));
                            self.emit_arm(
                                arm,
                                &sv,
                                Some(&info),
                                Some(vi),
                                target.as_deref(),
                                indent + 2,
                            )?;
                            self.emit(indent + 1, "}");
                        }
                        _ => {
                            self.emit(indent + 1, "default: {");
                            self.emit_arm(arm, &sv, Some(&info), None, target.as_deref(), indent + 2)?;
                            self.emit(indent + 1, "}");
                        }
                    }
                }
                self.emit(indent, "}");
            }
            Type::Bool => {
                self.emit(indent, &format!("switch {} {{", sv));
                for arm in arms {
                    match &arm.pattern.kind {
                        PatternKind::Bool(b) => {
                            self.emit(indent + 1, &format!("case {}: {{", b));
                            self.emit_arm(arm, &sv, None, None, target.as_deref(), indent + 2)?;
                            self.emit(indent + 1, "}");
                        }
                        _ => {
                            self.emit(indent + 1, "default: {");
                            self.emit_arm(arm, &sv, None, None, target.as_deref(), indent + 2)?;
                            self.emit(indent + 1, "}");
                        }
                    }
                }
                self.emit(indent, "}");
            }
            Type::Int => {
                self.emit(indent, &format!("switch {} {{", sv));
                for arm in arms {
                    match &arm.pattern.kind {
                        PatternKind::Int(v) => {
                            self.emit(indent + 1, &format!("case int64({}): {{", v));
                            self.emit_arm(arm, &sv, None, None, target.as_deref(), indent + 2)?;
                            self.emit(indent + 1, "}");
                        }
                        _ => {
                            self.emit(indent + 1, "default: {");
                            self.emit_arm(arm, &sv, None, None, target.as_deref(), indent + 2)?;
                            self.emit(indent + 1, "}");
                        }
                    }
                }
                self.emit(indent, "}");
            }
            Type::String => {
                self.emit(indent, &format!("switch {} {{", sv));
                for arm in arms {
                    match &arm.pattern.kind {
                        PatternKind::String(s) => {
                            self.emit(
                                indent + 1,
                                &format!("case {}: {{", go_string_lit(s)),
                            );
                            self.emit_arm(arm, &sv, None, None, target.as_deref(), indent + 2)?;
                            self.emit(indent + 1, "}");
                        }
                        _ => {
                            self.emit(indent + 1, "default: {");
                            self.emit_arm(arm, &sv, None, None, target.as_deref(), indent + 2)?;
                            self.emit(indent + 1, "}");
                        }
                    }
                }
                self.emit(indent, "}");
            }
            Type::Option(_) => {
                self.emit(indent, &format!("switch {}.__cx_tag {{", sv));
                for arm in arms {
                    match &arm.pattern.kind {
                        PatternKind::OptionSome(_) => {
                            self.emit(indent + 1, "case 0: {");
                            self.emit_arm(arm, &sv, None, None, target.as_deref(), indent + 2)?;
                            self.emit(indent + 1, "}");
                        }
                        PatternKind::OptionNone => {
                            self.emit(indent + 1, "case 1: {");
                            self.emit_arm(arm, &sv, None, None, target.as_deref(), indent + 2)?;
                            self.emit(indent + 1, "}");
                        }
                        _ => {
                            self.emit(indent + 1, "default: {");
                            self.emit_arm(arm, &sv, None, None, target.as_deref(), indent + 2)?;
                            self.emit(indent + 1, "}");
                        }
                    }
                }
                self.emit(indent, "}");
            }
            Type::Result(_, _) => {
                self.emit(indent, &format!("switch {}.__cx_tag {{", sv));
                for arm in arms {
                    match &arm.pattern.kind {
                        PatternKind::ResultOk(_) => {
                            self.emit(indent + 1, "case 0: {");
                            self.emit_arm(arm, &sv, None, None, target.as_deref(), indent + 2)?;
                            self.emit(indent + 1, "}");
                        }
                        PatternKind::ResultErr(_) => {
                            self.emit(indent + 1, "case 1: {");
                            self.emit_arm(arm, &sv, None, None, target.as_deref(), indent + 2)?;
                            self.emit(indent + 1, "}");
                        }
                        _ => {
                            self.emit(indent + 1, "default: {");
                            self.emit_arm(arm, &sv, None, None, target.as_deref(), indent + 2)?;
                            self.emit(indent + 1, "}");
                        }
                    }
                }
                self.emit(indent, "}");
            }
            _ => {
                if let Some(arm) = arms.first() {
                    self.emit(indent, "{");
                    self.emit_arm(arm, &sv, None, None, target.as_deref(), indent + 1)?;
                    self.emit(indent, "}");
                }
            }
        }

        if let Some(t) = target {
            Ok(t)
        } else {
            Ok("struct{}{}".to_string())
        }
    }

    fn emit_arm(
        &mut self,
        arm: &MatchArm,
        scrut_var: &str,
        enum_info: Option<&crate::checker::EnumInfo>,
        variant_idx: Option<usize>,
        target: Option<&str>,
        indent: usize,
    ) -> Result<(), Diagnostic> {
        match &arm.pattern.kind {
            PatternKind::Bind(name) => {
                let n = go_ident(name);
                self.emit(indent, &format!("{} := {}", n, scrut_var));
                self.emit(indent, &format!("_ = {}", n));
            }
            PatternKind::Variant { args, .. } => {
                let info = enum_info.unwrap();
                let vi = variant_idx.unwrap();
                for (fi, arg) in args.iter().enumerate() {
                    if let PatternKind::Bind(name) = &arg.kind {
                        let n = go_ident(name);
                        self.emit(
                            indent,
                            &format!("{} := {}.__cx_v{}_{}", n, scrut_var, vi, fi),
                        );
                        self.emit(indent, &format!("_ = {}", n));
                    }
                }
                let _ = info;
            }
            PatternKind::OptionSome(inner) => {
                if let PatternKind::Bind(name) = &inner.kind {
                    let n = go_ident(name);
                    self.emit(indent, &format!("{} := {}.__cx_v0_0", n, scrut_var));
                    self.emit(indent, &format!("_ = {}", n));
                }
            }
            PatternKind::ResultOk(inner) => {
                if let PatternKind::Bind(name) = &inner.kind {
                    let n = go_ident(name);
                    self.emit(indent, &format!("{} := {}.__cx_v0_0", n, scrut_var));
                    self.emit(indent, &format!("_ = {}", n));
                }
            }
            PatternKind::ResultErr(inner) => {
                if let PatternKind::Bind(name) = &inner.kind {
                    let n = go_ident(name);
                    self.emit(indent, &format!("{} := {}.__cx_v1_0", n, scrut_var));
                    self.emit(indent, &format!("_ = {}", n));
                }
            }
            _ => {}
        }
        let v = self.lower_expr(&arm.body, indent)?;
        let diverges = expr_diverges(&arm.body);
        if diverges {
            self.emit(indent, &format!("_ = {};", v));
        } else if let Some(t) = target {
            self.emit(indent, &format!("{} = {};", t, v));
        } else {
            self.emit(indent, &format!("_ = {};", v));
        }
        Ok(())
    }

    fn test_go_name(&self, test_name: &str, idx: usize) -> String {
        let mut sanitized = String::new();
        for c in test_name.chars() {
            if c.is_ascii_alphanumeric() {
                sanitized.push(c);
            }
        }
        let mut candidate = format!("TestT{}{}", idx, sanitized);
        loop {
            let collides = self.program.items.iter().any(|item| match item {
                Item::Fn(f) => go_ident(&f.name) == candidate && f.name != "main",
                Item::Struct(s) => go_ident(&s.name) == candidate,
                Item::Enum(e) => go_ident(&e.name) == candidate,
                Item::Test(_) | Item::Import(_) => false,
            });
            if collides {
                candidate.push('X');
            } else {
                break;
            }
        }
        candidate
    }

    fn emit_test(&mut self, t: &TestDecl, idx: usize) -> Result<(), Diagnostic> {
        self.use_testing = true;
        self.current_fn_main = false;
        self.current_ret = Type::Unit;
        self.go_returns_nothing = true;
        let name = self.test_go_name(&t.name, idx);
        self.emit(
            0,
            &format!("func {}(t *__cx_testing.T) {{", name),
        );
        self.emit_block_contents(&t.body, 1, None)?;
        self.emit(0, "}");
        self.emit(0, "");
        Ok(())
    }
}

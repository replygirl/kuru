//! Direct blocking calls in shipped async Rust. Parse all OS branches together.
//! A global Clippy ban would also flag the synchronous implementation of each
//! worker. This visitor deliberately checks syntax, without type inference.

use std::collections::BTreeSet;

use anyhow::{Context, Result};
use syn::{
    Attribute, Expr, Meta, Stmt, Token, UseTree,
    punctuated::Punctuated,
    spanned::Spanned,
    visit::{self, Visit},
};

const SOURCES: [&str; 6] = [
    "apps/kuru-tui/src/",
    "packages/kuru-runtime/src/",
    "packages/kuru-connectors/src/",
    "packages/kuru-gateway/src/",
    "packages/kuru-memory/src/",
    "packages/kuru-platform/src/",
];

const METHODS: &[&str] = &[
    "canonicalize",
    "read_dir",
    "symlink_metadata",
    "sync_all",
    "sync_data",
    "create_private_directory",
    "excludes_directory",
    "excludes_path",
    "is_within",
    "lock_file",
    "move_new_directory",
    "open_dir_nofollow",
    "publish_file",
    "publish_file_with_access",
    "remove_tree",
    "rename_file",
    "require_known_entries",
    "require_owned_replacement",
    "revalidate",
    "verify_directory",
    "verify_handle",
    "validated_permission_target",
    "file_mutation",
    "search_candidates",
    "grep_targets",
];

fn listed(path: &str) -> bool {
    let (module, name) = path.rsplit_once("::").unwrap_or(("", path));
    match module {
        "std::fs" | "fs" => true,
        "std::fs::File" | "fs::File" | "File" => matches!(name, "open" | "create" | "create_new"),
        "std::thread" | "thread" => name == "sleep",
        "kuru_platform::fs::Directory" | "crate::fs::Directory" | "Directory" => {
            matches!(name, "open" | "ensure_private")
        }
        "kuru_platform::fs::DirectoryExclusion" | "DirectoryExclusion" => name == "new",
        "crate::files" | "files" => matches!(
            name,
            "private_dir"
                | "ensure_private_directory"
                | "open_directory"
                | "directory"
                | "parent"
                | "read"
                | "read_bytes"
                | "write"
                | "write_dolt_config"
                | "move_directory"
                | "move_directory_checked"
        ),
        _ => matches!(
            name,
            "regular_file_info"
                | "retained_file_info"
                | "copy_file_access"
                | "verify_file_access"
                | "verify_retained_file_access"
                | "finalize_file_access"
        ),
    }
}

pub(super) fn check(path: &str, text: &str, errors: &mut BTreeSet<String>) -> Result<()> {
    let Some(source) = SOURCES.iter().find_map(|prefix| path.strip_prefix(prefix)) else {
        return Ok(());
    };
    if !text.contains("async")
        || source.split('/').any(|part| {
            let name = part.trim_end_matches(".rs");
            matches!(
                name,
                "tests" | "test_support" | "spawn_gate" | "shell_warmup"
            ) || name.ends_with("_tests")
                || name.ends_with("_fixture")
        })
    {
        return Ok(());
    }
    let file = syn::parse_file(text)
        .map_err(|e| anyhow::anyhow!("{e}"))
        .with_context(|| format!("parse {path} for blocking work"))?;
    if !test_only(&file.attrs) {
        Calls {
            path,
            lines: text.lines().collect(),
            errors,
            imports: Vec::new(),
            asynchronous: false,
            reviewed: false,
            statement: 0,
        }
        .visit_file(&file);
    }
    Ok(())
}

pub(super) fn test_only(attrs: &[Attribute]) -> bool {
    attrs.iter().any(|attr| {
        attr.path()
            .segments
            .last()
            .is_some_and(|segment| segment.ident == "test")
            || (attr.path().is_ident("cfg")
                && attr.parse_args::<Meta>().is_ok_and(|m| test_cfg(&m)))
    })
}

fn test_cfg(meta: &Meta) -> bool {
    match meta {
        Meta::Path(path) => path.is_ident("test"),
        Meta::NameValue(name) if name.path.is_ident("feature") => {
            matches!(&name.value, Expr::Lit(value) if matches!(&value.lit, syn::Lit::Str(s) if s.value() == "test-support"))
        }
        Meta::List(list) => {
            let Ok(entries) = list.parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated)
            else {
                return false;
            };
            (list.path.is_ident("all") && entries.iter().any(test_cfg))
                || (list.path.is_ident("any") && entries.iter().all(test_cfg))
        }
        _ => false,
    }
}

struct Calls<'a> {
    path: &'a str,
    lines: Vec<&'a str>,
    errors: &'a mut BTreeSet<String>,
    imports: Vec<(String, String)>,
    asynchronous: bool,
    reviewed: bool,
    statement: usize,
}

impl Calls<'_> {
    // Rust imports apply to the entire enclosing scope, including earlier
    // functions and statements. Collect direct uses before walking its body.
    fn collect_imports<'a>(&mut self, items: impl IntoIterator<Item = &'a syn::Item>) {
        for item in items {
            if let syn::Item::Use(node) = item
                && !test_only(&node.attrs)
            {
                self.import("", &node.tree);
            }
        }
    }

    fn import(&mut self, prefix: &str, tree: &UseTree) {
        match tree {
            UseTree::Path(p) => self.import(&format!("{prefix}{}::", p.ident), &p.tree),
            UseTree::Group(g) => g.items.iter().for_each(|t| self.import(prefix, t)),
            UseTree::Name(n) if n.ident != "self" => {
                self.imports
                    .push((n.ident.to_string(), format!("{prefix}{}", n.ident)));
            }
            UseTree::Rename(r) => {
                let name = if r.ident == "self" {
                    prefix.trim_end_matches("::").to_owned()
                } else {
                    format!("{prefix}{}", r.ident)
                };
                self.imports.push((r.rename.to_string(), name));
            }
            UseTree::Name(_) => {
                let full = prefix.trim_end_matches("::");
                let short = full.rsplit("::").next().unwrap_or(full);
                self.imports.push((short.to_owned(), full.to_owned()));
            }
            _ => {}
        }
    }

    fn report(&mut self, name: &str) {
        if self.asynchronous && !self.reviewed {
            let line = self.statement;
            self.errors.insert(format!(
                "{}:{line}: blocking call {name} on an async path. Move it to a blocking worker or explain the statement with // blocking-review: <reason>",
                self.path
            ));
        }
    }

    fn resolve(&self, path: &syn::Path) -> String {
        let mut parts = path.segments.iter().map(|seg| seg.ident.to_string());
        let first = parts.next().unwrap_or_default();
        let mut name = self
            .imports
            .iter()
            .rev()
            .find(|(alias, _)| *alias == first)
            .map(|(_, path)| path.clone())
            .unwrap_or(first);
        for part in parts {
            name.push_str("::");
            name.push_str(&part);
        }
        name
    }

    fn thread_builder(&self, mut expr: &Expr) -> bool {
        while let Expr::MethodCall(method) = expr {
            expr = &method.receiver;
        }
        matches!(expr, Expr::Call(call) if matches!(call.func.as_ref(), Expr::Path(p)
            if self.resolve(&p.path) == "std::thread::Builder::new"))
    }

    fn body(&mut self, asynchronous: bool, block: &syn::Block) {
        let previous = std::mem::replace(&mut self.asynchronous, asynchronous);
        self.visit_block(block);
        self.asynchronous = previous;
    }

    /// A worker closure itself is synchronous. Still inspect async work
    /// constructed inside it, along with expressions evaluated by its caller.
    fn worker(&mut self, args: &Punctuated<Expr, Token![,]>) {
        for arg in args {
            let previous = self.asynchronous;
            if matches!(arg, Expr::Closure(_)) {
                self.asynchronous = false;
            }
            self.visit_expr(arg);
            self.asynchronous = previous;
        }
    }
}

impl<'ast> Visit<'ast> for Calls<'_> {
    fn visit_file(&mut self, node: &'ast syn::File) {
        self.collect_imports(&node.items);
        visit::visit_file(self, node);
    }

    fn visit_item_mod(&mut self, node: &'ast syn::ItemMod) {
        if let Some((_, items)) = &node.content
            && !test_only(&node.attrs)
        {
            let outer = std::mem::take(&mut self.imports);
            self.collect_imports(items);
            visit::visit_item_mod(self, node);
            self.imports = outer;
        }
    }

    fn visit_block(&mut self, node: &'ast syn::Block) {
        let depth = self.imports.len();
        self.collect_imports(node.stmts.iter().filter_map(|stmt| match stmt {
            Stmt::Item(item) => Some(item),
            _ => None,
        }));
        visit::visit_block(self, node);
        self.imports.truncate(depth);
    }

    fn visit_item_impl(&mut self, node: &'ast syn::ItemImpl) {
        if !test_only(&node.attrs) {
            visit::visit_item_impl(self, node);
        }
    }

    fn visit_item_fn(&mut self, node: &'ast syn::ItemFn) {
        if !test_only(&node.attrs) {
            self.body(node.sig.asyncness.is_some(), &node.block);
        }
    }

    fn visit_impl_item_fn(&mut self, node: &'ast syn::ImplItemFn) {
        if !test_only(&node.attrs) {
            self.body(node.sig.asyncness.is_some(), &node.block);
        }
    }

    fn visit_trait_item_fn(&mut self, node: &'ast syn::TraitItemFn) {
        if let Some(block) = &node.default
            && !test_only(&node.attrs)
        {
            self.body(node.sig.asyncness.is_some(), block);
        }
    }

    fn visit_expr_async(&mut self, node: &'ast syn::ExprAsync) {
        if !test_only(&node.attrs) {
            self.body(true, &node.block);
        }
    }

    fn visit_expr_block(&mut self, node: &'ast syn::ExprBlock) {
        if !test_only(&node.attrs) {
            self.visit_block(&node.block);
        }
    }

    fn visit_expr_closure(&mut self, node: &'ast syn::ExprClosure) {
        let previous = self.asynchronous;
        self.asynchronous |= node.asyncness.is_some();
        self.visit_expr(&node.body);
        self.asynchronous = previous;
    }

    fn visit_stmt(&mut self, stmt: &'ast Stmt) {
        if matches!(stmt, Stmt::Local(local) if test_only(&local.attrs))
            || matches!(stmt, Stmt::Macro(call) if test_only(&call.attrs))
            || matches!(stmt, Stmt::Expr(Expr::Macro(call), _) if test_only(&call.attrs))
        {
            return;
        }
        let previous = (self.reviewed, self.statement);
        let at = stmt.span().start();
        self.statement = at.line;
        self.reviewed = at.line > 1
            && at.line <= self.lines.len()
            && self.lines[at.line - 1]
                .chars()
                .take(at.column)
                .all(char::is_whitespace)
            && self.lines[at.line - 2]
                .trim()
                .strip_prefix("// blocking-review:")
                .is_some_and(|reason| !reason.trim().is_empty());
        visit::visit_stmt(self, stmt);
        (self.reviewed, self.statement) = previous;
    }

    fn visit_expr_call(&mut self, node: &'ast syn::ExprCall) {
        if test_only(&node.attrs) {
            return;
        }
        if let Expr::Path(path) = node.func.as_ref() {
            let name = self.resolve(&path.path);
            if matches!(
                name.as_str(),
                "spawn_blocking"
                    | "tokio::task::spawn_blocking"
                    | "std::thread::spawn"
                    | "thread::spawn"
                    | "metadata_worker"
            ) {
                self.worker(&node.args);
                return;
            }
            if listed(&name) {
                self.report(&name);
            }
        }
        visit::visit_expr_call(self, node);
    }

    fn visit_expr_method_call(&mut self, node: &'ast syn::ExprMethodCall) {
        if test_only(&node.attrs) {
            return;
        }
        if node.method == "run_blocking"
            || (node.method == "spawn" && self.thread_builder(&node.receiver))
        {
            self.visit_expr(&node.receiver);
            self.worker(&node.args);
            return;
        }
        let name = node.method.to_string();
        if METHODS.contains(&name.as_str()) {
            self.report(&name);
        }
        visit::visit_expr_method_call(self, node);
    }

    fn visit_macro(&mut self, node: &'ast syn::Macro) {
        // Inspect leading Rust expressions in ordinary calls such as ensure!
        // and matches! without attempting to expand macros or custom syntax.
        if self.asynchronous {
            let _ = node.parse_body_with(|args: syn::parse::ParseStream<'_>| {
                while let Ok(expr) = args.parse::<Expr>() {
                    self.visit_expr(&expr);
                    if args.parse::<Token![,]>().is_err() {
                        break;
                    }
                }
                args.parse::<proc_macro2::TokenStream>()
            });
        }
    }
}
